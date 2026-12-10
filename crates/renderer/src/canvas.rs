use streamforge_core::{CanvasOrientation, Resolution};

#[derive(Debug, Clone)]
pub struct Canvas {
    pub name: String,
    pub resolution: Resolution,
    pub orientation: CanvasOrientation,
    pub enabled: bool,
}

impl Canvas {
    pub fn horizontal() -> Self {
        Self {
            name: "Horizontal".into(),
            resolution: Resolution::FULL_HD,
            orientation: CanvasOrientation::Horizontal,
            enabled: true,
        }
    }

    pub fn vertical() -> Self {
        Self {
            name: "Vertical".into(),
            resolution: Resolution::VERTICAL_FULL_HD,
            orientation: CanvasOrientation::Vertical,
            enabled: true,
        }
    }

    pub fn aspect_ratio(&self) -> f32 {
        if self.resolution.height == 0 {
            return 1.0;
        }

        self.resolution.width as f32 / self.resolution.height as f32
    }

    pub fn set_resolution(&mut self, resolution: Resolution) -> bool {
        if !resolution.is_valid() {
            return false;
        }

        let valid_orientation = match self.orientation {
            CanvasOrientation::Horizontal => resolution.width >= resolution.height,
            CanvasOrientation::Vertical => resolution.height > resolution.width,
        };

        if !valid_orientation {
            return false;
        }

        self.resolution = resolution;

        true
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn resolution_label(&self) -> String {
        format!("{} × {}", self.resolution.width, self.resolution.height)
    }

    pub fn fit_size(&self, max_width: f32, max_height: f32) -> (f32, f32) {
        let ratio = self.aspect_ratio();

        let width = max_width.max(0.0);
        let height = max_height.max(0.0);

        if width / ratio <= height {
            (width, width / ratio)
        } else {
            (height * ratio, height)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_aspect_ratio() {
        let canvas = Canvas::horizontal();

        assert!((canvas.aspect_ratio() - 16.0 / 9.0).abs() < 0.001);
    }

    #[test]
    fn vertical_aspect_ratio() {
        let canvas = Canvas::vertical();

        assert!((canvas.aspect_ratio() - 9.0 / 16.0).abs() < 0.001);
    }

    #[test]
    fn canvas_fits_available_space() {
        let canvas = Canvas::horizontal();

        let (width, height) = canvas.fit_size(800.0, 600.0);

        assert!(width <= 800.0);
        assert!(height <= 600.0);
    }

    #[test]
    fn rejects_wrong_orientation() {
        let mut canvas = Canvas::horizontal();

        assert!(!canvas.set_resolution(Resolution::VERTICAL_FULL_HD));
    }
}
