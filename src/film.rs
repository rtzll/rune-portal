//! A deterministic, offline Finder take. Only consumes reviewed artwork,
//! never polls the native pointer, moves windows, or captures a screen.
use crate::{Flight, Rect, World, desktop, geometry, placement::Placement, sound};
use rune::{Color, El, Pixels, TextStyle, el, text};

// Render in gesture order so the shader has the full drag to build up
// energy. render.sh moves the last second to the front, including audio.
const DURATION: f64 = 9.;
const KEYS: [f64; 3] = [0.12, 0.215, 0.31];
const AIM: f64 = 0.38;
const SHOTS: [f64; 2] = [1.10, 2.30];
const GRAB: [f64; 2] = [3.45, 6.75];
const SEND: [f64; 2] = [5.80, 8.45];
const RETURN_POINT: [f32; 2] = [1011., 268.];
const FIRST: Rect = Rect {
    x: 92.,
    y: 298.,
    w: 488.,
    h: 299.,
};

#[derive(Clone)]
pub struct Film {
    cursors: [Pixels; 3],
    point: [f32; 2],
}

fn asset(name: &str, w: u32, h: u32) -> Pixels {
    let mut rgba =
        std::fs::read(format!("target/film/{name}")).expect("Run scripts/film/render.sh first");
    assert_eq!(rgba.len(), (w * h * 4) as usize);
    desktop::straight(&mut rgba);
    let image = Pixels::new();
    image.set(w, h, rgba);
    image
}

fn stage() -> World {
    let mut s = World::new(Rect::new(0., 0., 1600., 900.), false, true);
    s.capture_allowed = true;
    s.area = Rect::new(0., 30., 1600., 785.);
    s.screens[0].work = s.area;
    s.gates[0].x = 612.;
    s.gates[1].x = 988.;
    s.gates[1].y = 394.;
    s.fired = SHOTS;
    s
}

pub fn setup(s: &mut World) {
    *s = stage();
    s.snapshots = Some(vec![
        asset("window", 976, 598),
        asset("desktop", 3200, 1800),
    ]);
    s.film = Some(Film {
        cursors: [
            asset("pointer", 96, 96),
            asset("aim", 104, 104),
            asset("amber", 104, 104),
        ],
        point: [0.; 2],
    });
    tick(s);
    if std::env::args().any(|arg| arg == "--video") {
        soundtrack(s);
    }
}

// Mix the same stereo cues used by the app with quiet, synthetic key and
// mouse transients. No microphone, system audio, or external sound files.
fn soundtrack(s: &World) {
    const RATE: usize = 24_000;
    let mut track = vec![[0f32; 2]; RATE * DURATION as usize];
    let offset = |t: f64| (t * RATE as f64).round() as usize;
    let pan = s.gates.map(|g| g.x / s.area.w);
    for (i, &release) in SEND.iter().enumerate() {
        for (at, transfer) in [(SHOTS[i], false), (release, true)] {
            let cue = sound::wave(
                pan[i],
                pan[if transfer { 1 - i } else { i }],
                i == 1,
                transfer,
            );
            for (dst, frame) in track[offset(at)..]
                .iter_mut()
                .zip(cue[44..].as_chunks::<4>().0)
            {
                for (ch, bytes) in dst.iter_mut().zip(frame.as_chunks::<2>().0) {
                    *ch += i16::from_le_bytes([bytes[0], bytes[1]]) as f32 * 1.65;
                }
            }
        }
    }
    let mut seed = 42u32;
    for (index, at) in [
        KEYS[0], KEYS[1], KEYS[2], SHOTS[0], SHOTS[1], GRAB[0], SEND[0], GRAB[1], SEND[1],
    ]
    .into_iter()
    .enumerate()
    {
        let key = index < 3;
        let pitch = if key { 290. + index as f32 * 49. } else { 860. };
        for (n, dst) in track[offset(at)..].iter_mut().take(RATE / 12).enumerate() {
            let t = n as f32 / RATE as f32;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 8) as f32 / 8388608. - 1.;
            let phase = std::f32::consts::TAU * pitch * t;
            let tick = noise * (-t * 410.).exp()
                + (phase.sin() + 0.38 * (phase * 2.35).sin())
                    * (-t * if key { 95. } else { 200. }).exp();
            for ch in dst {
                *ch += tick * if key { 2100. } else { 1450. };
            }
        }
    }
    let pcm: Vec<u8> = track
        .into_iter()
        .flatten()
        .flat_map(|x| (x as i16).to_le_bytes())
        .collect();
    std::fs::write("target/film/audio.s16le", pcm).unwrap();
}

fn ease(t: f64, a: f64, b: f64) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0., 1.) as f32;
    u * u * (3. - 2. * u)
}
fn arc(a: [f32; 2], b: [f32; 2], p: f32, bend: f32) -> [f32; 2] {
    [
        a[0] + (b[0] - a[0]) * p,
        a[1] + (b[1] - a[1]) * p + 4. * p * (1. - p) * bend,
    ]
}

fn drag(s: &World, i: usize, start: Rect, t: f64) -> (Rect, [f32; 2]) {
    let gate = s.gates[i];
    let (progress, grab, dy) = if i == 0 {
        // Let the split read before releasing it. Keep a little motion through the hold.
        let p = 0.76 * ease(t, GRAB[0], 4.82)
            + 0.085 * ease(t, 4.28, 5.55)
            + 0.155 * ease(t, 5.26, SEND[0]);
        (p, 166., -5.)
    } else {
        (ease(t, GRAB[1], SEND[1]), 313., 5.)
    };
    let end = gate.x - if i == 0 { 198. } else { 290. };
    let frame = start.shifted(
        (end - start.x) * progress,
        dy * progress - 14. * progress * (1. - progress),
    );
    (frame, [frame.x + grab, frame.y + 26.])
}

