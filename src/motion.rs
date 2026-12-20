//! Release motion is visual only. The actual window lands immediately, so
//! another drag can interrupt the animation without a pending window move.
use crate::geometry::{Crossing, Gate, Rect};
use rune::Pixels;

#[derive(Clone)]
pub struct Flight {
    pub start: Crossing,
    pub target: Rect,
    pub images: Option<Vec<Pixels>>,
    pub time: f64,
}

impl Flight {
    pub const DURATION: f64 = 0.185;
    pub fn progress(&self, now: f64) -> f32 {
        let t = ((now - self.time) / Self::DURATION).clamp(0., 1.) as f32;
        1. - (1. - t).powi(3)
    }
    pub fn sample(&self, gates: [Gate; 2], now: f64) -> Crossing {
        let t = self.progress(now);
        let mut c = self.start;
        let edge = gates[c.entry].x;
        let exit = gates[1 - c.entry];
        let offset = if c.right { 32. } else { -32. - c.source.w };
        // Advance the virtual source to the seam even if the destination must
        // be clamped to the work area. Its remaining width controls both crops.
        let (from, to) = if c.ready {
            (
                Rect {
                    x: edge + offset,
                    y: self.target.y + gates[c.entry].y - exit.y,
                    ..c.source
                },
                self.target,
            )
        } else {
            (
                self.target,
                self.target
                    .shifted(exit.x - edge, exit.y - gates[c.entry].y),
            )
        };
        let slide = |a: Rect, b: Rect| a.blend(b, t);
        c.source = slide(c.source, from);
        c.projected = slide(c.projected, to);
        if c.anchored {
            let fraction = self.start.entered.w / self.start.source.w;
            let w = c.projected.w;
            let h = c.projected.h;
            let visible = w * (fraction + (1. - fraction) * t);
            c.source = Rect::new(
                if c.right {
                    edge - w + visible
                } else {
                    edge - visible
                },
                c.source.y,
                w,
                h,
            );
        }
        c.entered = c.source.side(edge, c.right);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cross;
    #[test]
    fn release_is_continuous_even_when_the_exit_is_near_the_edge() {
        let area = Rect::new(0., 0., 1200., 700.);
        let gates = Gate::pair(area);
        for right in [true, false] {
            let start = Rect::new(if right { -110. } else { 810. }, 150., 500., 300.);
            let c = cross(
                gates,
                start,
                start.shifted(if right { 180. } else { -180. }, 0.),
                start.x + 150.,
            )
            .unwrap();
            let flight = Flight {
                start: c,
                target: c.landing(gates, area),
                images: None,
                time: 0.,
            };
            assert_eq!(flight.sample(gates, 0.).emerging(), c.emerging());
            let mut last = 0.;
            for n in 0..=24 {
                let frame = flight.sample(gates, n as f64 / 120.);
                let slice = frame.emerging();
                assert!(slice.w >= last);
                assert!(
                    (slice.w + frame.source.side(gates[c.entry].x, !right).w - start.w).abs()
                        < 0.001
                );
                last = slice.w;
            }
            assert_eq!(flight.sample(gates, 0.2).emerging(), flight.target);
        }
    }
}

#[cfg(test)]
mod wide {
    use super::*;
    use crate::showcase;
    #[test]
    fn large_window_returns_to_native_size_in_both_directions() {
        let area = Rect::new(0., 25., 1440., 850.);
        let window = Rect::new(150., 50., 1220., 735.);
        let mut gates = Gate::pair(area);
        for _ in 0..2 {
            let start = showcase::frame(window, gates, 0.63).split(gates, [area; 2], 1.);
            assert!(start.source.w < window.w);
            let flight = Flight {
                start,
                target: window,
                images: None,
                time: 0.,
            };
            for n in 0..=60 {
                let t = n as f64 / 60.;
                let c = flight.sample(gates, t * Flight::DURATION);
                let a = c.remaining();
                let b = c.emerging();
                assert!((a.w + b.w - c.source.w).abs() < 0.002);
                assert!((c.source.w - c.projected.w).abs() < 0.002);
                if n == 60 {
                    assert!(a.w < 0.002);
                    assert!((b.x - window.x).abs() < 0.002);
                    assert!((b.w - window.w).abs() < 0.002);
                    assert!((b.h - window.h).abs() < 0.002);
                }
            }
            gates.reverse();
        }
    }
}
