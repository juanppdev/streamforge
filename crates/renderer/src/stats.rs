#[derive(Debug, Clone, Copy, Default)]
pub struct RendererStats {
    pub submitted_frames: u64,

    pub submitted_render_passes: u64,

    pub diagnostic_runs: u64,

    pub diagnostic_successes: u64,

    pub diagnostic_failures: u64,

    pub last_diagnostic_ms: f64,
}

impl RendererStats {
    pub fn register_submission(&mut self, render_passes: u64) {
        self.submitted_frames = self.submitted_frames.saturating_add(1);

        self.submitted_render_passes = self.submitted_render_passes.saturating_add(render_passes);
    }

    pub fn register_diagnostic(&mut self, success: bool, elapsed_ms: f64) {
        self.diagnostic_runs = self.diagnostic_runs.saturating_add(1);

        self.last_diagnostic_ms = elapsed_ms;

        if success {
            self.diagnostic_successes = self.diagnostic_successes.saturating_add(1);
        } else {
            self.diagnostic_failures = self.diagnostic_failures.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submission_updates_counters() {
        let mut stats = RendererStats::default();

        stats.register_submission(2);
        stats.register_submission(1);

        assert_eq!(stats.submitted_frames, 2);
        assert_eq!(stats.submitted_render_passes, 3);
    }

    #[test]
    fn successful_diagnostic_is_registered() {
        let mut stats = RendererStats::default();

        stats.register_diagnostic(true, 1.5);

        assert_eq!(stats.diagnostic_runs, 1);
        assert_eq!(stats.diagnostic_successes, 1);
        assert_eq!(stats.diagnostic_failures, 0);
        assert_eq!(stats.last_diagnostic_ms, 1.5);
    }

    #[test]
    fn failed_diagnostic_is_registered() {
        let mut stats = RendererStats::default();

        stats.register_diagnostic(false, 2.0);

        assert_eq!(stats.diagnostic_runs, 1);
        assert_eq!(stats.diagnostic_successes, 0);
        assert_eq!(stats.diagnostic_failures, 1);
    }
}
