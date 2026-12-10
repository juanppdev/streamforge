#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum CanvasTestPattern {
    #[default]
    ColorBars = 0,
    Checkerboard = 1,
    Gradient = 2,
    Black = 3,
}

impl CanvasTestPattern {
    pub const ALL: [Self; 4] = [
        Self::ColorBars,
        Self::Checkerboard,
        Self::Gradient,
        Self::Black,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ColorBars => "Color Bars",
            Self::Checkerboard => "Checkerboard",
            Self::Gradient => "Gradient",
            Self::Black => "Black",
        }
    }

    pub const fn shader_value(self) -> u32 {
        self as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pattern_is_color_bars() {
        assert_eq!(CanvasTestPattern::default(), CanvasTestPattern::ColorBars);
    }

    #[test]
    fn shader_values_are_stable() {
        assert_eq!(CanvasTestPattern::ColorBars.shader_value(), 0);
        assert_eq!(CanvasTestPattern::Checkerboard.shader_value(), 1);
        assert_eq!(CanvasTestPattern::Gradient.shader_value(), 2);
        assert_eq!(CanvasTestPattern::Black.shader_value(), 3);
    }

    #[test]
    fn all_patterns_are_available() {
        assert_eq!(CanvasTestPattern::ALL.len(), 4);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CanvasUniforms {
    pub width: f32,
    pub height: f32,
    pub pattern: CanvasTestPattern,
}

impl CanvasUniforms {
    pub const SIZE: u64 = 16;

    pub fn new(width: u32, height: u32, pattern: CanvasTestPattern) -> Self {
        Self {
            width: width as f32,
            height: height as f32,
            pattern,
        }
    }

    pub fn to_bytes(self) -> [u8; 16] {
        let mut bytes = [0_u8; 16];

        bytes[0..4].copy_from_slice(&self.width.to_le_bytes());

        bytes[4..8].copy_from_slice(&self.height.to_le_bytes());

        bytes[8..12].copy_from_slice(&self.pattern.shader_value().to_le_bytes());

        bytes
    }
}

#[cfg(test)]
mod uniform_tests {
    use super::*;

    #[test]
    fn uniform_has_correct_size() {
        let uniforms = CanvasUniforms::new(1920, 1080, CanvasTestPattern::ColorBars);

        assert_eq!(uniforms.to_bytes().len(), 16);
    }

    #[test]
    fn uniform_has_correct_layout() {
        let uniforms = CanvasUniforms::new(1920, 1080, CanvasTestPattern::Gradient);

        let bytes = uniforms.to_bytes();

        assert_eq!(&bytes[0..4], &1920.0_f32.to_le_bytes());

        assert_eq!(&bytes[4..8], &1080.0_f32.to_le_bytes());

        assert_eq!(&bytes[8..12], &2_u32.to_le_bytes());

        assert_eq!(&bytes[12..16], &[0, 0, 0, 0]);
    }
}
