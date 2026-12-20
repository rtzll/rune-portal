mod desktop;
mod film;
mod geometry;
mod motion;
mod placement;
mod render;
mod screens;
mod showcase;
use motion::Flight;
#[cfg(debug_assertions)]
mod smoke;
mod sound;
mod transit;
mod ui;
use desktop::{Mouse, Window};
use geometry::{Crossing, Gate, Rect, cross};
use rune::{
    Align, App, AppSpec, Drag, OverlayHandle, OverlayInput, OverlayOptions, OverlayPlacement,
    OverlaySpec, Phase, Pixels, ScreenEdge, Tx, el,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
struct Tracking {
    start: Window,
    path: transit::Transit,
    press: Mouse,
    captured: bool,
    requested: f64,
    retried: bool,
}

#[derive(Clone)]
struct World {
    screens: Vec<screens::Screen>,
    viewport: usize,
    continuous: bool,
    carried_frame: Option<(Rect, Rect)>,
    showcase: Option<showcase::Showcase>,
    clock: f64,
    capture_allowed: bool,
    capture_error: bool,
    split_since: Option<f64>,
    flight: Option<Flight>,
    fired: [f64; 2],
    sent: Option<(f64, usize)>,
    aim: Option<placement::Placement>,
    area: Rect,
    gates: [Gate; 2],
    card: Rect,
    practice: bool,
    demo: bool,
    film: Option<film::Film>,
    moving: Option<Gate>,
    card_start: Option<Rect>,
    crossing: Option<Crossing>,
    pressed: bool,
    tracking: Option<Tracking>,
    snapshots: Option<Vec<Pixels>>,
    notice: Option<(&'static str, Instant)>,
    hidden: bool,
    waiting: bool,
    next_check: Instant,
    artwork: Pixels,
}

impl World {
    fn new(area: Rect, practice: bool, demo: bool) -> Self {
        let gates = Gate::pair(area);
        let width = (area.w * 0.24).clamp(170., 328.).round();
        let card = Rect::new(
            (gates[0].x - width - 58.).max(area.x + 8.),
            gates[0].y - (width * 0.32).round(),
            width,
            (width * 0.64).round(),
        );
        Self {
            screens: if demo {
                vec![screens::Screen {
                    frame: area,
                    work: area,
                    id: 0,
                }]
            } else {
                screens::list()
            },
            viewport: 0,
            showcase: None,
            clock: 0.,
            continuous: !demo && desktop::continuous(),
            carried_frame: None,
            capture_allowed: !demo && !practice && desktop::capture_access(false),
            capture_error: false,
            split_since: None,
            flight: None,
            fired: [-10.; 2],
            sent: None,
            aim: None,
            area,
            gates,
            card,
            practice,
            demo,
            film: None,
            moving: None,
            card_start: None,
            crossing: None,
            pressed: false,
            tracking: None,
            snapshots: None,
            notice: None,
            hidden: false,
            waiting: false,
            next_check: Instant::now(),
            artwork: ui::landscape(),
        }
    }
    fn reset(&mut self, practice: bool) {
        self.stop_aim();
        self.end_tracking();
        *self = Self::new(desktop::work_area(), practice, false);
        desktop::mode(practice);
    }
    fn message(&mut self, text: &'static str) {
        self.notice = Some((text, Instant::now() + Duration::from_secs(5)));
    }
    fn enable(&mut self) {
        if desktop::access(false) {
            self.practice = false;
            self.capture_allowed = desktop::capture_access(false);
            desktop::mode(false);
            self.waiting = false;
            self.card_start = None;
            self.end_tracking();
            self.message(if desktop::capture_access(false) {
                "Drag a title bar to a ring • Release to send"
            } else {
                "Drag a title bar to a ring • Enable split preview in Screen Recording Settings"
            });
        } else {
            desktop::settings(false);
            self.waiting = true;
            self.message("Allow Rune Portal in System Settings → Accessibility");
        }
    }
    fn portal_drag(&mut self, i: usize, d: &Drag) {
        if self.viewport != 0 {
            let d = *d;
            screens::forward(move |s| s.portal_drag(i, &d));
            return;
        }
        if d.phase == Phase::Down {
            self.end_tracking();
            self.flight = None;
            self.moving = Some(self.gates[i]);
        }
        if let Some(gate) = self.moving {
            self.gates[i] = if d.cancelled() {
                gate
            } else {
                gate.moved(
                    d.dx,
                    d.dy,
                    self.area_at(gate.x + d.dx, gate.y + d.dy),
                    self.gates[1 - i],
                )
            };
        }
        if d.phase == Phase::Up {
            self.moving = None;
        }
    }
    fn practice_drag(&mut self, d: &Drag) {
        if self.viewport != 0 {
            let d = *d;
            screens::forward(move |s| s.practice_drag(&d));
            return;
        }
        if d.phase == Phase::Down {
            self.flight = None;
            self.card_start = Some(self.card);
        }
        let Some(start) = self.card_start else { return };
        self.card = start.shifted(d.dx, d.dy);
        self.crossing = cross(self.gates, start, self.card, start.x + d.start_x);
        if d.phase == Phase::Up {
            self.card = if d.cancelled() {
                start
            } else if let Some(c) = self.crossing {
                if c.ready {
                    self.transfer(c.entry);
                    c.landing(self.gates, self.areas()[1 - c.entry])
                } else {
                    start
                }
            } else {
                self.card.inside(self.area_at(
                    self.card.x + self.card.w * 0.5,
                    self.card.y + self.card.h * 0.5,
                ))
            };
            if let Some(c) = self.crossing.filter(|_| !d.cancelled()) {
                self.flight = Some(Flight {
                    start: c,
                    target: self.card,
                    time: self.clock,
                    images: None,
                });
            }
            self.card_start = None;
            self.crossing = None;
        }
    }
    fn end_tracking(&mut self) {
        let captured = self.tracking.take().is_some_and(|t| t.captured);
        if self.showcase.take().is_some() || captured {
            desktop::clear();
        }
        self.carried_frame = None;
        self.snapshots = None;
        self.split_since = None;
        self.crossing = None;
    }
    fn track(&mut self, m: Mouse) {
        let first = m.down && !self.pressed;
        self.pressed = m.down;
        if self.moving.is_some() {
            return;
        }
        if first && self.area_at(m.x, m.y).contains(m.x, m.y) {
            self.flight = None;
            let start = desktop::window(0, m);
            if start.id != 0 {
                self.tracking = Some(Tracking {
                    start,
                    press: m,
                    path: transit::Transit::new(m),
                    captured: false,
                    requested: 0.,
                    retried: false,
                });
            }
        }
        let Some(mut drag) = self.tracking else {
            return;
        };
        // Ordinary clicks and stationary presses need no follow-up Quartz calls.
        if !drag.path.active()
            && self.crossing.is_none()
            && (m.x - drag.press.x).hypot(m.y - drag.press.y) < 3.
        {
            if !m.down {
                self.end_tracking();
            }
            return;
        }
        let current = desktop::window(drag.start.id, m);
        let frame = current.frame;
        let start = drag.start.frame;
        if current.id != drag.start.id
            || current.pid != drag.start.pid
            || (frame.w - start.w).abs() > 1.
            || (frame.h - start.h).abs() > 1.
        {
            self.end_tracking();
            return;
        }
        // Confirm a native window move. Text selections, file drags and resizes
        // must never teleport the stationary window underneath the pointer.
        self.crossing = geometry::desktop_cross(
            self.gates,
            self.area_at(m.x, m.y),
            start,
            frame,
            [drag.press.x, drag.press.y],
            [m.x, m.y],
        );
        let moved = (frame.x - start.x).hypot(frame.y - start.y) >= 8.
            && (frame.x - start.x - (m.x - drag.press.x)).abs() < 40.;
        if m.down && moved && self.capture_allowed && !drag.captured {
            // Start when a native move is confirmed, before the ring is hit.
            self.capture(current);
            drag.captured = true;
            drag.requested = self.clock;
            self.capture_error = false;
            self.tracking = Some(drag);
        }
        if drag.captured && self.snapshots.is_none() {
            if let Some(images) = desktop::images() {
                self.snapshots = Some(images);
                self.capture_error = false;
            } else if desktop::failed() || self.clock - drag.requested > 1.4 {
                if !drag.retried && self.clock - drag.requested > 0.15 && m.down {
                    self.capture_allowed = desktop::capture_access(false);
                    if self.capture_allowed {
                        self.capture(current);
                    }
                    drag.retried = true;
                    drag.requested = self.clock;
                    self.tracking = Some(drag);
                } else if drag.retried {
                    self.capture_error = true;
                }
            }
        }
        if self.traverse(current, m, moved) {
            return;
        }
        if self.crossing.is_some() && self.snapshots.is_some() {
            self.split_since.get_or_insert(self.clock);
        } else {
            self.split_since = None;
        }
        if !m.down {
            if let Some(c) = self.crossing.filter(|c| c.ready) {
                let target = c.landing(self.gates, self.areas()[1 - c.entry]);
                if !desktop::land(current, target) {
                    self.message("Couldn’t move that window. Check Accessibility or try Finder.");
                } else {
                    self.transfer(c.entry);
                    if self.snapshots.is_some() {
                        self.flight = Some(Flight {
                            start: self.preview(c),
                            target,
                            time: self.clock,
                            images: self.snapshots.take(),
                        });
                    }
                }
            }
            self.end_tracking();
        }
    }
    fn preview(&self, c: Crossing) -> Crossing {
        if self.snapshots.is_none() {
            return c;
        }
        let elapsed = self.clock - self.split_since.unwrap_or(self.clock);
        let t = (elapsed as f32 / 0.115).clamp(0., 1.);
        let reveal = if self.showcase.is_some() {
            showcase::reveal(elapsed)
        } else {
            // Blend back toward the real frame as the pointer retreats.
            // A time-only transition would snap on cancellation.
            let approach = (c.progress / 0.16).clamp(0., 1.);
            (1. - (1. - t).powi(3)) * approach * approach * (3. - 2. * approach)
        };
        c.split(self.gates, self.areas(), reveal)
    }
    fn visible_crossing(&self) -> Option<Crossing> {
        self.crossing.map(|c| self.preview(c)).or_else(|| {
            self.flight
                .as_ref()
                .map(|f| f.sample(self.gates, self.clock))
                .or_else(|| self.carried_slice())
        })
    }
    fn transfer(&mut self, entry: usize) {
        self.sent = Some((self.clock, entry));
        self.cue(entry, true);
    }
    fn active(&self) -> bool {
        self.showcase.is_some()
            || self.aim.is_some()
            || self.flight.is_some()
            || self.moving.is_some()
            || self.card_start.is_some()
            || self.pressed
            || self.sent.is_some_and(|(time, _)| self.clock - time < 0.7)
            || self.fired.iter().any(|t| self.clock - t < 0.65)
    }
    fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        if self.viewport != 0 {
            return false;
        }
        if self.hidden {
            return false;
        }
        tx.instant();
        self.clock = clock;
        if self.film.is_some() {
            film::tick(self);
            return true;
        }
        let mut changed = self.flight.is_some();
        if self
            .flight
            .as_ref()
            .is_some_and(|f| clock - f.time >= Flight::DURATION)
        {
            self.flight = None;
        }
        if self.demo {
            return changed;
        }
        let now = Instant::now();
        if self.notice.is_some_and(|(_, deadline)| now >= deadline) {
            self.notice = None;
            changed = true;
        }
        if now >= self.next_check {
            let area = desktop::work_area();
            let screens = screens::list();
            if (area != self.area || screens != self.screens)
                && area.w > 200.
                && area.h > 200.
                && !screens.is_empty()
            {
                let topology_changed = !screens
                    .iter()
                    .map(|s| (s.id, s.frame))
                    .eq(self.screens.iter().map(|s| (s.id, s.frame)));
                if topology_changed {
                    eprintln!("Rune Portal: display layout changed, restoring portals to primary");
                    self.reset(self.practice);
                } else {
                    self.screens = screens;
                    self.area = area;
                }
                changed = true;
            }
            if self.waiting && desktop::access(false) {
                self.enable();
                changed = true;
            }
            if !self.practice && !self.capture_allowed && desktop::capture_access(false) {
                self.capture_allowed = true;
                self.capture_error = false;
                self.message("Split preview is on");
                changed = true;
            }
            self.next_check = now + Duration::from_millis(800);
        }
        if self.aim.is_some() {
            self.aim_step(now);
            changed = true;
        } else if self.showcase.is_some() {
            self.step_showcase();
            changed = true;
        } else if !self.practice {
            let was = self.crossing.is_some() || self.carried_frame.is_some();
            let pressed = self.pressed;
            self.track(desktop::mouse());
            changed |= pressed != self.pressed
                || was
                || self.carried_frame.is_some()
                || self.crossing.is_some()
                || self.flight.is_some();
        }
        // The compositor takes over pacing during interaction. At rest the
        // portal shader runs at a lower rate to save power.
        if !self.active() {
            tx.wake_after(Duration::from_millis(33));
            changed = true;
        }
        screens::refresh(self);
        changed
    }
}

fn action(overlay: &OverlayHandle<World>, command: i32) {
    let panel = overlay.clone();
    overlay.update(move |s, tx| {
        tx.instant();
        if command == 7 && !s.hidden {
            s.stop_aim();
            s.end_tracking();
            s.flight = None;
            s.hidden = true;
            s.pressed = false;
            s.moving = None;
            s.card_start = None;
            screens::refresh(s);
            panel.hide();
            return;
        }
        if s.hidden {
            s.hidden = false;
            panel.show();
        }
        if command != 1 {
            s.stop_aim();
        }
        match command {
            1 => s.start_aim(),
            2 => s.enable(),
            3 => s.reset(true),
            4 => {
                s.waiting = !desktop::access(false);
                desktop::settings(false);
            }
            5 => {
                desktop::settings(true);
                s.message("If asked, reopen Rune Portal to enable split previews");
            }
            6 => s.reset(s.practice),
            9 => desktop::reveal(),
            10 => s.start_showcase(),
            14 => desktop::setup(),
            12 => s.span(),
            11 => s.continuous = desktop::continuous(),
            _ => {}
        }
    });
}

fn demo() -> World {
    World::new(Rect::new(0., 0., 1200., 700.), true, true)
}
fn overlay_spec(display: rune::DisplayTarget) -> rune::ConfiguredOverlay<World> {
    OverlaySpec {
        name: "Rune Portal",
        size: (1200., 700.),
        edge: ScreenEdge::Top,
        margin: 0.,
        align: Align::Start,
        inset: 0.,
        interactive: true,
        view: ui::view,
    }
    .options(OverlayOptions {
        display,
        placement: Some(OverlayPlacement::FullScreen),
        input: OverlayInput::Regions,
        ..Default::default()
    })
    .compositor(render::Scene::default())
    .poll(World::poll)
}
fn main() {
    if rune::is_headless() {
        let spec = AppSpec {
            poll: Some(World::poll),
            scenes: &[
                ("film", film::setup),
                ("aim", |s: &mut World| {
                    s.aim = Some(placement::Placement::new());
                    s.update_preview(600., 350.);
                }),
                ("wide", |s: &mut World| {
                    s.practice = false;
                    s.capture_allowed = true;
                    let bg = Pixels::new();
                    bg.set(1, 1, vec![32, 32, 48, 255]);
                    s.snapshots = Some(vec![s.artwork.clone(), bg]);
                    s.split_since = Some(-1.);
                    s.crossing = Some(showcase::frame(
                        Rect::new(95., 80., 1010., 548.),
                        s.gates,
                        0.5,
                    ));
                }),
                ("crossing", |s: &mut World| {
                    let start = s.card;
                    s.card.x = s.gates[0].x - start.w * 0.5;
                    s.crossing = cross(s.gates, start, s.card, start.x + 50.);
                }),
            ],
            ..AppSpec::new("Rune Portal", (1200., 700.), demo, ui::view)
        };
        App::new(spec).compositor(render::Scene::default()).run();
        return;
    }
    let mut app = App::new(AppSpec::new(
        "Rune Portal",
        (320., 200.),
        || (),
        |_, _| el(),
    ))
    .windowless()
    .accessory();
    let spec = overlay_spec(rune::DisplayTarget::Primary);
    let practice =
        std::env::args().any(|a| a == "--practice" || a == "--smoke") || !desktop::access(false);
    let panel = app.overlay(spec, World::new(desktop::work_area(), practice, false));
    let handle = app.handle();
    screens::attach(handle.clone(), panel.clone());
    let overlay = panel.clone();
    app.handle().update(move |_, _| {
        let shortcut_panel = overlay.clone();
        let shortcut = handle.register_shortcut("ctrl+shift+p".parse().unwrap(), move |_, _| {
            action(&shortcut_panel, 1)
        });
        if let Err(err) = &shortcut {
            eprintln!("Placement shortcut unavailable: {err:?}");
        }
        desktop::menu(shortcut.is_ok(), move |command| {
            if command == 8 {
                handle.quit();
            } else {
                action(&overlay, command);
            }
        });
        desktop::mode(practice);
    });
    #[cfg(debug_assertions)]
    if std::env::args().any(|a| a == "--smoke") {
        smoke::verify(panel.clone(), app.handle());
    }
    panel.show();
    if std::env::args().any(|a| a == "--setup") {
        action(&panel, 14);
    }
    if std::env::args().any(|a| a == "--span") {
        action(&panel, 12);
    }
    if std::env::args().any(|a| a == "--finder-demo") {
        action(&panel, 10);
    }
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn setup_button_survives_global_mouse_down() {
        let mut world = demo();
        world.practice = false;
        let mut rt = Runtime::new(world, ui::view, (1200., 700.), Env::default());
        rt.frame(0.);
        let pick = rune::Pick::new().interactive(true);
        let x = (600..900)
            .map(|x| x as f32)
            .find(|x| {
                rt.element_at_with(*x, 656., pick)
                    .is_some_and(|p| p.key() == Some("enable-split"))
            })
            .unwrap()
            + 20.;
        rt.pointer_move(x, 656.);
        rt.pointer_down(x, 656.);
        rt.state.pressed = true;
        rt.frame(0.03);
        assert_eq!(
            rt.element_at_with(x, 656., pick).unwrap().key(),
            Some("enable-split")
        );
        rt.pointer_up(x, 656.);
        rt.frame(0.02);
        assert!(rt.state.notice.is_some());
    }

    #[test]
    fn drag_across_reverse_and_return() {
        let mut rt = Runtime::new(demo(), ui::view, (1200., 700.), Env::default());
        rt.frame(0.);
        rt.pointer_move(180., 300.);
        rt.pointer_down(180., 300.);
        rt.frame(0.01);
        rt.pointer_move(370., 300.);
        rt.frame(0.01);
        assert!(rt.state.crossing.is_some_and(|c| c.ready));
        rt.pointer_move(180., 300.);
        rt.frame(0.01);
        assert!(rt.state.crossing.is_none());
        assert!(rt.state.sent.is_none());
        rt.pointer_move(390., 300.);
        rt.frame(0.01);
        rt.pointer_up(390., 300.);
        rt.frame(0.01);
        assert_eq!(rt.state.card.x, 824.);
        assert_eq!(rt.state.sent.unwrap().1, 0);
        rt.pointer_move(900., 300.);
        rt.pointer_down(900., 300.);
        rt.frame(0.01);
        rt.pointer_move(720., 300.);
        rt.frame(0.01);
        rt.pointer_up(720., 300.);
        rt.frame(0.01);
        assert_eq!(rt.state.card.x, 88.);
        assert_eq!(rt.state.sent.unwrap().1, 1);
        assert_eq!(rt.state.fired, [-10.; 2]);
    }
}
