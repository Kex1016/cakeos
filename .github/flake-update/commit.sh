#!/usr/bin/env bash
# commit.sh <dir>: commit <dir>/flake.lock to main with <dir>/message, as update.sh left them.
# The workflow runs it only after every preset was built and pushed with that lock, so main
# never offers machines an update the cache doesn't have.
set -euo pipefail

dir=$1
cp "$dir/flake.lock" flake.lock
git add flake.lock
git -c user.name="github-actions[bot]" \
    -c user.email="41898282+github-actions[bot]@users.noreply.github.com" \
    commit -q -F "$dir/message"
# Another push may have landed while the builds ran; flake.lock merges cleanly unless it
# changed too.
for attempt in 1 2 3; do
    if git push origin HEAD:main; then
        exit 0
    fi
    git pull --rebase origin main
done
echo "Could not push the update."
exit 1
