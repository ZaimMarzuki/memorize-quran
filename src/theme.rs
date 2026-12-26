//! Selectable color themes ("Tema").
//!
//! The user's choice is stored in `settings.json` (`theme`) and applied at
//! startup and whenever another option is picked in the "Tema" switcher.

use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};

/// The color theme chosen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Existing dark look: egui's standard dark visuals.
    #[default]
    Dark,
    /// Standard light look: egui's standard light visuals.
    Light,
    /// Light green theme (hijau muda).
    Green,
    /// Light blue theme (biru muda).
    Blue,
}

impl ThemeChoice {
    /// Every theme, in the order shown in the "Tema" switcher.
    pub const ALL: [ThemeChoice; 4] = [
        ThemeChoice::Dark,
        ThemeChoice::Light,
        ThemeChoice::Green,
        ThemeChoice::Blue,
    ];

    /// Indonesian label shown in the switcher.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Gelap",
            Self::Light => "Terang",
            Self::Green => "Hijau",
            Self::Blue => "Biru",
        }
    }

    /// The egui base theme (dark or light) this choice belongs to.
    pub fn egui_theme(self) -> egui::Theme {
        match self {
            Self::Dark => egui::Theme::Dark,
            Self::Light | Self::Green | Self::Blue => egui::Theme::Light,
        }
    }

    /// The egui visuals for this theme.
    pub fn visuals(self) -> egui::Visuals {
        match self {
            Self::Dark => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
            Self::Green => Palette::GREEN.visuals(),
            Self::Blue => Palette::BLUE.visuals(),
        }
    }
}

/// Apply `choice` to the whole app.
///
/// `set_theme` pins egui to the chosen dark/light base, taking it off
/// `ThemePreference::System` so the Windows light/dark setting cannot
/// override the app's theme; `set_visuals` then installs the exact palette on
/// that base. Applying a theme again (e.g. switching back to `Dark`) always
/// replaces the previous palette, so the four themes never mix.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(choice.egui_theme());
    ctx.set_visuals(choice.visuals());
}

/// Colors of one light-base tinted theme, applied on top of
/// [`egui::Visuals::light`] so text strokes and other unlisted fields stay at
/// egui's light defaults.
struct Palette {
    panel_fill: Color32,
    window_fill: Color32,
    border: Color32,
    faint_bg: Color32,
    extreme_bg: Color32,
    selection_bg: Color32,
    selection_text: Color32,
    accent: Color32,
    warn: Color32,
    error: Color32,
    text: Color32,
    /// Background of checkboxes, slider rails, etc.
    widget_bg: Color32,
    /// Resting button background.
    button_bg: Color32,
    /// Hovered button and widget background.
    hover_bg: Color32,
    /// Pressed button and widget background.
    active_bg: Color32,
    hover_border: Color32,
    hover_text: Color32,
}

impl Palette {
    /// Base color requested by the user: `#88e788`.
    const GREEN: Self = Self {
        panel_fill: Color32::from_rgb(0x88, 0xe7, 0x88),
        window_fill: Color32::from_rgb(0xb2, 0xef, 0xb2),
        border: Color32::from_rgb(0x62, 0xa6, 0x62),
        faint_bg: Color32::from_rgb(0x7d, 0xd5, 0x7d),
        extreme_bg: Color32::from_rgb(0xea, 0xfb, 0xea),
        selection_bg: Color32::from_rgb(0x2e, 0x7d, 0x32),
        selection_text: Color32::from_rgb(0xf0, 0xfa, 0xf0),
        accent: Color32::from_rgb(0x1b, 0x5e, 0x20),
        warn: Color32::from_rgb(0x7a, 0x4a, 0x00),
        error: Color32::from_rgb(0x99, 0x1a, 0x14),
        text: Color32::from_rgb(0x10, 0x2a, 0x14),
        widget_bg: Color32::from_rgb(0x78, 0xcb, 0x78),
        button_bg: Color32::from_rgb(0x9d, 0xeb, 0x9d),
        hover_bg: Color32::from_rgb(0xac, 0xee, 0xac),
        active_bg: Color32::from_rgb(0x75, 0xc7, 0x75),
        hover_border: Color32::from_rgb(0x52, 0x8b, 0x52),
        hover_text: Color32::from_rgb(0x08, 0x1a, 0x0a),
    };

