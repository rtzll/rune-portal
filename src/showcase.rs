//! Exercise the real two-image capture without moving a user's window.
use crate::{Crossing, Gate, Rect, Window, World, desktop};

#[derive(Clone, Copy)]
pub struct Showcase {
    requested: f64,
    window: Window,
    movable: bool,
    began: Option<std::time::Instant>,
    frames: u32,
}

const DURATION: f64 = 5.2;
fn smooth(x: f64) -> f32 {
    let t = x.clamp(0., 1.) as f32;
    t * t * (3. - 2. * t)
}
pub fn reveal(seconds: f64) -> f32 {
    smooth(seconds.min(DURATION - seconds) / 0.55)
}
pub fn frame(source: Rect, gates: [Gate; 2], progress: f32) -> Crossing {
    Crossing {
        source,
        projected: source,
        entered: source,
        entry: 0,
        right: gates[0].x < gates[1].x,
        ready: progress >= 0.5,
        anchored: true,
        progress,
    }
}

impl World {
    pub fn start_showcase(&mut self) {
        self.end_tracking();
        self.flight = None;
        self.notice = None;
        self.capture_allowed = desktop::capture_access(false);
        eprintln!(
            "Finder preview: window control={}, screen capture={}",
            desktop::access(false),
            self.capture_allowed
        );
        eprintln!(
            "Finder preview: {} displays, {} distinct portal areas",
            self.screens.len(),
            1 + usize::from(self.areas()[0] != self.areas()[1])
        );
        desktop::reveal();
        self.showcase = Some(Showcase {
            requested: self.clock,
            window: Window::default(),
            movable: false,
            began: None,
            frames: 0,
        });
    }
    pub fn step_showcase(&mut self) {
        let mut demo = self.showcase.unwrap();
        if desktop::mouse().down {
            eprintln!("Finder preview: cancelled by click");
            self.end_tracking();
            return;
        }
        let wait = self.clock - demo.requested;
        if demo.window.id == 0 {
            if wait < 0.6 {
                return;
            }
            let win = desktop::finder();
            if win.id == 0 {
                if wait > 5. {
                    self.end_tracking();
                    self.message("Bring Finder to the main display and try again");
                    eprintln!("Finder preview: no foreground Finder window");
                }
                return;
            }
            demo.window = win;
            demo.movable = desktop::movable(win);
            eprintln!("Finder preview: movable={}", demo.movable);
            self.showcase = Some(demo);
            self.capture(win);
            return;
        }
        if self.snapshots.is_none() {
            if let Some(images) = desktop::images() {
                for (i, image) in images.iter().enumerate() {
                    image.with_rgba(|w, h, bytes| {
                        let varied = bytes
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .step_by(101)
                            .any(|p| p[3] > 0 && p[..3] != bytes[..3]);
                        eprintln!("Finder preview: layer {i} {w}x{h}, varied={varied}");
                    });
                }
                demo.began = Some(std::time::Instant::now());
                self.capture_allowed = true;
                self.snapshots = Some(images);
                self.split_since = Some(self.clock);
                self.capture_error = false;
            } else if desktop::failed() || wait > 7. {
                self.end_tracking();
                self.capture_error = true;
                self.message(
                    "Finder preview unavailable · Check Screen Recording in the rings menu",
                );
                eprintln!("Finder preview: capture unavailable");
                return;
            } else {
                return;
            }
        }
        let t = self.clock - self.split_since.unwrap();
        if t >= DURATION {
            eprintln!("Finder preview: {} live frames", desktop::live_frames());
            self.end_tracking();
            let elapsed = demo.began.unwrap().elapsed().as_secs_f64();
            eprintln!(
                "Finder preview: complete, {} updates in {elapsed:.2}s ({:.1}/s)",
                demo.frames,
                demo.frames as f64 / elapsed
            );
            if demo.movable {
                self.practice = false;
                desktop::mode(false);
                self.message("Now drag the Finder title bar into a ring");
            } else {
                self.message("To send Finder through, enable Window Control in the rings menu");
            }
            return;
        }
        demo.frames += 1;
        self.showcase = Some(demo);
        let time = t.min(DURATION - t);
        let progress = 0.5 * smooth(time / 1.55) + 0.41 * smooth((time - 1.95) / 0.65);
        self.crossing = Some(frame(demo.window.frame, self.gates, progress));
    }
}
