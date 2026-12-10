use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Debug, Clone, Copy, Default)]
pub struct PerformanceStats {
    pub fps: f32,
    pub frame_time_ms: f32,
    pub cpu_usage: f32,
    pub memory_mb: f64,
}

pub struct PerformanceMonitor {
    system: System,
    pid: Pid,

    stats: PerformanceStats,

    last_sample: Instant,

    frame_count: u32,
    logical_cpu_count: f32,
}

impl PerformanceMonitor {
    pub fn new() -> Self {
        let pid = Pid::from_u32(std::process::id());

        let logical_cpu_count = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1) as f32;

        let mut monitor = Self {
            system: System::new(),
            pid,
            stats: PerformanceStats::default(),
            last_sample: Instant::now(),
            frame_count: 0,
            logical_cpu_count,
        };

        monitor.refresh_process();

        monitor
    }

    pub fn update(&mut self) {
        self.frame_count = self.frame_count.saturating_add(1);

        let now = Instant::now();

        let elapsed = now.duration_since(self.last_sample);

        if elapsed < Duration::from_secs(1) {
            return;
        }

        let elapsed_seconds = elapsed.as_secs_f32();

        self.stats.fps = self.frame_count as f32 / elapsed_seconds;

        self.stats.frame_time_ms = elapsed_seconds * 1000.0 / self.frame_count.max(1) as f32;

        self.frame_count = 0;
        self.last_sample = now;

        self.refresh_process();
    }

    fn refresh_process(&mut self) {
        let pids = [self.pid];

        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&pids),
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );

        if let Some(process) = self.system.process(self.pid) {
            self.stats.cpu_usage = process.cpu_usage() / self.logical_cpu_count;

            self.stats.memory_mb = process.memory() as f64 / 1024.0 / 1024.0;
        }
    }

    pub fn stats(&self) -> PerformanceStats {
        self.stats
    }
}

impl Default for PerformanceMonitor {
    fn default() -> Self {
        Self::new()
    }
}
