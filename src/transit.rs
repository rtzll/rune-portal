//! Hand off the pointer without releasing or synthesizing a mouse button.
//! The Window Server can lag a warp. Keep a visual proxy until it catches up.
use crate::{Crossing, Gate, Mouse, Rect, Window, World, desktop, motion::Flight};

#[derive(Clone, Copy)]
pub struct Transit {
    last: Mouse,
    carried: bool,
    at: f64,
}
impl Transit {
    pub fn new(press: Mouse) -> Self {
        Self {
            last: press,
            carried: false,
            at: -1.,
        }
    }
    pub fn active(self) -> bool {
        self.carried
    }
    // Require motion across the narrow center strip. Start the cursor just
    // outside the other rim so jitter cannot immediately bounce it back.
    fn passage(self, gates: [Gate; 2], m: Mouse, clock: f64) -> Option<(usize, Mouse)> {
        let dx = m.x - self.last.x;
        if !m.down || dx.abs() < 0.01 || clock - self.at < 0.09 {
            return None;
        }
        let sign = dx.signum();
        gates
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                let t = (g.x + sign * 12. - self.last.x) / dx;
                let y = self.last.y + (m.y - self.last.y) * t;
                if !(0.0..=1.0).contains(&t)
                    || (y - g.y).abs() > g.half
                    || (m.y - g.y).abs() > g.half + 20.
                {
                    return None;
                }
                let out = gates[1 - i];
                let after = (m.x - g.x).abs().clamp(36., 98.);
                Some((
                    t,
                    i,
                    Mouse {
                        x: out.x + sign * after,
                        y: out.y + (m.y - g.y).clamp(-out.half, out.half),
                        down: true,
                    },
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, m)| (i, m))
    }
}
pub fn target(start: Rect, press: Mouse, m: Mouse, area: Rect) -> Rect {
    start.shifted(m.x - press.x, m.y - press.y).inside(area)
}

