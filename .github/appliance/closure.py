#!/usr/bin/env python3
"""What the appliance system contains, and the manifest the appliance's updater reads.

    closure.py snapshot TOPLEVEL > appliance-closure.json
    closure.py manifest --toplevel TOPLEVEL --rev REV --repo OWNER/NAME
                        [--previous appliance-closure.json] [--date ISO8601] > appliance.json

`snapshot` records the system's store path, its kernel, initrd and kernel modules, and the
name and version of every package in its closure. CI publishes it next to `appliance.json` as
`appliance-closure.json`, so the next run can say what changed without the old system.

`manifest` writes `appliance.json`, schema 1, exactly as appliance/crates/update/src/manifest.rs
reads it: `rev`, `store_path`, `date`, `kernel_changed`, `commit_url` and `changed_packages`
(a package that is new has no `old`, one that was removed has no `new`). Without `--previous`
nothing is known to have changed, so both lists stay empty and `kernel_changed` is false; the
updater decides about a reboot from the booted system itself when it applies.

Used by .github/workflows/flake-update.yml (the `appliance` job). Standard library only.
"""

import argparse
import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone

SCHEMA = 1
# The updater refuses a version or name longer than this, or a list longer than MAX_PACKAGES.
MAX_FIELD = 200
MAX_PACKAGES = 5000

# `<hash>-<name>-<version>[-<output>]`: the name ends at the first dash followed by a digit.
STORE_NAME = re.compile(r"^[0-9a-z]{32}-(?P<name>.+?)-(?P<version>\d.*)$")
OUTPUTS = (
    "bin", "dev", "lib", "lib32", "out", "man", "doc", "devdoc", "info", "static", "debug",
    "terminfo", "lib64", "headers", "include", "modules", "dist",
)
OUTPUT_SUFFIX = re.compile(r"-(?:" + "|".join(OUTPUTS) + r")$")
STORE_PATH = re.compile(r"^/nix/store/[0-9a-z]{32}-nixos-system-[A-Za-z0-9+._?=-]+$")
HEX40 = re.compile(r"^[0-9a-f]{40}$")


def run(*cmd):
    return subprocess.run(cmd, check=True, capture_output=True, text=True).stdout


def package_of(store_path):
    """(name, version) of a store path that looks like a versioned package, else None."""
    base = os.path.basename(store_path)
    if base.endswith(".drv"):
        return None
    m = STORE_NAME.match(base)
    if not m:
        return None
    version = OUTPUT_SUFFIX.sub("", m.group("version"))
    return m.group("name"), version


def packages_of(paths, skip=()):
    """name -> sorted list of versions, over a list of store paths."""
    found = {}
    for p in paths:
        if p in skip:
            continue
        pkg = package_of(p)
        if pkg:
            found.setdefault(pkg[0], set()).add(pkg[1])
    return {name: sorted(versions) for name, versions in sorted(found.items())}


def snapshot(toplevel):
    toplevel = os.path.realpath(toplevel)
    if not STORE_PATH.match(toplevel):
        raise SystemExit(f"{toplevel} is not a NixOS system in /nix/store")
    paths = run("nix-store", "--query", "--requisites", toplevel).split()
    link = lambda name: os.path.realpath(os.path.join(toplevel, name))  # noqa: E731
    return {
        "schema": SCHEMA,
        "store_path": toplevel,
        "kernel": link("kernel"),
        "initrd": link("initrd"),
        "kernel_modules": link("kernel-modules"),
        "packages": packages_of(paths, skip={toplevel}),
    }


def clip(text):
    return text if len(text) <= MAX_FIELD else text[: MAX_FIELD - 1] + "…"


def changed_packages(old, new):
    """The manifest's `changed_packages` between two `packages` maps."""
    changes = []
    for name in sorted(set(old) | set(new)):
        before, after = old.get(name), new.get(name)
        if before == after:
            continue
        change = {"name": clip(name)}
        if before:
            change["old"] = clip(", ".join(before))
        if after:
            change["new"] = clip(", ".join(after))
        changes.append(change)
    return changes[:MAX_PACKAGES]


def kernel_changed(old, new):
    return any(old.get(key) != new.get(key) for key in ("kernel", "initrd", "kernel_modules"))


def manifest(snap, rev, repo, previous=None, date=None):
    if not HEX40.match(rev):
        raise SystemExit(f"{rev!r} is not a 40-character commit hash")
    out = {
        "schema": SCHEMA,
        "rev": rev,
        "store_path": snap["store_path"],
        "date": date or datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "kernel_changed": False,
        "commit_url": f"https://github.com/{repo}/commit/{rev}",
        "changed_packages": [],
    }
    if previous:
        out["kernel_changed"] = kernel_changed(previous, snap)
        out["changed_packages"] = changed_packages(previous.get("packages", {}), snap["packages"])
    return out


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="command", required=True)
    s = sub.add_parser("snapshot")
    s.add_argument("toplevel")
    m = sub.add_parser("manifest")
    m.add_argument("--toplevel", required=True)
    m.add_argument("--rev", required=True)
    m.add_argument("--repo", required=True)
    m.add_argument("--previous", help="the previous run's appliance-closure.json")
    m.add_argument("--date")
    args = ap.parse_args(argv)

    if args.command == "snapshot":
        json.dump(snapshot(args.toplevel), sys.stdout, indent=1, sort_keys=True)
    else:
        previous = None
        if args.previous and os.path.exists(args.previous):
            with open(args.previous) as f:
                previous = json.load(f)
            if previous.get("schema") != SCHEMA:
                previous = None
        json.dump(
            manifest(snapshot(args.toplevel), args.rev, args.repo, previous, args.date),
            sys.stdout,
            indent=1,
        )
    print()


if __name__ == "__main__":
    main(sys.argv[1:])
