//! haiiro's design tokens.
//!
//! The colours are generated at build time from `theme/haiiro.nix` ([`palette`]). Everything else
//! (the inks made of them, type, space, borders, the fixed sizes) follows the design system's
//! `tokens.json`; those are not in `theme/haiiro.nix`, so they are written out here.

use gpui::{Hsla, Pixels, px, rgb};

/// The palette, straight from `theme/haiiro.nix`: one `u32` (`0xrrggbb`) per colour.
pub mod palette {
    include!(concat!(env!("OUT_DIR"), "/haiiro_colors.rs"));
}

/// A palette entry as a gpui colour.
pub fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

/// A colour by what it is used for. `C1`..`C8` are the design system's ink classes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ink {
    /// Body text.
    #[default]
    Text,
    /// Secondary text that must stay readable at 16px.
    Subtle,
    /// c1: labels and quiet info. 3.4:1 on base, so labels only.
    Muted,
    /// c2: the `@` of a prompt, critical, refuses or deletes.
    Love,
    /// c3: commands, "it needs you", the one button that acts.
    Gold,
    /// c4: narration and the `»` arrow.
    Rose,
    /// c5: the window frame, the current thing. Borders and short words only.
    Pine,
    /// c6: paths, values, headings inside windows, done.
    Foam,
    /// c7: files, arguments, secrets.
    Iris,
    /// c8: the night sky; knocked-out text.
    Base,
    /// The window fill; text on the light inks.
    Surface,
    /// Raised layers and the selected row's band.
    Overlay,
    /// The band under a focused field.
    HighlightLow,
    /// Hover bands, the selection.
    HighlightMed,
    /// The strongest highlight.
    HighlightHigh,
    /// Text at 55%: kv labels, counts, inactive chips.
    InkMuted,
    /// Text at 25%: hairlines between rows.
    InkHairline,
    /// Text at 14%: the empty part of a track.
    InkTrack,
}

impl Ink {
    /// c1, labels.
    pub const C1: Ink = Ink::Muted;
    /// c2, love.
    pub const C2: Ink = Ink::Love;
    /// c3, gold.
    pub const C3: Ink = Ink::Gold;
    /// c4, rose.
    pub const C4: Ink = Ink::Rose;
    /// c5, pine.
    pub const C5: Ink = Ink::Pine;
    /// c6, foam.
    pub const C6: Ink = Ink::Foam;
    /// c7, iris.
    pub const C7: Ink = Ink::Iris;
    /// c8, base.
    pub const C8: Ink = Ink::Base;

    /// The colour itself.
    pub fn color(self) -> Hsla {
        use palette::*;
        match self {
            Ink::Text => hex(TEXT),
            Ink::Subtle => hex(SUBTLE),
            Ink::Muted => hex(MUTED),
            Ink::Love => hex(LOVE),
            Ink::Gold => hex(GOLD),
            Ink::Rose => hex(ROSE),
            Ink::Pine => hex(PINE),
            Ink::Foam => hex(FOAM),
            Ink::Iris => hex(IRIS),
            Ink::Base => hex(BASE),
            Ink::Surface => hex(SURFACE),
            Ink::Overlay => hex(OVERLAY),
            Ink::HighlightLow => hex(HIGHLIGHT_LOW),
            Ink::HighlightMed => hex(HIGHLIGHT_MED),
            Ink::HighlightHigh => hex(HIGHLIGHT_HIGH),
            Ink::InkMuted => hex(TEXT).opacity(0.55),
            Ink::InkHairline => hex(TEXT).opacity(0.25),
            Ink::InkTrack => hex(TEXT).opacity(0.14),
        }
    }

    /// What is written on a block of this ink (an InkButton, a band): text on pine and muted,
    /// surface on the light inks.
    pub fn on(self) -> Ink {
        match self {
            Ink::Muted | Ink::Pine | Ink::Base | Ink::Surface | Ink::Overlay => Ink::Text,
            Ink::HighlightLow | Ink::HighlightMed | Ink::HighlightHigh => Ink::Text,
            _ => Ink::Surface,
        }
    }
}

impl From<Ink> for Hsla {
    fn from(ink: Ink) -> Hsla {
        ink.color()
    }
}

/// `veil-heavy`: base at 55%, under the dither veil of a full-screen panel.
pub fn veil_heavy() -> Hsla {
    hex(palette::BASE).opacity(0.55)
}

/// A type style from the design system. Sizes are CSS pixels; the bitmap face is crisp at 16 and
/// 32 and softer in between, as on the site.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// 16px, everything.
    #[default]
    Body,
    /// 32px: the VGA face at 2x. Big readouts, names.
    Nav,
    /// 20px: a key stat's value.
    ValueLg,
    /// 14px uppercase with tracking: stat block headings.
    HeadingSm,
    /// 14px: code blocks, progress heads, footers of dense widgets.
    Code,
    /// 13px: dense list rows.
    Small,
    /// 12px uppercase with tracking: kv labels, list group headings.
    Label,
    /// 12px: hints, descriptions, chips, key caps, footers.
    Caption,
    /// 11px uppercase with tracking: badges.
    Badge,
}

