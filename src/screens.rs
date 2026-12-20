//! All portal and drag math uses Quartz points. Each Rune surface subtracts
//! its display origin only when drawing, including on negative-origin screens.
use crate::{Gate, Rect, World, desktop};
use rune::{AppHandle, DisplayTarget, NativeDisplayId, OverlayHandle};
use std::cell::RefCell;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Screen {
    pub frame: Rect,
    pub work: Rect,
    pub id: u32,
}
unsafe extern "C" {
    fn rp_screens(out: *mut Screen, limit: usize) -> usize;
}
pub fn list() -> Vec<Screen> {
    let mut screens = [Screen::default(); 16];
    let n = unsafe { rp_screens(screens.as_mut_ptr(), screens.len()) };
    screens[..n].to_vec()
}
impl World {
    pub fn screen(&self, x: f32, y: f32) -> Option<Screen> {
        self.screens
            .iter()
            .copied()
            .find(|s| s.frame.contains(x, y))
    }
    pub fn area_at(&self, x: f32, y: f32) -> Rect {
        self.screen(x, y).map_or(self.area, |s| s.work)
    }
    pub fn areas(&self) -> [Rect; 2] {
        self.gates.map(|g| self.area_at(g.x, g.y))
    }
    pub fn origin(&self) -> (f32, f32) {
        let s = self.screens[self.viewport].frame;
        (s.x, s.y)
    }
    pub fn capture(&self, w: desktop::Window) {
        let ids = self
            .screens
            .iter()
            .map(|screen| {
                let f = screen.frame;
                if w.frame.intersects(f) || self.gates.iter().any(|g| f.contains(g.x, g.y)) {
                    screen.id
                } else {
                    0
                }
            })
            .collect::<Vec<_>>();
        desktop::capture(w.id, &ids);
    }
    fn uses_screen(&self, screen: Screen) -> bool {
        self.gates.iter().any(|g| screen.frame.contains(g.x, g.y))
            || self.moving.is_some()
            || self.aim.is_some()
            || self.card_start.is_some()
            || (self.practice && screen.frame.intersects(self.card))
            || (self
                .crossing
                .is_some_and(|c| screen.frame.intersects(c.source)))
    }
    pub fn span(&mut self) {
        if self.screens.len() < 2 {
            self.message("Connect a second display to span portals");
            return;
        }
        self.end_tracking();
        self.flight = None;
        self.gates = [
            Gate::pair(self.screens[0].work)[0],
            Gate::pair(self.screens[1].work)[1],
        ];
        self.fired = [self.clock; 2];
    }
}

// One controller owns the mouse, capture and menu. Secondary surfaces receive
// cheap copies of the model (Rune pixel buffers are reference-counted).
struct Surfaces {
    app: AppHandle<()>,
    primary: OverlayHandle<World>,
    others: Vec<(u32, OverlayHandle<World>)>,
}
thread_local! {static SURFACES:RefCell<Option<Surfaces>>=const{RefCell::new(None)};}
pub fn attach(app: AppHandle<()>, primary: OverlayHandle<World>) {
    SURFACES.with(|v| {
        *v.borrow_mut() = Some(Surfaces {
            app,
            primary,
            others: vec![],
        })
    });
}
pub fn forward(f: impl FnOnce(&mut World) + Send + 'static) {
    SURFACES.with(|v| {
        if let Some(s) = v.borrow().as_ref() {
            s.primary.update(move |w, tx| {
                tx.instant();
                f(w)
            });
        }
    });
}
pub fn refresh(w: &World) {
    SURFACES.with(|v| {
        let mut v = v.borrow_mut();
        let Some(s) = v.as_mut() else {
            return;
        };
        s.others.retain(|(id, p)| {
            let keep = !w.hidden
                && w.screens
                    .iter()
                    .skip(1)
                    .any(|screen| screen.id == *id && w.uses_screen(*screen));
            if !keep {
                p.close();
            }
            keep
        });
        if w.hidden {
            return;
        }
        for (index, screen) in w.screens.iter().enumerate().skip(1) {
            let id = screen.id;
            let mirror = || {
                let mut snap = w.clone();
                snap.viewport = index;
                snap
            };
            if let Some((_, p)) = s.others.iter().find(|(i, _)| *i == id) {
                let snap = mirror();
                p.update(move |state, tx| {
                    tx.instant();
                    *state = snap;
                });
            } else if w.uses_screen(*screen) {
                let snap = mirror();
                let p = s.app.overlay(move || {
                    (
                        crate::overlay_spec(DisplayTarget::Native(NativeDisplayId::MacOS(id))),
                        snap,
                    )
                });
                p.show();
                s.others.push((id, p));
            }
        }
    });
}
