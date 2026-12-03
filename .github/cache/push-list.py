#!/usr/bin/env python3
"""push-list.py <toplevel> <unfree list>: print the store paths of <toplevel>'s closure to push.

Walks the closure from <toplevel> without entering any path in <unfree list> (packages whose
licence forbids redistribution), so what only they bring in stays out too, while anything a
redistributable path also needs is kept. <toplevel> itself is left out: build.sh pushes it
last. Paths cache.nixos.org has are filtered by attic itself.
"""
import json
import subprocess
import sys

toplevel, unfree_file = sys.argv[1], sys.argv[2]
with open(unfree_file) as f:
    unfree = {line.strip() for line in f if line.strip()}

info = json.loads(
    subprocess.run(
        ["nix", "path-info", "--json", "--recursive", toplevel],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
)
# Older Nix prints a list of objects with a "path" key, newer an object keyed by path.
if isinstance(info, list):
    info = {entry["path"]: entry for entry in info}
refs = {path: (entry or {}).get("references", []) for path, entry in info.items()}


def full(path):
    return path if path.startswith("/") else f"/nix/store/{path}"


seen = set()
stack = [toplevel]
while stack:
    path = stack.pop()
    if path in seen or path in unfree:
        continue
    seen.add(path)
    stack.extend(full(r) for r in refs.get(path, []) if full(r) != path)

left_out = len(info) - len(seen)
print(f"{len(info)} paths in the closure, {left_out} left out as not redistributable", file=sys.stderr)
for path in sorted(seen - {toplevel}):
    print(path)
