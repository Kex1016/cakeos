//! The fonts haiiro is set in, and how the kit finds them.
//!
//! The files are hecate's `haiiro-fonts` package: Cantrip in regular, bold, italic and bold
//! italic, Jacquard 24, GNU Unifont and Unifont Upper. They are not in this repository.
//! [`load`] reads them from, in order:
//!
//! 1. `$HAIIRO_FONTS_DIR` at run time,
//! 2. `HAIIRO_FONTS_DIR` as it was when the crate was built (the Nix build sets it to the
//!    `haiiro-fonts` store path, so the binary finds its fonts by itself),
//! 3. the system's fonts, which gpui already loads through fontconfig.
//!
//! Letters Cantrip lacks come from Unifont, which is drawn on the same 8x16 grid.

use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

use gpui::{App, Font, FontFallbacks, FontWeight, font};

/// The face everything is set in.
pub const MONO: &str = "Cantrip";
/// The blackletter display face, for one-word titles.
pub const DISPLAY: &str = "Jacquard 24";
/// The glyph fallback.
pub const FALLBACK: [&str; 2] = ["Unifont", "Unifont Upper"];

/// The mono stack: Cantrip, Unifont, Unifont Upper.
pub fn mono() -> Font {
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(
            FALLBACK.map(String::from).to_vec(),
        )),
        ..font(MONO)
    }
}

/// Bold: Cantrip's own cut, in the same cell as the regular face. Bold and italic are never
/// synthesised.
pub fn mono_bold() -> Font {
    Font {
        weight: FontWeight::BOLD,
        ..mono()
    }
}

/// The display stack: Jacquard 24, Cantrip, Unifont, Unifont Upper.
pub fn display() -> Font {
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(vec![
            MONO.to_string(),
            FALLBACK[0].to_string(),
            FALLBACK[1].to_string(),
        ])),
        ..font(DISPLAY)
    }
}

/// What [`load`] found.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The directory the files came from, if one was set.
    pub dir: Option<PathBuf>,
    /// How many font files were read from it.
    pub files: usize,
    /// Families of the haiiro stacks that the text system still does not know.
    pub missing: Vec<&'static str>,
}

/// The directory to read fonts from, if any (see the module docs for the order).
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("HAIIRO_FONTS_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            option_env!("HAIIRO_FONTS_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                collect(&path, depth - 1, out);
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"))
        {
            out.push(path);
        }
    }
}

/// Loads the haiiro fonts into gpui's text system. Called by [`crate::init`].
///
/// A missing family is logged, not fatal: gpui then draws with whatever the system offers, which
/// is readable but is not haiiro.
pub fn load(cx: &App) -> Loaded {
    let mut loaded = Loaded {
        dir: dir(),
        ..Loaded::default()
    };
    if let Some(dir) = &loaded.dir {
        let mut paths = Vec::new();
        collect(dir, 4, &mut paths);
        paths.sort();
        let fonts: Vec<Cow<'static, [u8]>> = paths
            .iter()
            .filter_map(|path| match fs::read(path) {
                Ok(bytes) => Some(Cow::Owned(bytes)),
                Err(error) => {
                    log::warn!("haiiro: cannot read font {}: {error}", path.display());
                    None
                }
            })
            .collect();
        loaded.files = fonts.len();
        if let Err(error) = cx.text_system().add_fonts(fonts) {
            log::warn!(
                "haiiro: cannot load the fonts in {}: {error:#}",
                dir.display()
            );
        }
    }
    let known = cx.text_system().all_font_names();
    for family in [MONO, DISPLAY, FALLBACK[0], FALLBACK[1]] {
        if !known.iter().any(|name| name == family) {
            loaded.missing.push(family);
        }
    }
    if !loaded.missing.is_empty() {
        log::warn!(
            "haiiro: fonts not found: {}. Set HAIIRO_FONTS_DIR to hecate's haiiro-fonts (share/fonts) or install it.",
            loaded.missing.join(", ")
        );
    }
    loaded
}
