#[derive(Debug, Clone, Copy, Default)]
pub struct CanvasRenderStats {
    pub submitted_frames: u64,
    pub render_passes: u64,
    pub skipped_frames: u64,
    pub resize_count: u64,
    pub pattern_changes: u64,
    pub target_memory_bytes: u64,
    pub last_submission_ms: f64,
}

impl CanvasRenderStats {
    pub fn record_render(&mut self, elapsed_ms: f64) {
        self.submitted_frames = self.submitted_frames.saturating_add(1);

        self.render_passes = self.render_passes.saturating_add(1);

        self.last_submission_ms = elapsed_ms;
    }

    pub fn record_skip(&mut self) {
        self.skipped_frames = self.skipped_frames.saturating_add(1);
    }

    pub fn record_resize(&mut self) {
        self.resize_count = self.resize_count.saturating_add(1);
    }

    pub fn record_pattern_change(&mut self) {
        self.pattern_changes = self.pattern_changes.saturating_add(1);
    }

    pub fn set_target_memory(&mut self, bytes: u64) {
        self.target_memory_bytes = bytes;
    }

    pub fn target_memory_mib(&self) -> f64 {
        self.target_memory_bytes as f64 / 1_048_576.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_counters_are_zero() {
        let stats = CanvasRenderStats::default();

        assert_eq!(stats.submitted_frames, 0);
        assert_eq!(stats.render_passes, 0);
        assert_eq!(stats.target_memory_bytes, 0);
    }

    #[test]
    fn render_updates_counters() {
        let mut stats = CanvasRenderStats::default();

        stats.record_render(0.5);

        assert_eq!(stats.submitted_frames, 1);
        assert_eq!(stats.render_passes, 1);
        assert_eq!(stats.last_submission_ms, 0.5);
    }

    #[test]
    fn skipped_frame_does_not_submit() {
        let mut stats = CanvasRenderStats::default();

        stats.record_skip();

        assert_eq!(stats.skipped_frames, 1);
        assert_eq!(stats.submitted_frames, 0);
        assert_eq!(stats.render_passes, 0);
    }

    #[test]
    fn memory_conversion_is_correct() {
        let mut stats = CanvasRenderStats::default();

        stats.set_target_memory(8 * 1_048_576);

        assert_eq!(stats.target_memory_mib(), 8.0);
    }

    #[test]
    fn resize_counter_is_updated() {
        let mut stats = CanvasRenderStats::default();

        stats.record_resize();

        assert_eq!(stats.resize_count, 1);
    }

    #[test]
    fn pattern_counter_is_updated() {
        let mut stats = CanvasRenderStats::default();

        stats.record_pattern_change();

        assert_eq!(stats.pattern_changes, 1);
    }
}
