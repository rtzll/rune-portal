# Render the Finder film

This is a scripted, offline demonstration of **Release to send**. It uses the app’s actual reticle, placement guides, window slicing, release animation, GPU effects and stereo cues. The cursor path and keystroke display are scripted. The wallpaper, menu bar and Dock are assembled locally from stock macOS artwork. No screen, keyboard, microphone or system audio recording runs during export.

## Rebuild the README loop

Run `./scripts/film/gif.sh` from the Rune Portal project root with FFmpeg on your path. It reads the checked-in [1080p video](../../assets/demo.mp4) and writes [demo.gif](../../assets/demo.gif). Both files start halfway through the return drag and run for nine seconds. The GIF takes every third frame of the 60 fps MP4, beginning at frame zero. That gives 180 frames at 960 × 540 and a 50 ms delay per frame. Only the MP4 has sound.

## Render a new take

Supply a reviewed, shadowless Finder PNG at 976 × 598 pixels. Use an isolated folder containing only public project files. Hide the sidebar, path bar, other tabs and previews, then inspect the title, file names and thumbnails before rendering. The local take uses a compact two-row arrangement of the seven project items. Keep the source image and raw exports in the ignored `target` directory. Only publish the reviewed GIF and MP4.

```sh
scripts/film/render.sh target/film/window.png
```

Run from the Rune Portal project root on a Mac with the Sonoma wallpaper and FFmpeg with libx264. The script writes `target/rune-portal-finder.mp4` (3200 × 1800), `target/rune-portal-finder-1080p.mp4` and a PNG poster. Keep a copy of the input outside `target` before running `cargo clean`.

After checking the poster, window contents and audio, update both files together.

```sh
cp target/rune-portal-finder-1080p.mp4 assets/demo.mp4
./scripts/film/gif.sh
```

## Where the loop joins

[The scene](../../src/film.rs) renders in gesture order so the portal glow and particles have time to build up. At the end, Finder and the pointer are back at their starting coordinates and the rings close. [The export script](render.sh) moves the last second of picture and audio to the front, before encoding. The replay goes directly from source frame 479 to 480, in the middle of the same drag.

| Time in the published loop | What to look for |
| --- | --- |
| 0.00–1.00 s | Finder finishes coming through blue. The rings close after it lands. |
| 1.12–2.34 s | The shortcut appears as the pointer changes to a reticle. |
| 2.10 and 3.30 s | Each click opens a ring and plays its cue. |
| 4.45–6.99 s | The title bar moves right. Finder slows near the midpoint, then slides out of orange. |
| 7.75–9.00 s | The return drag carries through the end of the video into the opening frame. |

Check the reset around one second and the return across replay. If you change the duration, frame rate or cut point, keep the video trim and PCM trim in sync in `render.sh`. For live verification use **Try Finder Split** and drag a real window separately.
