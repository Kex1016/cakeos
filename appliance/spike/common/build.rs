// Turns theme/haiiro.nix (`name = "#rrggbb";` lines) into `pub const NAME: u32` items.
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let path = env::var("HAIIRO_NIX")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("../../../theme/haiiro.nix"));
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-env-changed=HAIIRO_NIX");
    let src = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = String::new();
    for line in src.lines() {
        let Some((name, rest)) = line.split_once('=') else { continue };
        let name = name.trim();
        let Some(hex) = rest.split('"').nth(1).and_then(|v| v.strip_prefix('#')) else { continue };
        if hex.len() != 6 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        out += &format!("pub const {}: u32 = 0x{hex};\n", name.to_uppercase());
    }
    assert!(out.contains("BASE"), "no haiiro colours found in {}", path.display());
    let dest = PathBuf::from(env::var("OUT_DIR").unwrap()).join("haiiro.rs");
    fs::write(dest, out).unwrap();
}
