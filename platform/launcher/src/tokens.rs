//! Design tokens for the launcher, mirrored from the root `DESIGN.md`.
//!
//! The values are copied by hand; `tests::every_token_matches_design_md` fails when this
//! file and `DESIGN.md` drift apart.

#![expect(
    clippy::unreadable_literal,
    reason = "colours read as #RRGGBB, the way DESIGN.md writes them"
)]

use rune::{Color, Family};

/// One named colour token: the name used in `DESIGN.md` and its sRGB value.
pub(crate) struct Token {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read only by the DESIGN.md drift test")
    )]
    pub(crate) name: &'static str,
    pub(crate) rgb: u32,
}

impl Token {
    pub(crate) fn color(&self) -> Color {
        Color::srgb(self.rgb)
    }
}

macro_rules! tokens {
    ($($ident:ident = $name:literal, $rgb:literal;)*) => {
        $(pub(crate) const $ident: Token = Token { name: $name, rgb: $rgb };)*
        /// Every colour token, for the drift and contrast tests.
        #[cfg(test)]
        pub(crate) const ALL: &[Token] = &[$($ident),*];
    };
}

tokens! {
    INK_950 = "ink-950", 0x090B0B;
    INK_900 = "ink-900", 0x0F1212;
    INK_850 = "ink-850", 0x151919;
    INK_800 = "ink-800", 0x1C2121;
    INK_700 = "ink-700", 0x283030;
    VELLUM_100 = "vellum-100", 0xEEE7D7;
    VELLUM_300 = "vellum-300", 0xB9B2A2;
    VELLUM_500 = "vellum-500", 0x918C80;
    BRASS_300 = "brass-300", 0xE4C07F;
    BRASS_400 = "brass-400", 0xD4A95F;
    BRASS_500 = "brass-500", 0xB78D49;
    VERDIGRIS_400 = "verdigris-400", 0x62B6A0;
    LACRE_400 = "lacre-400", 0xE27D6E;
    SKY_900 = "sky-900", 0x0B1315;
    SKY_700 = "sky-700", 0x213031;
    HORIZON_500 = "horizon-500", 0x7A5A40;
    RIDGE_FAR = "ridge-far", 0x34403D;
    RIDGE_MID = "ridge-mid", 0x1F2A28;
    RIDGE_NEAR = "ridge-near", 0x101716;
    SHORE = "shore", 0x070909;
    SEA_900 = "sea-900", 0x0C1517;
}

/// Hairlines are primary text at 9 % over any ink surface.
pub(crate) fn hairline() -> Color {
    VELLUM_100.color().alpha(0.09)
}

/// Sizes in points. Everything sits on a 4 pt grid.
pub(crate) mod space {
    pub(crate) const TOP_BAR: f32 = 56.0;
    pub(crate) const DOCK: f32 = 96.0;
    /// The page margin; the brand, the headline, the news and the world picker share it.
    pub(crate) const MARGIN: f32 = 40.0;
    pub(crate) const MARGIN_NARROW: f32 = 28.0;
    pub(crate) const CARD: f32 = 20.0;
    pub(crate) const BUTTON: f32 = 40.0;
    pub(crate) const BUTTON_SMALL: f32 = 32.0;
    pub(crate) const PLAY_W: f32 = 216.0;
    pub(crate) const PLAY_H: f32 = 56.0;
    pub(crate) const ROW: f32 = 56.0;
    pub(crate) const DRAWER: f32 = 480.0;
    pub(crate) const SHEET: f32 = 600.0;

    /// The margin for a window this wide.
    pub(crate) fn margin(width: f32) -> f32 {
        if width >= 1200.0 {
            MARGIN
        } else {
            MARGIN_NARROW
        }
    }
}

pub(crate) mod radius {
    pub(crate) const KEYCAP: f32 = 4.0;
    pub(crate) const CONTROL: f32 = 6.0;
    pub(crate) const CARD: f32 = 8.0;
    pub(crate) const SHEET: f32 = 12.0;
}

/// Springs with no bounce: interface state changes are quick and settle, never wobble.
pub(crate) mod motion {
    use rune::Spring;
    pub(crate) const STATE_CHANGE: Spring = Spring::new(0.14, 0.0);
    pub(crate) const PROGRESS: Spring = Spring::new(0.3, 0.0);
}

/// The display serif, bundled (SIL OFL 1.1, see `assets/fonts/Newsreader-OFL.txt`).
pub(crate) const SERIF: Family = Family::Named("Newsreader");

pub(crate) mod type_ {
    use super::SERIF;
    use rune::{Family, TextStyle};

    /// The Play page headline: the one big serif line in the window.
    pub(crate) const DISPLAY_XL: TextStyle = TextStyle::new(52.0, 400.0).family(SERIF).lh(56.0);
    pub(crate) const DISPLAY_LG: TextStyle = TextStyle::new(36.0, 400.0).family(SERIF).lh(40.0);
    pub(crate) const HEADLINE: TextStyle = TextStyle::new(24.0, 400.0).family(SERIF).lh(28.0);
    pub(crate) const WORDMARK: TextStyle = TextStyle::new(22.0, 500.0).family(SERIF).lh(24.0);
    pub(crate) const MONOGRAM: TextStyle = TextStyle::new(20.0, 400.0).family(SERIF).lh(24.0);
    pub(crate) const TITLE: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0);
    pub(crate) const BODY: TextStyle = TextStyle::new(15.0, 400.0).lh(23.0);
    pub(crate) const BODY_SM: TextStyle = TextStyle::new(13.0, 400.0).lh(20.0);
    pub(crate) const LABEL: TextStyle = TextStyle::new(13.0, 500.0).lh(16.0);
    pub(crate) const NAV: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0);
    pub(crate) const PLAY: TextStyle = TextStyle::new(17.0, 600.0).lh(20.0);
    pub(crate) const CAPTION: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
    pub(crate) const META: TextStyle = TextStyle::new(12.0, 400.0)
        .family(Family::SystemMono)
        .lh(16.0)
        .features("'tnum' 1");
}

