//! Selectable color themes ("Tema").
//!
//! The user's choice is stored in `settings.json` (`theme`) and applied at
//! startup and whenever another option is picked in the settings dialog.

use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};

use crate::i18n::Strings;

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

    /// Localized label shown in the theme picker.
    pub fn label(self, strings: &Strings) -> &'static str {
        match self {
            Self::Dark => strings.theme_dark,
            Self::Light => strings.theme_light,
            Self::Green => strings.theme_green,
            Self::Blue => strings.theme_blue,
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
    const GREEN: Self = Self {
        panel_fill: Color32::from_rgb(0xe8, 0xf2, 0xea),
        window_fill: Color32::from_rgb(0xf3, 0xfa, 0xf4),
        border: Color32::from_rgb(0xb7, 0xcf, 0xbf),
        faint_bg: Color32::from_rgb(0xdc, 0xeb, 0xe0),
        extreme_bg: Color32::from_rgb(0xfb, 0xfe, 0xfb),
        selection_bg: Color32::from_rgb(0x3f, 0x94, 0x68),
        selection_text: Color32::from_rgb(0xf2, 0xfb, 0xf5),
        accent: Color32::from_rgb(0x2c, 0x7a, 0x54),
        warn: Color32::from_rgb(0x9a, 0x5b, 0x00),
        error: Color32::from_rgb(0xb3, 0x26, 0x1e),
        text: Color32::from_rgb(0x1d, 0x2b, 0x22),
        widget_bg: Color32::from_rgb(0xd3, 0xe6, 0xd8),
        button_bg: Color32::from_rgb(0xdc, 0xeb, 0xe0),
        hover_bg: Color32::from_rgb(0xcd, 0xe3, 0xd4),
        active_bg: Color32::from_rgb(0xb9, 0xd6, 0xc3),
        hover_border: Color32::from_rgb(0x5b, 0x8f, 0x72),
        hover_text: Color32::from_rgb(0x12, 0x20, 0x1a),
    };

    const BLUE: Self = Self {
        panel_fill: Color32::from_rgb(0xe9, 0xf0, 0xfb),
        window_fill: Color32::from_rgb(0xf4, 0xf8, 0xfe),
        border: Color32::from_rgb(0xb9, 0xc9, 0xe4),
        faint_bg: Color32::from_rgb(0xdd, 0xe8, 0xf8),
        extreme_bg: Color32::from_rgb(0xfc, 0xfd, 0xff),
        selection_bg: Color32::from_rgb(0x3b, 0x6f, 0xd4),
        selection_text: Color32::from_rgb(0xf3, 0xf8, 0xff),
        accent: Color32::from_rgb(0x2c, 0x58, 0xad),
        warn: Color32::from_rgb(0x9a, 0x5b, 0x00),
        error: Color32::from_rgb(0xb3, 0x26, 0x1e),
        text: Color32::from_rgb(0x18, 0x23, 0x35),
        widget_bg: Color32::from_rgb(0xcd, 0xdc, 0xf3),
        button_bg: Color32::from_rgb(0xd9, 0xe4, 0xf6),
        hover_bg: Color32::from_rgb(0xc6, 0xd6, 0xf0),
        active_bg: Color32::from_rgb(0xb0, 0xc5, 0xe8),
        hover_border: Color32::from_rgb(0x5e, 0x80, 0xc0),
        hover_text: Color32::from_rgb(0x0f, 0x18, 0x29),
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
    fn labels_are_distinct_localized_words() {
        for (code, expected) in [
            ("id", ["Gelap", "Terang", "Hijau", "Biru"]),
            ("en", ["Dark", "Light", "Green", "Blue"]),
        ] {
            let strings = crate::i18n::language(code).unwrap().strings;
            let labels: Vec<&str> = ThemeChoice::ALL.iter().map(|t| t.label(strings)).collect();
            assert_eq!(labels, expected, "{code}");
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
