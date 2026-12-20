//! Geometry in global Quartz points. Practice and desktop drags share this path.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn shifted(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
    pub fn blend(self, b: Self, t: f32) -> Self {
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            lerp(self.x, b.x),
            lerp(self.y, b.y),
            lerp(self.w, b.w),
            lerp(self.h, b.h),
        )
    }
    pub fn inside(self, area: Self) -> Self {
        Self {
            x: self.x.clamp(area.x, area.x + (area.w - self.w).max(0.)),
            y: self.y.clamp(area.y, area.y + (area.h - self.h).max(0.)),
            ..self
        }
    }
    pub fn intersects(self, other: Self) -> bool {
        self.x + self.w > other.x
            && self.x < other.x + other.w
            && self.y + self.h > other.y
            && self.y < other.y + other.h
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn side(self, line: f32, right: bool) -> Self {
        let cut = (line - self.x).clamp(0., self.w);
        if right {
            Self {
                x: self.x + cut,
                w: self.w - cut,
                ..self
            }
        } else {
            Self { w: cut, ..self }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub x: f32,
    pub y: f32,
    pub half: f32,
}
impl Gate {
    pub fn pair(area: Rect) -> [Self; 2] {
        [0.34, 0.66].map(|u| Self {
            x: (area.x + area.w * u).round(),
            y: (area.y + area.h * 0.5).round(),
            half: (area.h * 0.225).clamp(90., 220.).min(area.h * 0.5),
        })
    }
    pub fn moved(self, dx: f32, dy: f32, area: Rect, other: Self) -> Self {
        let x = (self.x + dx).clamp(area.x + 40., area.x + area.w - 40.);
        let y = (self.y + dy).clamp(area.y + self.half, area.y + area.h - self.half);
        let x = if (x - other.x).abs() < 88. && (y - other.y).abs() < self.half + other.half {
            let side = (self.x - other.x).signum() * 88.;
            let candidate = other.x + side;
            if candidate < area.x + 40. || candidate > area.x + area.w - 40. {
                other.x - side
            } else {
                candidate
            }
        } else {
            x
        };
        Self {
            x: x.round(),
            y: y.round(),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Crossing {
    pub entry: usize,
    pub right: bool,
    pub source: Rect,
    pub projected: Rect,
    pub entered: Rect,
    pub ready: bool,
    pub anchored: bool,
    pub progress: f32,
}
impl Crossing {
    // A wide window would be cropped off-screen at one or both ends. Fit
    // both parts at the same scale, then restore the native size on landing.
    pub fn split(mut self, gates: [Gate; 2], areas: [Rect; 2], reveal: f32) -> Self {
        if !self.anchored {
            return self;
        }
        let a = gates[self.entry];
        let b = gates[1 - self.entry];
        let r = self.source;
        let (left, right) = if self.right { (a.x, b.x) } else { (b.x, a.x) };
        let left_index = if self.right {
            self.entry
        } else {
            1 - self.entry
        };
        let l = areas[left_index];
        let r_area = areas[1 - left_index];
        let room_left = left - l.x - 10.;
        let room_right = r_area.x + r_area.w - right - 10.;
        let gap = if l == r_area && left > right && (a.y - b.y).abs() < r.h {
            (left - right - 8.).max(60.)
        } else {
            r.w
        };
        let p = self.progress;
        // Reserve room on each side as the seam travels through the image.
        let width = (room_left / (1. - p).max(0.01))
            .min(room_right / p.max(0.01))
            .min(gap);
        let scale = (width / r.w)
            .min(l.h.min(r_area.h) * 0.83 / r.h)
            .clamp(0.001, 1.);
        let (w, h) = (r.w * scale, r.h * scale);
        let offset = if self.right { 1. - p } else { p };
        let place = |g: Gate, area: Rect| {
            Rect::new(
                g.x - w * offset,
                (g.y - h * 0.5).clamp(area.y, area.y + area.h - h),
                w,
                h,
            )
        };
        let t = reveal.clamp(0., 1.);
        self.source = r.blend(place(a, areas[self.entry]), t);
        self.projected = place(b, areas[1 - self.entry]);
        self.projected.w = self.source.w;
        self.projected.h = self.source.h;
        let amount = self.source.w * p * t;
        if self.right {
            self.projected.x = b.x - self.source.w + amount;
        } else {
            self.projected.x = b.x - amount;
        }
        let seam = if self.right {
            self.source.x + self.source.w - amount
        } else {
            self.source.x + amount
        };
        self.entered = self.source.side(seam, self.right);
        self
    }
    pub fn remaining(self) -> Rect {
        let width = (self.source.w - self.entered.w).max(0.);
        let x = if self.right {
            self.source.x
        } else {
            self.source.x + self.entered.w
        };
        Rect {
            x,
            w: width,
            ..self.source
        }
    }
    pub fn emerging(self) -> Rect {
        self.entered.shifted(
            self.projected.x - self.source.x,
            self.projected.y - self.source.y,
        )
    }
    pub fn landing(self, gates: [Gate; 2], area: Rect) -> Rect {
        if self.anchored {
            return self.projected.inside(area);
        }
        let exit = gates[1 - self.entry];
        let x = if self.right {
            exit.x + 32.
        } else {
            exit.x - 32. - self.source.w
        };
        Rect {
            x,
            y: self.projected.y,
            ..self.source
        }
        .inside(area)
    }
    pub fn visible_gates(self, mut gates: [Gate; 2]) -> [Gate; 2] {
        for (i, g) in gates.iter_mut().enumerate() {
            let frame = if self.entry == i {
                self.source
            } else {
                self.projected
            };
            let top = (g.y - g.half).min(frame.y - 14.);
            let bottom = (g.y + g.half).max(frame.y + frame.h + 14.);
            g.y = (top + bottom) * 0.5;
            g.half = (bottom - top) * 0.5;
        }
        gates
    }
}

// A frame that already overlaps a portal must carry its grab point across it.
// Otherwise use the leading edge. Derive penetration from total travel so
// retracing the drag yields exactly the same slices, including on a fast flick.
pub fn cross(gates: [Gate; 2], start: Rect, frame: Rect, grab_x: f32) -> Option<Crossing> {
    let dx = frame.x - start.x;
    if dx.abs() < 1. {
        return None;
    }
    let right = dx > 0.;
    let sign = dx.signum();
    let mut best = None;
    let mut first = f32::INFINITY;
    for (i, g) in gates.iter().enumerate() {
        let edge = if right { start.x + start.w } else { start.x };
        let distance = (g.x - edge) * sign;
        let distance = if distance < 0. {
            (g.x - grab_x) * sign
        } else {
            distance
        };
        if distance < 0. || distance >= first || distance >= dx.abs() {
            continue;
        }
        let y = start.y + (frame.y - start.y) * distance / dx.abs();
        if y > g.y + g.half
            || y + start.h < g.y - g.half
            || frame.y > g.y + g.half
            || frame.y + frame.h < g.y - g.half
        {
            continue;
        }
        let exit = gates[1 - i];
        let entered = frame.side(g.x, right);
        if entered.w <= 0. {
            continue;
        }
        let projected = frame.shifted(exit.x - g.x, exit.y - g.y);
        first = distance;
        best = Some(Crossing {
            entry: i,
            right,
            source: frame,
            projected,
            entered,
            anchored: false,
            progress: entered.w / frame.w,
            ready: dx.abs() - distance >= (frame.w * 0.30).min(96.),
        });
    }
    best
}

// A wide frame may span both gates before the drag even begins. Aim with
// the grab point instead. The title bar retains its offset from the exit,
// subject to keeping the full window inside the work area.
pub fn desktop_cross(
    gates: [Gate; 2],
    area: Rect,
    start: Rect,
    frame: Rect,
    grab: [f32; 2],
    pointer: [f32; 2],
) -> Option<Crossing> {
    let dx = frame.x - start.x;
    let dy = frame.y - start.y;
    if dx.hypot(dy) < 8.
        || (dx - (pointer[0] - grab[0])).abs() > 40.
        || !area.contains(pointer[0], pointer[1])
    {
        return None;
    }
    if start.w <= area.w * 0.32
        && !gates.iter().any(|g| {
            start.x < g.x
                && start.x + start.w > g.x
                && start.y < g.y + g.half
                && start.y + start.h > g.y - g.half
        })
    {
        return cross(gates, start, frame, grab[0]);
    }
    let [x, y] = pointer;
    let range = (frame.w * 0.31)
        .clamp(100., 280.)
        .min((gates[0].x - gates[1].x).abs().max(180.) * 0.48);
    let (entry, g) = gates
        .iter()
        .enumerate()
        .filter(|(_, g)| (y - g.y).abs() <= g.half + 20. && (x - g.x).abs() <= range)
        .min_by(|(_, a), (_, b)| (x - a.x).abs().total_cmp(&(x - b.x).abs()))?;
    let exit = gates[1 - entry];
    let vertical = (grab[0] - g.x).abs() < 45. && (grab[1] - g.y).abs() > g.half;
    let right = if vertical {
        exit.x > g.x
    } else {
        grab[0] < g.x
    };
    let along = (x - g.x) * if right { 1. } else { -1. };
    let progress = if vertical {
        0.5 + along / (2. * range)
    } else {
        let approach = range.min((grab[0] - g.x).abs().max(45.));
        if along < 0. {
            0.5 + along / (2. * approach)
        } else {
            0.5 + along / (2. * range)
        }
    }
    .clamp(0., 1.);
    if progress <= 0. {
        return None;
    }
    Some(Crossing {
        entry,
        right,
        source: frame,
        projected: frame.shifted(exit.x - g.x, exit.y - g.y),
        entered: frame.side(g.x, right),
        ready: along >= -32. && (!vertical || along <= 32.),
        anchored: true,
        progress,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const GATES: [Gate; 2] = [
        Gate {
            x: 400.,
            y: 360.,
            half: 170.,
        },
        Gate {
            x: 800.,
            y: 440.,
            half: 170.,
        },
    ];
    #[test]
    fn reversible_and_conserves_width() {
        let start = Rect::new(120., 300., 250., 150.);
        for d in (31..=280).chain((31..280).rev()) {
            let c = cross(GATES, start, start.shifted(d as f32, 0.), 195.).unwrap();
            assert_eq!(c.entered.w, d as f32 - 30.);
            assert_eq!(
                c.source.side(400., false).w + c.projected.side(800., true).w,
                250.
            );
            assert_eq!(c.projected.y, 380.);
            assert_eq!(c.ready, d >= 105);
        }
        assert!(cross(GATES, start, start.shifted(29., 0.), 195.).is_none());
    }
    #[test]
    fn backwards_and_clamped() {
        let start = Rect::new(890., 200., 220., 200.);
        let c = cross(GATES, start, start.shifted(-215., 0.), 940.).unwrap();
        assert_eq!(c.entry, 1);
        assert!(c.ready && !c.right);
        assert_eq!(
            c.landing(GATES, Rect::new(160., 140., 1100., 640.)),
            Rect::new(160., 140., 220., 200.)
        );
    }
    #[test]
    fn existing_overlap_needs_a_deliberate_crossing() {
        let start = Rect::new(10., 180., 700., 400.);
        assert!(cross(GATES, start, start.shifted(35., 0.), 300.).is_none());
        assert!(
            !cross(GATES, start, start.shifted(110., 0.), 300.)
                .unwrap()
                .ready
        );
        assert!(
            cross(GATES, start, start.shifted(205., 0.), 300.)
                .unwrap()
                .ready
        );
    }
    #[test]
    fn large_window_tracks_the_grab_point_and_cancels_when_pulled_away() {
        let area = Rect::new(0., 24., 1300., 800.);
        let start = Rect::new(20., 160., 920., 550.);
        let at = |x: f32| {
            desktop_cross(
                GATES,
                area,
                start,
                start.shifted(x - 240., 185.),
                [240., 175.],
                [x, 360.],
            )
        };
        assert!(!at(350.).unwrap().ready);
        let c = at(400.).unwrap();
        assert!(c.ready && c.anchored);
        assert_eq!(c.landing(GATES, area), Rect::new(380., 274., 920., 550.));
        assert!(!at(300.).unwrap().ready);
        assert!(at(490.).unwrap().ready);
        assert!(at(185.).is_none());
        assert!(desktop_cross(GATES, area, start, start, [240., 175.], [400., 360.]).is_none());
    }
    #[test]
    fn large_window_can_enter_from_above() {
        let area = Rect::new(0., 24., 1700., 1100.);
        let start = Rect::new(80., 35., 700., 400.);
        let c = desktop_cross(
            GATES,
            area,
            start,
            start.shifted(0., 300.),
            [400., 60.],
            [400., 360.],
        )
        .unwrap();
        let landed = c.landing(GATES, area);
        assert_eq!((landed.x + 320., landed.y + 25.), (800., 440.));
    }
    #[test]
    fn both_slices_fit_and_retrace_for_an_oversized_window() {
        let area = Rect::new(0., 24., 1300., 800.);
        let start = Rect::new(20., 160., 1220., 750.);
        let mut last = 0.;
        for x in (250..=570).step_by(5) {
            let frame = start.shifted(x as f32 - 240., 185.);
            let c = desktop_cross(GATES, area, start, frame, [240., 175.], [x as f32, 360.])
                .unwrap()
                .split(GATES, [area; 2], 1.);
            let a = c.remaining();
            let b = c.emerging();
            assert!(a.x >= 0. && b.x + b.w <= 1300.1);
            assert!((a.x + a.w - 400.).abs() < 0.01 && (b.x - 800.).abs() < 0.01);
            assert!((a.w + b.w - c.source.w).abs() < 0.001);
            assert!(b.w / c.source.w > last);
            last = b.w / c.source.w;
            if x == 400 {
                assert!((a.w - b.w).abs() < 0.01);
            }
        }
    }
    #[test]
    fn separate_screens_use_their_own_origins_and_safe_areas() {
        let screens = [
            Rect::new(0., 24., 1400., 900.),
            Rect::new(-1190., -220., 1180., 765.),
        ];
        let gates = [
            GATES[0],
            Gate {
                x: -550.,
                y: -50.,
                half: 130.,
            },
        ];
        let frame = Rect::new(120., 180., 1050., 700.);
        for right in [true, false] {
            let c = Crossing {
                entry: 0,
                right,
                source: frame,
                projected: frame.shifted(-950., -410.),
                entered: frame,
                ready: true,
                progress: 0.5,
                anchored: true,
            };
            let t = c.split(gates, screens, 1.);
            for (r, area) in [t.remaining(), t.emerging()].into_iter().zip(screens) {
                assert_eq!(r, r.inside(area));
            }
            assert_eq!(t.remaining().w, t.emerging().w);
            let landed = c.landing(gates, screens[1]);
            assert_eq!(landed, landed.inside(screens[1]));
        }
    }

    #[test]
    fn ignores_vertical_and_missed_drags() {
        let s = Rect::new(140., 10., 120., 80.);
        assert!(cross(GATES, s, s.shifted(0., 300.), 170.).is_none());
        assert!(cross(GATES, s, s.shifted(300., 0.), 170.).is_none());
    }
}