pub fn tick(s: &mut World) {
    let t = s.clock;
    let [blue, amber] = s.gates.map(|g| [g.x, g.y]);
    let mut point = arc(RETURN_POINT, blue, ease(t, 0.04, 0.99), 54.);
    if t >= SHOTS[0] {
        point = arc(blue, amber, ease(t, 1.28, 2.19), -46.);
    }
    if t >= SHOTS[1] {
        point = arc(amber, drag(s, 0, FIRST, 0.).1, ease(t, 2.50, 3.34), -72.);
    }
    s.aim = (AIM..SHOTS[1]).contains(&t).then(Placement::new);
    if let Some(aim) = &mut s.aim {
        aim.placed = u32::from(t >= SHOTS[0]);
        s.update_preview(point[0], point[1]);
    }
    s.card = FIRST;
    s.crossing = None;
    s.flight = None;
    s.sent = None;
    for (i, &release) in SEND.iter().enumerate() {
        let start = s.card;
        let (frame, p) = drag(s, i, start, t);
        let grab = drag(s, i, start, 0.).1;
        if i == 1 {
            point = arc(point, grab, ease(t, 6.04, 6.65), -69.);
        }
        if t >= GRAB[i] {
            point = p;
        }
        let crossing = geometry::desktop_cross(s.gates, s.area, start, frame, grab, p);
        if t < release {
            s.card = frame;
            s.crossing = crossing;
            break;
        }
        let c = crossing.expect("release inside portal");
        let target = c.landing(s.gates, s.area);
        s.sent = Some((release, i));
        s.card = target;
        if t < release + Flight::DURATION {
            s.flight = Some(Flight {
                start: c,
                target,
                images: None,
                time: release,
            });
            break;
        }
    }
    s.film.as_mut().unwrap().point = point;
}

// Collapse the rings after the last landing, while Finder and the
// pointer are back at their opening positions.
pub fn ring_scale(t: f64) -> f32 {
    1. - ease(t, SEND[1] + Flight::DURATION + 0.04, DURATION - 0.04)
}

impl Film {
    pub fn overlay(&self, s: &World, mut root: El) -> El {
        let t = s.clock;
        let [x, y] = self.point;
        for (i, key) in ["⌃", "⇧", "P"].into_iter().enumerate() {
            let at = KEYS[i];
            let alpha = ease(t, at, at + 0.1) - ease(t, 1.10, 1.34);
            if alpha > 0. {
                root = root.child(
                    el().absolute(704. + i as f32 * 67., 106. + 9. * (1. - alpha))
                        .size(58., 58.)
                        .center()
                        .radius(15.)
                        .fill(Color::BLACK.alpha(0.78 * alpha))
                        .border(1., Color::WHITE.alpha(0.42 * alpha))
                        .shadow(5., 12., Color::BLACK.alpha(0.3 * alpha))
                        .child(
                            text(key)
                                .font(TextStyle::new(29., 600.))
                                .color(Color::WHITE.alpha(alpha)),
                        ),
                );
            }
        }
        for at in [SHOTS[0], SHOTS[1], GRAB[0], SEND[0], GRAB[1], SEND[1]] {
            let u = ((t - at) / 0.28) as f32;
            if (0.0..1.).contains(&u) {
                let r = 11. + 22. * (1. - (1. - u).powi(2));
                root = root.child(
                    el().absolute(x - r, y - r)
                        .size(2. * r, 2. * r)
                        .radius(r)
                        .border(2., Color::WHITE.alpha((1. - u) * 0.85)),
                );
            }
        }
        // Keep this single bitmap last. The compositor draws it above the gate shader.
        let (index, hot, size) = match &s.aim {
            Some(a) => (1 + a.placed as usize, 34., 68.),
            None => (0, 13., 78.),
        };
        root.child(
            el().absolute(x - hot, y - hot)
                .size(size, size)
                .pixels(&self.cursors[index]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_releases_show_complementary_slices_and_land_on_screen() {
        let mut world = stage();
        world.film = Some(Film {
            cursors: std::array::from_fn(|_| Pixels::new()),
            point: [0.; 2],
        });
        for frame in 0..540 {
            world.clock = frame as f64 / 60.;
            tick(&mut world);
            assert_eq!(world.card.inside(world.area), world.card);
            if let Some(c) = world.visible_crossing() {
                assert!((c.remaining().w + c.emerging().w - FIRST.w).abs() < 0.01);
            }
            if frame == 300 || frame == 480 {
                let c = world.crossing.unwrap();
                assert!((0.42..0.55).contains(&c.progress));
            }
            if let Some(i) = SEND.iter().position(|t| *t == world.clock) {
                let flight = world.flight.as_ref().unwrap();
                assert_eq!(flight.start.entry, i);
                assert!(flight.start.ready);
            }
        }
        assert_eq!(world.card, FIRST);
        assert_eq!(world.film.as_ref().unwrap().point, RETURN_POINT);
        assert_eq!(ring_scale(world.clock), 0.);
        assert!(world.visible_crossing().is_none());
    }
}