    /// Base color requested by the user: `#90d5ff`.
    const BLUE: Self = Self {
        panel_fill: Color32::from_rgb(0x90, 0xd5, 0xff),
        window_fill: Color32::from_rgb(0xb7, 0xe4, 0xff),
        border: Color32::from_rgb(0x65, 0x95, 0xb2),
        faint_bg: Color32::from_rgb(0x85, 0xc4, 0xeb),
        extreme_bg: Color32::from_rgb(0xe7, 0xf6, 0xff),
        selection_bg: Color32::from_rgb(0x1a, 0x5f, 0xb4),
        selection_text: Color32::from_rgb(0xf0, 0xf8, 0xff),
        accent: Color32::from_rgb(0x0e, 0x48, 0x96),
        warn: Color32::from_rgb(0x7a, 0x4a, 0x00),
        error: Color32::from_rgb(0x99, 0x1a, 0x14),
        text: Color32::from_rgb(0x0c, 0x20, 0x36),
        widget_bg: Color32::from_rgb(0x7f, 0xbb, 0xe0),
        button_bg: Color32::from_rgb(0xa6, 0xdd, 0xff),
        hover_bg: Color32::from_rgb(0xb3, 0xe3, 0xff),
        active_bg: Color32::from_rgb(0x79, 0xb3, 0xd6),
        hover_border: Color32::from_rgb(0x54, 0x7c, 0x94),
        hover_text: Color32::from_rgb(0x06, 0x14, 0x24),
    };

    /// Light-mode visuals tinted with this palette.
    fn visuals(&self) -> egui::Visuals {
        let mut v = egui::Visuals::light();
        v.panel_fill = self.panel_fill;
        v.window_fill = self.window_fill;
        v.window_stroke = Stroke::new(1.0, self.border);
        v.faint_bg_color = self.faint_bg;
        v.extreme_bg_color = self.extreme_bg;
        v.code.bg_color = self.extreme_bg;
        v.selection.bg_fill = self.selection_bg;
        v.selection.stroke = Stroke::new(1.0, self.selection_text);
        v.hyperlink_color = self.accent;
        v.warn_fg_color = self.warn;
        v.error_fg_color = self.error;

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = self.panel_fill;
        w.noninteractive.weak_bg_fill = self.panel_fill;
        w.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, self.text);

        w.inactive.bg_fill = self.widget_bg;
        w.inactive.weak_bg_fill = self.button_bg;
        w.inactive.fg_stroke = Stroke::new(1.0, self.text);

        w.hovered.bg_fill = self.hover_bg;
        w.hovered.weak_bg_fill = self.hover_bg;
        w.hovered.bg_stroke = Stroke::new(1.0, self.hover_border);
        w.hovered.fg_stroke = Stroke::new(1.5, self.hover_text);

        w.active.bg_fill = self.active_bg;
        w.active.weak_bg_fill = self.active_bg;
        w.active.bg_stroke = Stroke::new(1.0, self.text);
        w.active.fg_stroke = Stroke::new(2.0, self.text);

        w.open.weak_bg_fill = self.button_bg;
        w.open.bg_fill = self.panel_fill;
        w.open.bg_stroke = Stroke::new(1.0, self.border);
        w.open.fg_stroke = Stroke::new(1.0, self.text);

        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Perceived brightness in 0..=1 (`Color32::intensity`, the luma egui uses).
    fn luminance(color: Color32) -> f32 {
        color.intensity()
    }

    /// Text color drawn by `ui.label` for these visuals.
    fn text_color(visuals: &egui::Visuals) -> Color32 {
        visuals
            .override_text_color
            .unwrap_or(visuals.widgets.noninteractive.fg_stroke.color)
    }

    #[test]
    fn all_contains_every_theme_once_in_order() {
        assert_eq!(ThemeChoice::ALL.len(), 4);
        assert_eq!(
            ThemeChoice::ALL,
            [
                ThemeChoice::Dark,
                ThemeChoice::Light,
                ThemeChoice::Green,
                ThemeChoice::Blue
            ]
        );
    }

