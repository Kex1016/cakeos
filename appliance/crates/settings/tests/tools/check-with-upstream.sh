#!/usr/bin/env bash
# Feeds the golden files to the real programs that will read them, so a renderer that
# drifts from atticd's or Litestream's actual config format fails here and not on a VM.
#
#   nix shell nixpkgs#attic-server nixpkgs#litestream nixpkgs#nftables nixpkgs#openssl \
#     -c ./check-with-upstream.sh
#
# atticd:     `atticd --mode check-config` (it parses with deny_unknown_fields)
# litestream: `litestream databases` parses the config and lists what it would replicate
# nft:        `nft -c` only checks syntax; it needs CAP_NET_ADMIN, so it runs in a user and
#             network namespace (`unshare -rn`), and is skipped where that is not allowed
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
golden=$here/../golden
fail=0

# atticd refuses to start without a token key in the environment; any RSA key will do.
ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64=$(openssl genrsa -traditional 2048 2>/dev/null | base64 -w0)
export ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64
export AWS_ACCESS_KEY_ID=check AWS_SECRET_ACCESS_KEY=check

for dir in "$golden"/*/; do
  case=$(basename "$dir")
  if atticd --config "$dir/atticd.toml" --mode check-config >/dev/null 2>"$dir/.err"; then
    echo "ok   $case/atticd.toml"
  else
    echo "FAIL $case/atticd.toml"; cat "$dir/.err"; fail=1
  fi
  rm -f "$dir/.err"

  if [ -f "$dir/litestream.yml" ]; then
    if out=$(litestream databases -config "$dir/litestream.yml" 2>&1) && grep -q server.db <<<"$out"; then
      echo "ok   $case/litestream.yml"
    else
      echo "FAIL $case/litestream.yml"; echo "$out"; fail=1
    fi
  fi

  if unshare -rn true 2>/dev/null; then
    if out=$(unshare -rn nft -c -f "$dir/nftables.nft" 2>&1); then
      echo "ok   $case/nftables.nft"
    else
      echo "FAIL $case/nftables.nft"; echo "$out"; fail=1
    fi
  else
    echo "skip $case/nftables.nft (no user namespaces here)"
  fi
done
exit $fail
