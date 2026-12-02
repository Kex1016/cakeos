//! Litestream's config (v0.5 format, keys checked against `cmd/litestream/main.go`).
//! The credentials are not in the file: Litestream's S3 client reads `AWS_ACCESS_KEY_ID`
//! and `AWS_SECRET_ACCESS_KEY` from the environment (`secrets.env`).

use super::{BANNER, RenderOptions, quote};
use crate::validate::Parsed;

pub(super) fn render(p: &Parsed, opts: &RenderOptions) -> String {
    let db = opts.database_path();
    let mut out = String::new();
    out.push_str(&format!("# {BANNER}\n"));
    out.push_str("# Credentials come from the environment (secrets.env).\n\n");
    out.push_str("dbs:\n");
    out.push_str(&format!("  - path: {}\n", quote(&db.to_string_lossy())));
    out.push_str("    replica:\n");
    out.push_str("      type: s3\n");
    out.push_str(&format!("      endpoint: {}\n", quote(&p.s3_endpoint)));
    out.push_str(&format!("      region: {}\n", quote(&p.s3_region)));
    out.push_str(&format!("      bucket: {}\n", quote(&p.s3_bucket)));
    out.push_str(&format!("      path: {}\n", quote(&p.backup_prefix)));
    out.push_str("      force-path-style: true\n");
    out
}