/// The interface face; bundled because passing any font replaces rune's own.
pub(crate) const BODY_FAMILY: &str = "Inter";

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN_MD: &str = include_str!("../../../DESIGN.md");

    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((rgb >> shift) & 0xFF) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    pub(crate) fn contrast(a: u32, b: u32) -> f64 {
        let (hi, lo) = {
            let (x, y) = (luminance(a), luminance(b));
            if x > y { (x, y) } else { (y, x) }
        };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn every_token_matches_design_md() {
        for token in ALL {
            let line = format!("{}: \"#{:06X}\"", token.name, token.rgb);
            assert!(DESIGN_MD.contains(&line), "DESIGN.md lacks `{line}`");
        }
        assert!(DESIGN_MD.contains(BODY_FAMILY));
        assert!(DESIGN_MD.contains("Newsreader"));
    }

    /// The YAML block of `DESIGN.md` between `start:` and the next top-level key.
    fn section(start: &str) -> &'static str {
        let from = DESIGN_MD
            .find(&format!("\n{start}:\n"))
            .unwrap_or_else(|| unreachable!("DESIGN.md has no {start} section"));
        let body = &DESIGN_MD[from + start.len() + 3..];
        let end = body
            .split_inclusive('\n')
            .take_while(|line| line.starts_with("  "))
            .map(str::len)
            .sum();
        &body[..end]
    }

    #[test]
    fn type_spacing_and_radii_match_design_md() {
        use rune::TextStyle;
        let styles: [(&str, TextStyle); 13] = [
            ("display-xl", type_::DISPLAY_XL),
            ("display-lg", type_::DISPLAY_LG),
            ("headline", type_::HEADLINE),
            ("wordmark", type_::WORDMARK),
            ("monogram", type_::MONOGRAM),
            ("play", type_::PLAY),
            ("title", type_::TITLE),
            ("body", type_::BODY),
            ("nav", type_::NAV),
            ("body-sm", type_::BODY_SM),
            ("label", type_::LABEL),
            ("caption", type_::CAPTION),
            ("meta", type_::META),
        ];
        let typography = section("typography");
        for (name, style) in styles {
            let family = if style.family == SERIF {
                "Newsreader"
            } else if style.family == Family::SystemMono {
                "\"Cascadia Mono, Consolas, ui-monospace\""
            } else {
                BODY_FAMILY
            };
            let line = format!(
                "  {name}: {{ fontFamily: {family}, fontSize: {}px, fontWeight: {}, lineHeight: {}px",
                style.size, style.weight, style.line_height
            );
            assert!(typography.contains(&line), "DESIGN.md lacks `{line}`");
        }
        let spacing = section("spacing");
        for (name, value) in [
            ("margin", space::MARGIN),
            ("margin-narrow", space::MARGIN_NARROW),
            ("top-bar", space::TOP_BAR),
            ("dock", space::DOCK),
            ("card", space::CARD),
            ("row", space::ROW),
            ("button", space::BUTTON),
            ("button-small", space::BUTTON_SMALL),
            ("drawer", space::DRAWER),
            ("sheet", space::SHEET),
        ] {
            let line = format!("  {name}: {value}px\n");
            assert!(spacing.contains(&line), "DESIGN.md spacing lacks `{line}`");
        }
        let play = format!("  play: {}px x {}px\n", space::PLAY_W, space::PLAY_H);
        assert!(spacing.contains(&play), "DESIGN.md spacing lacks `{play}`");
        let rounded = section("rounded");
        for (name, value) in [
            ("keycap", radius::KEYCAP),
            ("control", radius::CONTROL),
            ("card", radius::CARD),
            ("sheet", radius::SHEET),
        ] {
            let line = format!("  {name}: {value}px\n");
            assert!(rounded.contains(&line), "DESIGN.md rounded lacks `{line}`");
        }
    }

    #[test]
    fn text_roles_reach_wcag_aa_on_every_surface() {
        for surface in [INK_950, INK_900, INK_850, INK_800, SKY_900, SEA_900] {
            for text in [
                VELLUM_100,
                VELLUM_300,
                VELLUM_500,
                BRASS_400,
                VERDIGRIS_400,
                LACRE_400,
            ] {
                let ratio = contrast(text.rgb, surface.rgb);
                assert!(
                    ratio >= 4.5,
                    "{} on {} is {ratio:.2}:1",
                    text.name,
                    surface.name
                );
            }
        }
    }

    #[test]
    fn the_play_button_carries_dark_text_in_every_state() {
        // AAA at rest and on hover; the pressed shade still clears AA.
        for (fill, floor) in [(BRASS_400, 7.0), (BRASS_300, 7.0), (BRASS_500, 4.5)] {
            let ratio = contrast(INK_950.rgb, fill.rgb);
            assert!(ratio >= floor, "ink-950 on {} is {ratio:.2}:1", fill.name);
        }
    }

    #[test]
    fn hairlines_and_tracks_stay_visible() {
        // WCAG 1.4.11: a progress track and its fill need 3:1 against each other.
        assert!(contrast(BRASS_400.rgb, INK_700.rgb) >= 3.0);
        assert!(contrast(VERDIGRIS_400.rgb, INK_700.rgb) >= 3.0);
    }
}