impl World {
    pub fn traverse(&mut self, win: Window, mut m: Mouse, moved: bool) -> bool {
        let drag = self.tracking.unwrap();
        let mut path = drag.path;
        let hop = path.passage(self.gates, m, self.clock);
        path.last = m;
        let mut arriving = None;
        if self.continuous
            && (moved || path.carried)
            && let Some((i, dest)) = hop
            && self.area_at(dest.x, dest.y).contains(dest.x, dest.y)
            && (path.carried || desktop::movable(win))
            && desktop::warp(win, dest)
        {
            let mut start = self
                .crossing
                .filter(|c| c.entry == i)
                .map(|c| self.preview(c))
                .unwrap_or_else(|| {
                    let mut c = crate::showcase::frame(win.frame, self.gates, 0.5);
                    c.entry = i;
                    c.right = dest.x > self.gates[1 - i].x;
                    c.split(self.gates, self.areas(), 1.)
                });
            start.ready = true;
            start.anchored = true;
            path = Transit {
                last: dest,
                carried: true,
                at: self.clock,
            };
            self.transfer(i);
            arriving = Some(start);
            m = dest;
        }
        self.tracking.as_mut().unwrap().path = path;
        if !path.carried {
            return false;
        }
        let target = target(drag.start.frame, drag.press, m, self.area_at(m.x, m.y));
        let caught = (target.x - win.frame.x).hypot(target.y - win.frame.y) < 5.;
        self.crossing = None;
        self.carried_frame = None;
        if !m.down {
            let landed = caught || desktop::land(win, target);
            if !landed {
                self.message("Window couldn’t follow the pointer · Check Window Control");
            }
            if let Some(f) = &mut self.flight {
                f.target = if landed { target } else { win.frame };
                f.images = self.snapshots.take();
            }
            self.end_tracking();
            return true;
        }
        if let Some(start) = arriving {
            self.flight = Some(Flight {
                start,
                target,
                time: self.clock,
                images: None,
            });
        }
        if let Some(f) = &mut self.flight {
            f.target = target;
        }
        if self.snapshots.is_some() && (!caught || self.flight.is_some()) {
            self.carried_frame = Some((win.frame, target));
        }
        true
    }
    pub fn carried_slice(&self) -> Option<Crossing> {
        let (_, rect) = self.carried_frame?;
        Some(Crossing {
            source: rect,
            projected: rect,
            entered: rect,
            entry: 0,
            right: true,
            anchored: true,
            ready: true,
            progress: 1.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mouse(x: f32, y: f32) -> Mouse {
        Mouse { x, y, down: true }
    }
    #[test]
    fn cursor_crosses_and_returns_without_retriggering() {
        let area = Rect::new(0., 0., 1200., 700.);
        let gates = Gate::pair(area);
        let mut path = Transit::new(mouse(330., 332.));
        assert!(path.passage(gates, mouse(411., 332.), 1.).is_none());
        let (i, out) = path.passage(gates, mouse(425., 332.), 1.).unwrap();
        assert_eq!((i, out.x, out.y), (0, 828., 332.));
        path.last = out;
        path.at = 1.;
        assert!(path.passage(gates, mouse(826., 332.), 1.2).is_none());
        assert!(path.passage(gates, mouse(773., 332.), 1.04).is_none());
        let (i, back) = path.passage(gates, mouse(773., 332.), 1.2).unwrap();
        assert_eq!((i, back.x, back.y), (1, 372., 332.));
        let r = target(
            Rect::new(180., 310., 470., 280.),
            mouse(330., 332.),
            back,
            area,
        );
        assert_eq!((r.x, r.y), (222., 310.));
    }
    #[test]
    fn ignores_releases_and_motion_outside_the_opening() {
        let gates = Gate::pair(Rect::new(0., 0., 1200., 700.));
        let path = Transit::new(mouse(120., 40.));
        assert!(path.passage(gates, mouse(515., 40.), 1.).is_none());
        assert!(
            path.passage(
                gates,
                Mouse {
                    down: false,
                    ..mouse(515., 350.)
                },
                1.
            )
            .is_none()
        );
    }
}

#[cfg(test)]
mod handoff {
    use super::*;
    use crate::{Tracking, demo};

    #[test]
    fn proxy_follows_the_grab_until_the_native_window_catches_up() {
        let mut world = demo();
        world.practice = false;
        world.continuous = true;
        let mut window = Window {
            frame: Rect::new(280., 300., 360., 240.),
            id: 18,
            pid: 6,
        };
        let press = Mouse {
            x: 350.,
            y: 320.,
            down: true,
        };
        let path = Transit::new(press);
        let (_, exit) = path
            .passage(world.gates, Mouse { x: 432., ..press }, 1.)
            .unwrap();
        world.clock = 1.;
        world.tracking = Some(Tracking {
            start: window,
            press,
            path: Transit {
                last: exit,
                carried: true,
                at: 1.,
            },
            captured: false,
            requested: 0.,
            retried: false,
        });
        world.snapshots = Some(vec![world.artwork.clone(), world.artwork.clone()]);
        let next = Mouse {
            x: exit.x + 35.,
            y: exit.y + 25.,
            down: true,
        };
        assert!(world.traverse(window, next, false));
        let proxy = world.visible_crossing().unwrap().emerging();
        assert_eq!((proxy.x + 70., proxy.y + 20.), (next.x, next.y));
        assert_eq!(world.carried_frame.unwrap().0, window.frame);
        window.frame = proxy;
        world.clock += 0.1;
        assert!(world.traverse(window, next, false));
        assert!(world.visible_crossing().is_none());
        assert!(world.tracking.is_some());
        assert!(world.traverse(
            window,
            Mouse {
                down: false,
                ..next
            },
            false
        ));
        assert!(world.tracking.is_none() && world.snapshots.is_none());
    }
}