impl Role {
    /// Font size in pixels.
    pub const fn size(self) -> f32 {
        match self {
            Role::Body => 16.,
            Role::Nav => 32.,
            Role::ValueLg => 20.,
            Role::HeadingSm | Role::Code => 14.,
            Role::Small => 13.,
            Role::Label | Role::Caption => 12.,
            Role::Badge => 11.,
        }
    }

    /// Whether the role is written in capitals.
    pub const fn caps(self) -> bool {
        matches!(self, Role::HeadingSm | Role::Label | Role::Badge)
    }

    /// Extra space after each glyph: 0.08em (0.06em for badges), in whole pixels.
    pub const fn tracking(self) -> f32 {
        if self.caps() { 1. } else { 0. }
    }

    /// The line box: 1.15 times the size, as a whole pixel so the bitmap face never lands
    /// between rows.
    pub fn line_box(self) -> Pixels {
        line_box(self.size())
    }

    /// 1ch of the VGA face at this size.
    pub fn ch(self) -> Pixels {
        px(self.size() / 2.)
    }
}

/// The line box of a font size: 1.15 times the size, rounded to a whole pixel.
pub fn line_box(size: f32) -> Pixels {
    px((size * LINE_HEIGHT).round())
}

/// Line height of every style.
pub const LINE_HEIGHT: f32 = 1.15;
/// 1ch at the body size: the VGA face is 8 pixels wide.
pub const CH: Pixels = px(8.);
/// The body line box (16px at 1.15).
pub const LINE: Pixels = px(18.);

/// `space-1`: chip gaps, progress label gap.
pub const SPACE_1: Pixels = px(4.);
/// `space-2`: heading to content.
pub const SPACE_2: Pixels = px(8.);
/// `space-3`: card padding, list gaps.
pub const SPACE_3: Pixels = px(12.);
/// `space-4`: stat panel cell padding.
pub const SPACE_4: Pixels = px(16.);
/// `space-6`: between blocks.
pub const SPACE_6: Pixels = px(24.);
/// `space-8`: between nav links.
pub const SPACE_8: Pixels = px(32.);
/// `space-12`: content inset.
pub const SPACE_12: Pixels = px(50.);
/// `space-20`: a window's margin to the viewport.
pub const SPACE_20: Pixels = px(80.);

/// `border-hairline`: stat panels, tracks, chips.
pub const BORDER_HAIRLINE: Pixels = px(1.);
/// `border-divider`: a seam in overlay.
pub const BORDER_DIVIDER: Pixels = px(3.);
/// `border-window`: the double frame, drawn as 2px, 1px of surface, 2px.
pub const BORDER_WINDOW: Pixels = px(5.);

/// `toast-width`.
pub const TOAST_WIDTH: Pixels = px(420.);
/// Gap between stacked toasts, so the window labels clear each other.
pub const TOAST_GAP: Pixels = px(22.);
/// `panel-width`: summoned panels.
pub const PANEL_WIDTH: Pixels = px(640.);
/// Width of a Modal (896px when wide).
pub const MODAL_WIDTH: Pixels = px(520.);
/// Width of a wide Modal.
pub const MODAL_WIDTH_WIDE: Pixels = px(896.);
/// `dither-tile`: the 2x2 checker of the veil repeats every 4px.
pub const DITHER_TILE: Pixels = px(4.);
/// `blob-cell`: one block of the background.
pub const BLOB_CELL: f32 = 6.;
/// `shadow-title`: the hard offset under a display title, in base.
pub const SHADOW_TITLE: Pixels = px(8.);
/// Opacity of anything disabled or not applicable right now.
pub const DISABLED: f32 = 0.55;
/// Width of the foam focus outline, and how far out it sits.
pub const FOCUS_RING: Pixels = px(2.);

/// The size the appliance's apps are laid out for.
pub const SCREEN: (f32, f32) = (1280., 800.);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_the_design_system() {
        // Rosé Pine main, as the design system's tokens.json lists it.
        assert_eq!(palette::BASE, 0x191724);
        assert_eq!(palette::SURFACE, 0x1f1d2e);
        assert_eq!(palette::PINE, 0x31748f);
        assert_eq!(palette::TEXT, 0xe0def4);
        assert!(palette::ALL.len() >= 15);
    }

    #[test]
    fn line_boxes_are_whole_pixels() {
        assert_eq!(Role::Body.line_box(), px(18.));
        assert_eq!(Role::Nav.line_box(), px(37.));
        assert_eq!(Role::Caption.line_box(), px(14.));
        assert_eq!(Role::Code.line_box(), px(16.));
        assert_eq!(Role::Badge.line_box(), px(13.));
    }

    #[test]
    fn light_inks_carry_surface() {
        assert_eq!(Ink::Gold.on(), Ink::Surface);
        assert_eq!(Ink::Pine.on(), Ink::Text);
        assert_eq!(Ink::Muted.on(), Ink::Text);
    }
}