    #[test]
    fn labels_are_distinct_indonesian_words() {
        let labels: Vec<&str> = ThemeChoice::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, ["Gelap", "Terang", "Hijau", "Biru"]);
        for (i, label) in labels.iter().enumerate() {
            assert!(!label.is_empty());
            assert!(
                label.chars().all(|c| c.is_ascii_alphabetic()),
                "label {label:?} should be a plain word"
            );
            for other in &labels[i + 1..] {
                assert_ne!(label, other, "labels must be distinct");
            }
        }
    }

    #[test]
    fn egui_theme_mapping() {
        assert_eq!(ThemeChoice::Dark.egui_theme(), egui::Theme::Dark);
        assert_eq!(ThemeChoice::Light.egui_theme(), egui::Theme::Light);
        assert_eq!(ThemeChoice::Green.egui_theme(), egui::Theme::Light);
        assert_eq!(ThemeChoice::Blue.egui_theme(), egui::Theme::Light);
    }

    #[test]
    fn dark_and_light_match_egui_defaults() {
        assert_eq!(ThemeChoice::Dark.visuals(), egui::Visuals::dark());
        assert_eq!(ThemeChoice::Light.visuals(), egui::Visuals::light());
    }

    #[test]
    fn tinted_themes_are_light_with_their_hue() {
        let light_panel = egui::Visuals::light().panel_fill;
        for (choice, is_green) in [(ThemeChoice::Green, true), (ThemeChoice::Blue, false)] {
            let v = choice.visuals();
            assert!(!v.dark_mode, "{choice:?} should be a light theme");
            assert_ne!(v.panel_fill, light_panel, "{choice:?} should be tinted");
            let panel = v.panel_fill;
            if is_green {
                assert!(panel.g() > panel.r() && panel.g() > panel.b());
            } else {
                assert!(panel.b() > panel.r() && panel.b() > panel.g());
            }
            // The background surfaces are tinted too, not left at egui's greys.
            for surface in [
                v.window_fill,
                v.faint_bg_color,
                v.extreme_bg_color,
                v.widgets.inactive.bg_fill,
                v.widgets.inactive.weak_bg_fill,
            ] {
                assert_ne!(surface, panel);
                if is_green {
                    assert!(surface.g() >= surface.r() && surface.g() >= surface.b());
                } else {
                    assert!(surface.b() >= surface.r() && surface.b() >= surface.g());
                }
            }
        }
    }

    #[test]
    fn tinted_themes_use_the_requested_base_colors() {
        assert_eq!(
            ThemeChoice::Green.visuals().panel_fill,
            Color32::from_rgb(0x88, 0xe7, 0x88)
        );
        assert_eq!(
            ThemeChoice::Blue.visuals().panel_fill,
            Color32::from_rgb(0x90, 0xd5, 0xff)
        );
    }

    #[test]
    fn visuals_are_pairwise_different() {
        for (i, a) in ThemeChoice::ALL.iter().enumerate() {
            for b in &ThemeChoice::ALL[i + 1..] {
                assert_ne!(a.visuals(), b.visuals(), "{a:?} and {b:?} must differ");
            }
        }
    }

    #[test]
    fn text_has_strong_contrast_with_backgrounds() {
        for choice in ThemeChoice::ALL {
            let v = choice.visuals();

            let panel_diff = (luminance(text_color(&v)) - luminance(v.panel_fill)).abs();
            assert!(
                panel_diff > 0.4,
                "{choice:?}: text vs panel contrast {panel_diff:.2} is too low"
            );

            let button_fg = v.widgets.inactive.fg_stroke.color;
            let button_bg = v.widgets.inactive.weak_bg_fill;
            let button_diff = (luminance(button_fg) - luminance(button_bg)).abs();
            assert!(
                button_diff > 0.4,
                "{choice:?}: button text vs button background contrast {button_diff:.2} is too low"
            );

            let selection_diff =
                (luminance(v.selection.stroke.color) - luminance(v.selection.bg_fill)).abs();
            assert!(
                selection_diff > 0.4,
                "{choice:?}: selected text vs selection background contrast {selection_diff:.2} is too low"
            );

            // Dark themes keep light text; the light theme keeps dark text.
            if v.dark_mode {
                assert!(luminance(text_color(&v)) > luminance(v.panel_fill));
            } else {
                assert!(luminance(text_color(&v)) < luminance(v.panel_fill));
            }
        }
    }

    #[test]
    fn serde_uses_snake_case_names() {
        let expected = [
            (ThemeChoice::Dark, "dark"),
            (ThemeChoice::Light, "light"),
            (ThemeChoice::Green, "green"),
            (ThemeChoice::Blue, "blue"),
        ];
        for (choice, name) in expected {
            let json = serde_json::to_string(&choice).unwrap();
            assert_eq!(json, format!("\"{name}\""));
            let parsed: ThemeChoice = serde_json::from_str(&json).unwrap();
            assert_eq!(parsed, choice);
        }
        assert_eq!(
            serde_json::from_str::<ThemeChoice>("\"green\"").unwrap(),
            ThemeChoice::Green
        );
        assert_eq!(
            serde_json::from_str::<ThemeChoice>("\"blue\"").unwrap(),
            ThemeChoice::Blue
        );
        // The removed light-tinted variants are not accepted.
        assert!(serde_json::from_str::<ThemeChoice>("\"light_green\"").is_err());
        assert!(serde_json::from_str::<ThemeChoice>("\"light_blue\"").is_err());
    }

    #[test]
    fn apply_sets_theme_and_visuals() {
        let ctx = egui::Context::default();
        for choice in ThemeChoice::ALL {
            apply(&ctx, choice);
            assert_eq!(ctx.theme(), choice.egui_theme());
            assert_eq!(ctx.global_style().visuals, choice.visuals());
        }
        // Switching away and back restores the exact previous visuals.
        apply(&ctx, ThemeChoice::Green);
        apply(&ctx, ThemeChoice::Light);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(ctx.global_style().visuals, egui::Visuals::light());
        apply(&ctx, ThemeChoice::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert_eq!(ctx.global_style().visuals, egui::Visuals::dark());
    }
}
