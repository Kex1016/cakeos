#!/usr/bin/env bash
# H0, video only: decode test of your own 4K HEVC and AV1 clips with mpv + VA-API.
#   bash video.sh HEVC_FILE AV1_FILE
# Same measurements as the hwdec step of run.sh (hwdec=vaapi, vaapi-copy and software, 10 s each,
# dropped frames, CPU time, GPU load, DRM fdinfo, ffprobe). Opens three mpv windows per clip.
# Result: ~/h0-results-<time>.tar.gz, send it back.
[ $# -eq 2 ] || { echo "usage: bash video.sh HEVC_FILE AV1_FILE" >&2; exit 2; }
exec bash "$(dirname "$(readlink -f "$0")")/run.sh" --only hwdec --quiet --hevc "$1" --av1 "$2"
