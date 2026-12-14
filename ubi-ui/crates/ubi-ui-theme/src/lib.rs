//! Central semantic design tokens, shared by every native component.
/// Linear shader input is obtained from these sRGB channel values at rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub f32, pub f32, pub f32, pub f32);
impl Color {
    pub const fn rgb(hex: u32) -> Self {
        Self(
            ((hex >> 16) & 255) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0,
            (hex & 255) as f32 / 255.0,
            1.0,
        )
    }
    pub fn array(self) -> [f32; 4] {
        [self.0, self.1, self.2, self.3]
    }
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        Self(
            self.0 + (other.0 - self.0) * t,
            self.1 + (other.1 - self.1) * t,
            self.2 + (other.2 - self.2) * t,
            self.3 + (other.3 - self.3) * t,
        )
    }
}
/// Clone and override these public semantic tokens to define a custom theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub background: Color,
    pub surface: Color,
    pub raised: Color,
    pub text: Color,
    pub muted: Color,
    pub border: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
    pub control_height: f32,
    pub radius: f32,
    pub card_radius: f32,
    pub focus_width: f32,
    pub spacing: [f32; 7],
    pub font_size: f32,
    pub shadow: Color,
}
impl Theme {
    pub fn light() -> Self {
        Self {
            dark: false,
            background: Color::rgb(0xf4f6fb),
            surface: Color::rgb(0xffffff),
            raised: Color::rgb(0xe9edf6),
            text: Color::rgb(0x151d33),
            muted: Color::rgb(0x52617a),
            border: Color::rgb(0xd8dfeb),
            accent: Color::rgb(0x304fe0),
            on_accent: Color::rgb(0xffffff),
            danger: Color::rgb(0xb63142),
            success: Color::rgb(0x23734d),
            warning: Color::rgb(0x92621e),
            control_height: 40.0,
            radius: 8.0,
            card_radius: 16.0,
            focus_width: 2.0,
            spacing: [0.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0],
            font_size: 14.0,
            shadow: Color(0.07, 0.14, 0.32, 0.05),
        }
    }
    pub fn dark() -> Self {
        Self {
            dark: true,
            background: Color::rgb(0x0e1320),
            surface: Color::rgb(0x171f30),
            raised: Color::rgb(0x242f44),
            text: Color::rgb(0xf2f5ff),
            muted: Color::rgb(0xa9b7d0),
            border: Color::rgb(0x35425b),
            accent: Color::rgb(0x99b5ff),
            on_accent: Color::rgb(0x0c1839),
            danger: Color::rgb(0xff8b9b),
            success: Color::rgb(0x77c9a0),
            warning: Color::rgb(0xe3bd7f),
            ..Self::light()
        }
    }
    /// Resolve a subtree override; System inherits the selected OS theme.
    pub fn inherit(&self, mode: Option<&str>, system_dark: bool) -> Self {
        let dark = match mode {
            Some("Light") => false,
            Some("Dark") => true,
            Some("System") => system_dark,
            _ => self.dark,
        };
        if dark == self.dark {
            self.clone()
        } else if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
    pub fn tone(&self, tone: &str) -> Color {
        match tone {
            "Primary" => self.accent,
            "Success" => self.success,
            "Warning" => self.warning,
            "Danger" => self.danger,
            _ => self.muted,
        }
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subtree_inherits_custom_tokens_and_switches_modes() {
        let mut theme = Theme::light();
        theme.radius = 6.0;
        theme.accent = Color::rgb(0x006650);
        assert_eq!(theme.inherit(Some("Light"), true), theme);
        assert_eq!(theme.inherit(Some("System"), false), theme);
        assert_eq!(theme.inherit(None, false).radius, 6.0);
        assert!(theme.inherit(Some("Dark"), false).dark);
        assert!(theme.inherit(Some("System"), true).dark);
        assert_eq!(Color::rgb(0xffffff).mix(Color::rgb(0), 0.5).0, 0.5);
    }
}
