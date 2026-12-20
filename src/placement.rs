use crate::{World, desktop};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Placement {
    pub placed: u32,
    pub preview: [Option<crate::Gate>; 2],
    deadline: Instant,
}

impl Placement {
    pub fn new() -> Self {
        Self {
            placed: 0,
            preview: [None, None],
            deadline: Instant::now() + Duration::from_secs(30),
        }
    }
}

impl World {
    fn aimed_gate(&self, i: usize, x: f32, y: f32) -> crate::Gate {
        let gate = self.gates[i];
        gate.moved(
            x - gate.x,
            y - gate.y,
            self.area_at(x, y),
            self.gates[1 - i],
        )
    }
    pub fn update_preview(&mut self, x: f32, y: f32) {
        let Some(aim) = &self.aim else { return };
        let preview = std::array::from_fn(|i| {
            (aim.placed & (1 << i) == 0 && self.area_at(x, y).contains(x, y))
                .then(|| self.aimed_gate(i, x, y))
        });
        self.aim.as_mut().unwrap().preview = preview;
    }
    pub fn start_aim(&mut self) {
        if self.aim.is_some() {
            self.stop_aim();
            return;
        }
        self.end_tracking();
        self.flight = None;
        self.notice = None;
        self.waiting = false;
        self.moving = None;
        self.card_start = None;
        self.pressed = false;
        if desktop::begin_aim() {
            self.aim = Some(Placement::new());
        } else {
            self.message("Couldn’t load the aiming reticle");
        }
    }
    pub fn stop_aim(&mut self) {
        if self.aim.take().is_some() {
            desktop::end_aim();
            self.pressed = desktop::mouse().down;
        }
    }
    pub fn aim_step(&mut self, now: Instant) {
        let Some(aim) = &self.aim else { return };
        let shot = desktop::shot();
        if shot.buttons == 4 || now > aim.deadline {
            self.stop_aim();
            return;
        }
        if shot.buttons == 1 || shot.buttons == 2 {
            let i = (shot.buttons - 1) as usize;
            self.gates[i] = self.aimed_gate(i, shot.x, shot.y);
            self.fired[i] = self.clock;
            self.cue(i, false);
            let aim = self.aim.as_mut().unwrap();
            aim.placed |= shot.buttons;
            aim.deadline = now + Duration::from_secs(30);
        }
        if self.aim.as_ref().is_some_and(|a| a.placed == 3) {
            self.stop_aim();
        } else {
            let mouse = desktop::mouse();
            self.update_preview(mouse.x, mouse.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_matches_clamping_and_only_shows_unplaced_colors() {
        let mut world = crate::demo();
        world.aim = Some(Placement::new());
        world.update_preview(600., 350.);
        let [a, b] = world.aim.as_ref().unwrap().preview.map(Option::unwrap);
        assert_eq!((a.x, a.y), (b.x, b.y));
        world.update_preview(5., 6.);
        let g = world.aim.as_ref().unwrap().preview[0].unwrap();
        assert_eq!(g.x, 40.);
        assert!(g.y >= g.half);
        let other = world.gates[1];
        world.update_preview(other.x, other.y);
        assert_eq!(
            world.aim.as_ref().unwrap().preview[0].unwrap().x,
            other.x - 88.
        );
        for i in [0, 1] {
            world.aim.as_mut().unwrap().placed = 1 << i;
            world.update_preview(600., 350.);
            let preview = world.aim.as_ref().unwrap().preview;
            assert!(preview[i].is_none() && preview[1 - i].is_some());
        }
    }
}
