use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use super::{id::ResourceId, stats::PoolStats};

struct PoolEntry<K, R> {
    key: K,

    resource: R,

    bytes: u64,
}

struct CachedEntry<K, R> {
    entry: PoolEntry<K, R>,

    released_at: Instant,
}

pub(crate) struct ResourcePool<K, R> {
    active: HashMap<ResourceId, PoolEntry<K, R>>,

    cached: Vec<CachedEntry<K, R>>,

    stats: PoolStats,
}

impl<K, R> Default for ResourcePool<K, R> {
    fn default() -> Self {
        Self {
            active: HashMap::new(),

            cached: Vec::new(),

            stats: PoolStats::default(),
        }
    }
}

impl<K, R> ResourcePool<K, R>
where
    K: PartialEq,
{
    pub fn try_reuse(&mut self, id: ResourceId, key: &K) -> bool {
        let Some(index) = self
            .cached
            .iter()
            .position(|cached| &cached.entry.key == key)
        else {
            return false;
        };

        let cached = self.cached.swap_remove(index);

        let entry = cached.entry;

        self.stats.cached_resources -= 1;

        self.stats.cached_bytes -= entry.bytes;

        self.stats.active_resources += 1;

        self.stats.active_bytes += entry.bytes;

        self.stats.reuses = self.stats.reuses.saturating_add(1);

        self.active.insert(id, entry);

        true
    }

    pub fn insert(&mut self, id: ResourceId, key: K, resource: R, bytes: u64) {
        let entry = PoolEntry {
            key,
            resource,
            bytes,
        };

        self.active.insert(id, entry);

        self.stats.active_resources += 1;

        self.stats.active_bytes += bytes;

        self.stats.allocations = self.stats.allocations.saturating_add(1);
    }

    pub fn get(&self, id: ResourceId) -> Option<&R> {
        self.active.get(&id).map(|entry| &entry.resource)
    }

    pub fn release(&mut self, id: ResourceId) -> bool {
        let Some(entry) = self.active.remove(&id) else {
            return false;
        };

        self.stats.active_resources -= 1;

        self.stats.active_bytes -= entry.bytes;

        self.stats.cached_resources += 1;

        self.stats.cached_bytes += entry.bytes;

        self.stats.releases = self.stats.releases.saturating_add(1);

        self.cached.push(CachedEntry {
            entry,

            released_at: Instant::now(),
        });

        true
    }

    pub fn discard(&mut self, id: ResourceId) -> bool {
        let Some(entry) = self.active.remove(&id) else {
            return false;
        };
        self.stats.active_resources -= 1;
        self.stats.active_bytes -= entry.bytes;
        self.stats.evictions = self.stats.evictions.saturating_add(1);
        true
    }

    pub fn oldest_cached_at(&self) -> Option<Instant> {
        self.cached.iter().map(|cached| cached.released_at).min()
    }

    pub fn evict_oldest(&mut self) -> bool {
        let Some((index, _)) = self
            .cached
            .iter()
            .enumerate()
            .min_by_key(|(_, cached)| cached.released_at)
        else {
            return false;
        };

        self.evict_at(index);

        true
    }

    fn evict_at(&mut self, index: usize) {
        let cached = self.cached.swap_remove(index);

        self.stats.cached_resources -= 1;

        self.stats.cached_bytes -= cached.entry.bytes;

        self.stats.evictions = self.stats.evictions.saturating_add(1);

        drop(cached);
    }

    pub fn cleanup_expired(&mut self, max_idle: Duration) {
        let now = Instant::now();

        let mut index = 0;

        while index < self.cached.len() {
            let age = now.saturating_duration_since(self.cached[index].released_at);

            if age >= max_idle {
                self.evict_at(index);
            } else {
                index += 1;
            }
        }
    }

    pub fn clear_cached(&mut self) {
        self.stats.evictions = self
            .stats
            .evictions
            .saturating_add(self.cached.len() as u64);

        self.cached.clear();

        self.stats.cached_resources = 0;

        self.stats.cached_bytes = 0;
    }

    pub fn stats(&self) -> PoolStats {
        self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_can_be_reused() {
        let mut pool = ResourcePool::<u32, String>::default();

        let first = ResourceId(1);

        let second = ResourceId(2);

        pool.insert(first, 10, "GPU resource".into(), 1024);

        assert!(pool.release(first));

        assert!(pool.try_reuse(second, &10));

        assert!(pool.get(first).is_none());

        assert_eq!(pool.get(second).map(String::as_str), Some("GPU resource"),);

        assert_eq!(pool.stats().allocations, 1);

        assert_eq!(pool.stats().reuses, 1);
    }

    #[test]
    fn incompatible_resource_is_not_reused() {
        let mut pool = ResourcePool::<u32, u32>::default();

        pool.insert(ResourceId(1), 10, 99, 1024);

        pool.release(ResourceId(1));

        assert!(!pool.try_reuse(ResourceId(2), &20,));
    }

    #[test]
    fn double_release_is_rejected() {
        let mut pool = ResourcePool::<u32, u32>::default();

        pool.insert(ResourceId(1), 10, 99, 1024);

        assert!(pool.release(ResourceId(1)));

        assert!(!pool.release(ResourceId(1)));

        assert_eq!(pool.stats().releases, 1);
    }

    #[test]
    fn cleanup_preserves_active_resources() {
        let mut pool = ResourcePool::<u32, u32>::default();

        pool.insert(ResourceId(1), 10, 99, 1024);

        pool.insert(ResourceId(2), 20, 100, 2048);

        pool.release(ResourceId(1));

        pool.clear_cached();

        assert_eq!(pool.stats().active_resources, 1,);

        assert_eq!(pool.stats().cached_resources, 0,);

        assert_eq!(pool.stats().total_bytes(), 2048,);

        assert!(pool.get(ResourceId(2)).is_some());
    }

    #[test]
    fn expired_resources_are_removed() {
        let mut pool = ResourcePool::<u32, u32>::default();

        pool.insert(ResourceId(1), 10, 99, 1024);

        pool.release(ResourceId(1));

        pool.cleanup_expired(Duration::ZERO);

        assert_eq!(pool.stats().total_resources(), 0,);

        assert_eq!(pool.stats().evictions, 1,);
    }

    #[test]
    fn oldest_resource_is_evicted() {
        let mut pool = ResourcePool::<u32, u32>::default();

        pool.insert(ResourceId(1), 10, 99, 1024);

        pool.release(ResourceId(1));

        assert!(pool.evict_oldest());

        assert!(!pool.evict_oldest());

        assert_eq!(pool.stats().total_bytes(), 0,);
    }
}
