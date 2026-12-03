//! atticd's `server.toml`. Keys checked against `server/src/config.rs` and its
//! `config-template.toml` in zhaofengli/attic (the struct is `deny_unknown_fields`).
//!
//! Left out on purpose: `[jwt]` (the signing key comes from
//! `ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64`, which atticd reads when the section is
//! missing) and `[storage.credentials]` (`AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY`).
//! `allowed-hosts` stays empty: the proxy decides what Host header it forwards, and the
//! firewall already limits who can connect.

use super::{BANNER, RenderOptions, quote};
use crate::validate::Parsed;

pub(super) fn render(p: &Parsed, opts: &RenderOptions) -> String {
    let db = opts.database_path();
    let mut out = String::new();
    out.push_str(&format!("# {BANNER}\n"));
    out.push_str(
        "# Secrets come from the environment: AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY and\n",
    );
    out.push_str("# ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64 (secrets.env).\n\n");
    out.push_str(&format!(
        "listen = {}\n",
        quote(&format!("[::]:{}", p.listen_port))
    ));
    out.push_str(&format!("api-endpoint = {}\n\n", quote(&p.api_endpoint)));

    out.push_str("[database]\n");
    out.push_str(&format!(
        "url = {}\n\n",
        quote(&format!("sqlite://{}?mode=rwc", db.display()))
    ));

    out.push_str("[storage]\n");
    out.push_str("type = \"s3\"\n");
    out.push_str(&format!("region = {}\n", quote(&p.s3_region)));
    out.push_str(&format!("bucket = {}\n", quote(&p.s3_bucket)));
    out.push_str(&format!("endpoint = {}\n\n", quote(&p.s3_endpoint)));

    // Attic's recommended values. Changing them later hurts deduplication, so they are
    // fixed here rather than exposed as settings.
    out.push_str("[chunking]\n");
    out.push_str("nar-size-threshold = 65536\n");
    out.push_str("min-size = 16384\n");
    out.push_str("avg-size = 65536\n");
    out.push_str("max-size = 262144\n\n");

    out.push_str("[compression]\n");
    out.push_str("type = \"zstd\"\n\n");

    out.push_str("[garbage-collection]\n");
    out.push_str("interval = \"12 hours\"\n");
    if p.retention_days > 0 {
        out.push_str(&format!(
            "default-retention-period = \"{} days\"\n",
            p.retention_days
        ));
    }
    out
}
