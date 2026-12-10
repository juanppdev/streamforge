#[derive(Debug, Clone, Copy, Default)]
pub struct PoolStats {
    pub active_resources: usize,

    pub cached_resources: usize,

    pub active_bytes: u64,

    pub cached_bytes: u64,

    pub allocations: u64,

    pub reuses: u64,

    pub releases: u64,

    pub evictions: u64,
}

impl PoolStats {
    pub fn total_resources(self) -> usize {
        self.active_resources + self.cached_resources
    }

    pub fn total_bytes(self) -> u64 {
        self.active_bytes + self.cached_bytes
    }

    pub fn reuse_rate(self) -> f64 {
        let total = self.allocations.saturating_add(self.reuses);

        if total == 0 {
            return 0.0;
        }

        self.reuses as f64 / total as f64 * 100.0
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ResourceStats {
    pub textures: PoolStats,

    pub buffers: PoolStats,

    pub peak_bytes: u64,

    pub rejected_allocations: u64,
}

impl ResourceStats {
    pub fn active_bytes(self) -> u64 {
        self.textures.active_bytes + self.buffers.active_bytes
    }

    pub fn cached_bytes(self) -> u64 {
        self.textures.cached_bytes + self.buffers.cached_bytes
    }

    pub fn total_bytes(self) -> u64 {
        self.active_bytes() + self.cached_bytes()
    }

    pub fn total_resources(self) -> usize {
        self.textures.total_resources() + self.buffers.total_resources()
    }

    pub fn total_allocations(self) -> u64 {
        self.textures.allocations + self.buffers.allocations
    }

    pub fn total_reuses(self) -> u64 {
        self.textures.reuses + self.buffers.reuses
    }

    pub fn total_evictions(self) -> u64 {
        self.textures.evictions + self.buffers.evictions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuse_rate_is_calculated() {
        let stats = PoolStats {
            allocations: 2,
            reuses: 8,
            ..Default::default()
        };

        assert_eq!(stats.reuse_rate(), 80.0,);
    }

    #[test]
    fn empty_pool_has_zero_reuse_rate() {
        assert_eq!(PoolStats::default().reuse_rate(), 0.0,);
    }

    #[test]
    fn resource_memory_is_combined() {
        let stats = ResourceStats {
            textures: PoolStats {
                active_bytes: 1024,
                cached_bytes: 512,
                ..Default::default()
            },

            buffers: PoolStats {
                active_bytes: 256,
                cached_bytes: 128,
                ..Default::default()
            },

            ..Default::default()
        };

        assert_eq!(stats.total_bytes(), 1920,);
    }
}
