//! A nix.conf fragment for the appliance's own Nix (`!include`d by the system's nix.conf).
//! `extra-` options add to whatever the system sets. Until the cache's public key is
//! known there is nothing to trust, so the file only carries a comment.

use super::BANNER;
use crate::validate::Parsed;

pub(super) fn render(p: &Parsed) -> String {
    let mut out = format!("# {BANNER}\n");
    match &p.public_key {
        Some(key) => {
            out.push_str(&format!("extra-substituters = {}\n", p.substituter_url()));
            out.push_str(&format!("extra-trusted-public-keys = {key}\n"));
        }
        None => out.push_str("# attic.public_key is not set yet, so the cache is not used.\n"),
    }
    out
}
