//! Exercise the real accessory app and GPU overlay without injecting any OS events.
use super::{World, desktop};
use rune::{AppHandle, OverlayHandle, PointerButton, PointerInput};
use std::thread::{sleep, spawn};
use std::time::Duration;

pub fn verify(panel: OverlayHandle<World>, app: AppHandle<()>) {
    spawn(|| {
        sleep(Duration::from_secs(8));
        eprintln!("Overlay timed out");
        std::process::exit(1);
    });
    spawn(move || {
        sleep(Duration::from_millis(650));
        let (tx, rx) = std::sync::mpsc::channel();
        panel.update(move |s, _| {
            let mouse = desktop::Mouse {
                x: s.area.x + s.area.w * 0.5,
                y: s.area.y + s.area.h * 0.5,
                down: false,
            };
            let hit = desktop::window(0, mouse);
            if hit.id != 0 {
                let by_id = desktop::window(hit.id, mouse);
                assert_eq!(by_id.id, hit.id);
                assert_eq!(by_id.pid, hit.pid);
                eprintln!("Quartz window lookup matched by point and by ID.");
            } else {
                eprintln!("No normal window at screen center. Skipped Quartz lookup check.");
            }
            tx.send((s.card, s.gates)).unwrap()
        });
        let (card, [blue, orange]) = rx.recv().unwrap();
        let start = card.x + card.w * 0.5;
        let y = blue.y;
        let step = |event| {
            panel.send_pointer(event);
            sleep(Duration::from_millis(75));
        };
        let left = PointerButton::Primary;
        step(PointerInput::move_to(start, y));
        step(PointerInput::down(start, y, left));
        step(PointerInput::move_to(blue.x, y));
        panel.update(|s, _| assert!(s.crossing.is_some_and(|t| t.ready)));
        step(PointerInput::move_to(start, y));
        panel.update(|s, _| assert!(s.crossing.is_none()));
        step(PointerInput::move_to(blue.x, y));
        step(PointerInput::up(blue.x, y, left));
        panel.update(move |s, _| assert!(s.card.x > orange.x));
        step(PointerInput::move_to(blue.x, y));
        step(PointerInput::down(blue.x, y, left));
        step(PointerInput::move_to(blue.x + 32., y + 21.));
        step(PointerInput::up(blue.x + 32., y + 21., left));

        panel.update(move |s, _| {
            assert_eq!(s.gates[0].x, blue.x + 32.);
            assert_eq!(s.gates[0].y, y + 21.);
            assert!(desktop::test_menu());
        });
        sleep(Duration::from_millis(300));
        panel.update(move |s, _| {
            assert!(s.aim.is_some());
            assert!(
                desktop::test_aim(blue.x - 30., y, 0),
                "placement panel didn't acquire input"
            );
        });
        sleep(Duration::from_millis(180));
        panel.update(move |s, _| {
            assert_eq!(s.gates[0].x, blue.x - 30.);
            assert_eq!(s.aim.as_ref().unwrap().placed, 1);
            assert!(desktop::test_aim(orange.x + 20., y, 1));
        });
        sleep(Duration::from_millis(220));
        panel.update(move |s, _| {
            assert_eq!(s.gates[1].x, orange.x + 20.);
            assert!(s.aim.is_none());
            s.start_aim();
        });
        sleep(Duration::from_millis(300));
        panel.update(move |s, _| {
            assert_eq!(s.aim.as_ref().unwrap().placed, 0);
            assert!(desktop::test_aim(orange.x, y, 1));
        });
        sleep(Duration::from_millis(180));
        panel.update(move |s, _| {
            assert_eq!(s.aim.as_ref().unwrap().placed, 2);
            assert!(desktop::test_aim(blue.x, y, 2));
        });
        sleep(Duration::from_millis(180));
        let stats = panel.surface_stats().summary();
        panel.update(move |s, _| {
            assert!(s.aim.is_none());
            eprintln!("Passed native overlay, placement and Escape tests. {stats}");
            app.quit();
        });
    });
}
