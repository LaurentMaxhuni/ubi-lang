//! Portable style snapshot emitted by the documentation's Native tab.
use ubi_ui_core::{Error, Kind, View};
use ubi_ui_theme::{Color, Theme};

#[derive(Debug)]
pub struct PreviewStyle {
    pub(crate) theme: Theme,
    pub(crate) font: String,
    padding: f32,
}

impl std::str::FromStr for PreviewStyle {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Error> {
        let parts: Vec<_> = value.split(':').collect();
        let [font, size, padding, radius, mode, accent, ink, panel, border, bg, fg] =
            parts.as_slice()
        else {
            return Err("expected --style font:size:padding:radius:mode:accent:ink:panel:border:background:text".into());
        };
        ubi_ui_render::Text::font_bytes(font)?;
        fn number(raw: &str, min: u8, max: u8) -> Result<f32, Error> {
            raw.parse::<u8>()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .map(f32::from)
                .ok_or_else(|| Error(format!("style value must be in {min}..={max}")))
        }
        fn color(raw: &str) -> Result<Color, Error> {
            if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("style colors require six hex digits".into());
            }
            Ok(Color::rgb(
                u32::from_str_radix(raw, 16).map_err(|_| Error("invalid color".into()))?,
            ))
        }
        let mut theme = match *mode {
            "light" => Theme::light(),
            "dark" => Theme::dark(),
            _ => return Err("style mode must be light or dark".into()),
        };
        let padding = number(padding, 6, 18)?;
        theme.font_size = number(size, 12, 18)?;
        theme.control_height = (theme.font_size * 1.5 + 2.0 * padding + 2.0).max(44.0);
        theme.radius = number(radius, 0, 32)?;
        theme.card_radius = theme.radius;
        theme.accent = color(accent)?;
        theme.on_accent = color(ink)?;
        theme.surface = color(panel)?;
        theme.border = color(border)?;
        theme.background = color(bg)?;
        theme.text = color(fg)?;
        theme.muted = theme.text.mix(theme.background, 0.3);
        theme.raised = theme.surface.mix(theme.text, 0.07);
        Ok(Self {
            theme,
            font: font.to_string(),
            padding,
        })
    }
}

impl PreviewStyle {
    pub fn apply(&self, view: &mut View) {
        for node in view.nodes.values_mut() {
            let style = &mut node.style;
            if node.key == view.root {
                node.theme = Some(if self.theme.dark { "Dark" } else { "Light" }.into());
            }
            if style.font_size == 14.0 {
                style.font_size = self.theme.font_size;
            }
            match node.kind {
                Kind::Window => style.padding = self.padding * 2.0,
                Kind::Card => style.padding = self.padding * 1.5,
                Kind::Row if node.role == "toolbar" || node.role == "tablist" => {
                    style.gap = 2.;
                    style.padding = self.padding * 0.35;
                }
                Kind::Button
                | Kind::Toggle
                | Kind::Tab
                | Kind::ToggleItem
                | Kind::IconButton
                | Kind::MenuItem
                | Kind::OptionItem
                | Kind::TextInput
                | Kind::PasswordInput
                | Kind::NumberInput => {
                    style.min_height = style.min_height.max(self.theme.control_height);
                    style.padding = self.padding;
                }
                Kind::Slider => {
                    style.min_height = style
                        .min_height
                        .max(44.0 + self.theme.font_size * 1.5 + self.padding * 0.25)
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const STYLE: &str = "manrope:16:12:9:dark:80eeff:000000:222222:444444:101010:eeeeee";
    #[test]
    fn validates_style_and_keeps_surface_and_control_radii_equal() {
        let style = STYLE.parse::<PreviewStyle>().unwrap();
        assert_eq!(style.theme.accent, Color::rgb(0x80eeff));
        assert_eq!(style.theme.radius, 9.);
        assert_eq!(style.theme.card_radius, style.theme.radius);
        for bad in [
            "../file:16:12:9:dark",
            "manrope:16:19:9:dark",
            "manrope:16:12:33:dark",
            "manrope:16:12:9:auto",
        ] {
            assert!(STYLE
                .replace("manrope:16:12:9:dark", bad)
                .parse::<PreviewStyle>()
                .is_err());
        }
        assert!(STYLE
            .replace("80eeff", "zzzzzz")
            .parse::<PreviewStyle>()
            .is_err());
    }
}
