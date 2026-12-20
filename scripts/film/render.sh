#!/bin/sh
# Usage from the project root: scripts/film/render.sh target/film/window.png
set -eu
cd "$(dirname "$0")/../.."
window=${1:?"Supply a reviewed Finder window PNG (976 × 598, no shadow)"}
mkdir -p target/film
clang -fobjc-arc -framework AppKit -framework ImageIO scripts/film/art.m -o target/film/art
target/film/art "$window"
cargo build --locked
"${CARGO_TARGET_DIR:-target}/debug/rune-portal" --scene film --video target/film/raw.mp4 \
    --size 1600x900 --scale 2 --duration 9 --fps 60
# Cut at 8s, halfway through the return drag. Take one full cycle of
# picture and PCM from there, so the replay joins adjacent source frames.
ffmpeg -v error -y -stream_loop 1 -i target/film/raw.mp4 \
    -f s16le -ar 24000 -ac 2 -i target/film/audio.s16le -map_metadata -1 \
    -vf 'trim=start_frame=480:end_frame=1020,setpts=PTS-STARTPTS' \
    -af 'aloop=loop=1:size=216000,atrim=start=8:end=17,asetpts=PTS-STARTPTS' \
    -c:v libx264 -preset fast -crf 13 -pix_fmt yuv420p \
    -c:a aac -ar 48000 -b:a 192k -movflags +faststart target/rune-portal-finder.mp4
ffmpeg -v error -y -i target/rune-portal-finder.mp4 -map_metadata -1 -vf scale=1920:1080:flags=lanczos \
    -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p -c:a copy -movflags +faststart target/rune-portal-finder-1080p.mp4
ffmpeg -v error -y -i target/rune-portal-finder.mp4 -frames:v 1 -update 1 target/rune-portal-finder.png
