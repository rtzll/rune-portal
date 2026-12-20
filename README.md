# Rune Portal

Drag a Finder window into the blue ring and watch it come out of the orange one. Keep holding the title bar and pull it back through, even on another display. Built in Rust with [Rune](https://github.com/anomalyco/rune) for macOS.

[![Finder emerges from the blue portal. Control-Shift-P brings up the reticle, both portals open and the window travels through them and back.](assets/demo.gif)](assets/demo.mp4)

[Watch the 9-second loop with sound in 1080p](assets/demo.mp4) · [Build on macOS](#build-on-macos) · [Controls](#controls)

## Build on macOS

Use macOS 14 or later, Rust 1.99.1 or later, a recent Xcode toolchain and librsvg for the app icon. To try the practice window without granting desktop permissions, run `cargo run --locked -- --practice`.

For real windows, build and open the signed app from this directory. The script defaults to a certificate named `local-dev`. If yours has a different name, set `PORTAL_SIGN_IDENTITY` before building.

```sh
./scripts/bundle.sh
open "target/Rune Portal.app"
```

Run `security find-identity -p codesigning` to list signing identities. The script checks `PORTAL_SIGN_IDENTITY` and `DEV_CODESIGN_IDENTITY` in that order before falling back to `local-dev`. Keep the same signing identity and bundle identifier across builds so macOS can recognize updates. The script verifies the new signature before replacing the existing app.

If you don’t have a signing certificate, use a separate ad hoc build. You may need to grant permissions again after rebuilding.

```sh
PORTAL_SIGN_IDENTITY=- PORTAL_BUNDLE_DIR=target/adhoc ./scripts/bundle.sh
open "target/adhoc/Rune Portal.app"
```

## Controls

Click the **two rings in the menu bar** and choose **Set Up Rune Portal…**. Select **Practice Without Permissions** to try it with **Dusk.png**. Drag the picture halfway through a ring, then pull it back or let go at **Release to send**.

| Gesture or command | Action |
| --- | --- |
| **⌃⇧P** or **Place Portals** | Aim with the white dot. The outline shows where the ring will land. |
| Left-click | Place the blue ring. |
| Right-click or Control-click | Place the orange ring. Either color can go first. |
| **Esc** | Finish early and keep the changes you made. Placing both rings finishes automatically. |
| Drag a ring | Move it without entering placement mode. |
| **Span Two Displays** | Put one ring on each of the first two displays. |
| **Reset Portals** | Bring both rings back to the primary display. |
| **Portal Sounds** | Turn on stereo cues that travel from entrance to exit. |

## Use another app’s window

The rings menu has a shortcut for each permission. You can also click **Enable…** beside either permission in the setup window.

1. Choose **Enable Window Control…** to let Rune Portal move windows. If macOS offers per-app control, Finder alone is enough to try it. Choose **Use Real Windows** to leave practice mode.
2. Choose **Enable Split Preview…** and allow Rune Portal under **Screen & System Audio Recording**. Choose **Quit & Reopen** if prompted. Without screen access, the exit shows an outline.
3. Choose **Try Finder Split**. Finder opens with Rune Portal selected. The five-second preview checks whether the window can move and shows both halves without moving the original. Click to stop it early.

Now drag a window by its title bar. With **Continuous Traversal** on, the pointer jumps to the other ring as it crosses the center. Keep dragging to position the window or pull it back through. Turn this off to send only on release, as in the scripted [Finder demo](assets/demo.mp4). In that mode the pointer stays where you let go.

For a small window, push its leading edge into a ring. For a window wider than 32% of the work area or already overlapping a ring, aim with the pointer instead. Pause with the pointer in the ring to see the two halves. They scale together to fit, then return to full size on release. Pull away to cancel.

If Finder moves but you only see an outline, [check the app signature](#screen-recording-is-on-but-the-split-preview-fails).

## How the split works

macOS handles the drag. Once the window moves, ScreenCaptureKit takes a still of the desktop behind it and streams the window at up to 30 fps. Rune uses the still to cover the original and draws complementary slices at the two rings. A WGSL shader draws the rims and sparks. The images stay in memory during the drag and the 185 ms exit animation. Rune Portal saves no frames and captures no audio.

Each display has its own overlay. The receiving display’s work area determines where the window lands. If the window falls behind the pointer, Rune Portal draws it at the grab point and corrects its position on release. It never simulates a click or release. Large windows can overlap the exit. Changing the display arrangement resets the pair to the primary screen.

Full-screen windows, protected content, unusual title bars and windows that reject Accessibility moves may not work.

## Screen Recording is on but the split preview fails

**Check the app signature before asking someone to toggle the switch again.** In our first builds, Finder windows could move and the Screen Recording switch was on, yet the preview showed only an outline. macOS had stored the original ad hoc build’s exact code hash. Rebuilding changed that hash. Toggling the old entry and relaunching the app left the mismatch in place.

<details>
<summary>Diagnose and repair a stale Screen Recording entry</summary>

### Diagnose it

1. Choose **Try Finder Split** with a normal Finder window on the primary display. A working split with a failed move points to Window Control or that window’s movability. A working move with a missing split points to capture. The two permissions are independent.
2. Check the actual bundle you launched. Run the following from the project root.

```sh
app="target/Rune Portal.app"
codesign --verify --strict "$app"
codesign -d -r- "$app"
```

The stable local build shows `identifier "local.rune-portal.app" and certificate leaf = H"..."`. A requirement containing only `cdhash H"..."` ties approval to one build. A valid signature on disk can still differ from the requirement macOS saved earlier.

3. Immediately after a failed preview, look for a matching Screen Capture error in the system log.

```sh
/usr/bin/log show --last 3m --style compact \
  --predicate 'process == "tccd" AND eventMessage CONTAINS "local.rune-portal.app" AND eventMessage CONTAINS "Failed to match existing code requirement"'
```

In our case, the log named `kTCCServiceScreenCapture` and showed the old code hash alongside the new certificate requirement. ScreenCaptureKit also returned `SCStreamErrorUserDeclined` (`-3801`). That error alone tells you capture was denied. The log identified the signature mismatch.

### Repair a confirmed mismatch once

1. Quit Rune Portal. Build with `./scripts/bundle.sh` using the certificate you intend to keep. Check the signature as above.
2. **Get the user’s approval before resetting a privacy permission.** This command clears only Rune Portal’s Screen Recording decision. It leaves Finder control and other apps alone.

```sh
tccutil reset ScreenCapture local.rune-portal.app
open "target/Rune Portal.app"
```

3. Choose **Enable Split Preview…** in the rings menu. Have the user approve Rune Portal under **Screen & System Audio Recording** and choose **Quit & Reopen** if prompted. The reset itself grants no access.
4. Choose **Try Finder Split** again. Both halves should show Finder content and return to the original window. Quit, rebuild with the same certificate and repeat to check that the approval survives.

For an agent running a diagnostic, quit the existing instance and run the command below. Let the animation finish without clicking. The log reports permission status, the Finder movability check, image dimensions and completion. The app keeps the pixels in memory.

```sh
open --stderr "$PWD/target/finder-demo.log" "target/Rune Portal.app" --args --finder-demo
```

Add `--span` after `--finder-demo` to exercise two displays. Each surface should report one visible slice.

Look for `screen capture=true`, `movable=true`, two image layers with `varied=true`, and `Finder preview: complete`. If the window is missing, bring Finder to the primary display and retry. A privacy reset is unnecessary for a missing window.

</details>

## Development

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked -- --smoke
```

The debug smoke test briefly displays the overlay, checks Quartz window lookup if a normal window is at screen center, and tests the menu, placement clicks, Escape and practice drags with events sent only to Rune Portal. It does not move another app’s window or request permissions.

Render the practice scene without recording the desktop. Video output uses FFmpeg.

```sh
cargo run --locked -- --video target/preview.mp4 --script scripts/preview.json --duration 5 --fps 60 --size 1200x700 --scale 1
```

The [Finder demo](assets/demo.mp4) opens halfway through the return drag. The app renders a prepared Finder image with scripted pointer movements and synthesized sound. The GIF follows the same nine-second loop, sampling every third video frame. Run `./scripts/film/gif.sh` to rebuild it with FFmpeg. See [filming notes](scripts/film/README.md) to render a new take.

### Package a build

Run `./scripts/package.sh` for a local ZIP and SHA-256 checksum in `target/dist`. The archive contains only Rune Portal.app and a short setup guide. The script uses an isolated staging directory, extracts the archive and verifies the app signature and executable before publishing the local files. The filename includes the version, architecture and channel. The local ZIP uses the development signing identity and has no Apple notarization.

For distribution outside this Mac, use a Developer ID Application certificate and a saved notarytool keychain profile. The following explicit release command **uploads the app to Apple**. Run it only when you intend to submit the build.

```sh
PORTAL_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
PORTAL_NOTARY_PROFILE="your-keychain-profile" \
./scripts/package.sh --notarize
```

Release packaging enables the hardened runtime, waits for notarization, staples the ticket and checks the extracted app with Gatekeeper. An unsuccessful check stops the release. Developer ID builds use a different signing identity from the local build and may need a fresh permission grant. Leave the local copy in place during packaging.

## License

Rune Portal’s source code is available under the [MIT License](LICENSE). Dependencies retain their own licenses. The [demo](assets/demo.mp4) shows Apple’s macOS interface, app icons and Sonoma wallpaper. The MIT license does not cover that third-party artwork.
