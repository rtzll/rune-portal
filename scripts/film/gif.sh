#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

# Keep the MP4's first frame and sample every third frame at 20 fps.
ffmpeg -v error -y -i assets/demo.mp4 -filter_complex "
    select='not(mod(n,3))',setpts=N/(20*TB),fps=20,scale=960:-2:flags=lanczos,split[colors][frames];
    [colors]palettegen=stats_mode=diff[palette];
    [frames][palette]paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle
" -an -loop 0 assets/demo.gif
