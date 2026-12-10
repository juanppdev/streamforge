use std::time::Duration;

use streamforge_core::{Result, StreamForgeError};

pub const MIB: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct MemoryBudget {
    pub max_total_bytes: u64,

    pub max_cached_bytes: u64,

    pub max_idle_time: Duration,
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self {
            max_total_bytes: 256 * MIB,

            max_cached_bytes: 32 * MIB,

            max_idle_time: Duration::from_secs(10),
        }
    }
}

impl MemoryBudget {
    pub fn low_power() -> Self {
        Self {
            max_total_bytes: 256 * MIB,

            max_cached_bytes: 8 * MIB,

            max_idle_time: Duration::from_secs(3),
        }
    }

    pub fn validate(self) -> Result<()> {
        if self.max_total_bytes == 0
            || self.max_cached_bytes > self.max_total_bytes
            || self.max_idle_time.is_zero()
        {
            return Err(StreamForgeError::Rendering(
                "Invalid GPU memory budget".into(),
            ));
        }

        Ok(())
    }

    pub fn can_allocate(self, current_bytes: u64, requested_bytes: u64) -> bool {
        current_bytes
            .checked_add(requested_bytes)
            .is_some_and(|total| total <= self.max_total_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_budget_is_valid() {
        assert!(MemoryBudget::default().validate().is_ok());
    }

    #[test]
    fn allocation_respects_budget() {
        let budget = MemoryBudget::default();

        assert!(budget.can_allocate(128 * MIB, 64 * MIB,));

        assert!(!budget.can_allocate(250 * MIB, 16 * MIB,));
    }

    #[test]
    fn allocation_overflow_is_rejected() {
        assert!(!MemoryBudget::default().can_allocate(u64::MAX, 1));
    }

    #[test]
    fn low_power_reduces_cache() {
        let normal = MemoryBudget::default();

        let low = MemoryBudget::low_power();

        assert!(low.max_cached_bytes < normal.max_cached_bytes);

        assert!(low.max_idle_time < normal.max_idle_time);
    }
}
