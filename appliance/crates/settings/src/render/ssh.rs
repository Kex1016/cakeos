//! sshd's authorized keys file.

use super::BANNER;
use crate::validate::Parsed;

pub(super) fn render(p: &Parsed) -> String {
    let mut out = format!("# {BANNER}\n");
    for k in &p.ssh_keys {
        out.push_str(k);
        out.push('\n');
    }
    out
}
