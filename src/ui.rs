use crate::{Rect, World, desktop};
use rune::{Color, Cx, Drag, El, Pixels, TextStyle, Tx, el, row, text};

fn c(rgb: u32) -> Color {
    let f = |i: u32| (((rgb >> i) & 255) as f32 / 255.).powf(2.2);
    Color {
        r: f(16),
        g: f(8),
        b: f(0),
        a: 1.,
    }
}

// A small, self-contained postcard for testing without any desktop access.
pub fn landscape() -> Pixels {
    let (w, h) = (700, 380);
    let mut rgba = Vec::with_capacity(w * h * 4);
    let mut rng = 73u32;
    let mut random = || {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (rng >> 8) as f32 / 16777216.
    };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.))
    };
    for j in 0..h {
        let y = j as f32 / h as f32;
        let shimmer = random();
        for i in 0..w {
            let x = i as f32 / w as f32;
            let sun = (x - 0.64).hypot((y - 0.46) * 0.54);
            let mut ink = mix([33., 33., 92.], [221., 122., 143.], y * 1.9);
            ink = mix(ink, [255., 191., 115.], (y - 0.37) * 3.);
            ink = mix(ink, [255., 211., 141.], 0.48 * (-sun * 8.).exp());
            if sun < 0.076 {
                ink = [255., 241., 190.];
            }
            if y < 0.29 && random() > 0.9988 {
                ink = [255., 230., 210.];
            }
            for (k, color) in [[149., 86., 121.], [92., 64., 119.], [48., 47., 93.]]
                .into_iter()
                .enumerate()
            {
                let a = x * 10. + k as f32 * 4.;
                let ridge = 0.475
                    + k as f32 * 0.075
                    + 0.12 * (x * 3.1).sin()
                    + 0.067 * a.sin()
                    + 0.023 * (a * 3.9).sin()
                    + 0.01 * (a * 11.).cos()
                    + random() * 0.008;
                if y > ridge {
                    ink = color;
                }
            }
            if y > 0.707 {
                ink = mix([202., 117., 135.], [53., 47., 100.], (y - 0.707) * 3.2);
                if (x - 0.64).abs() < (0.02 + shimmer * 0.085) * (1.13 - y) * 2.5 && shimmer > 0.24
                {
                    ink = [253., 193., 137.];
                }
                if (x - 0.45).abs() > 0.44 - (y - 0.7) * 0.6 + 0.025 * (y * 88.).sin() {
                    ink = [29., 32., 67.];
                }
            }
            let noise = (random() - 0.5) * 9.;
            rgba.extend(ink.map(|v| (v + noise) as u8));
            rgba.push(255);
        }
    }
    let pixels = Pixels::new();
    pixels.set(w as u32, h as u32, rgba);
    pixels
}

fn panel(r: Rect) -> El {
    el().absolute(r.x, r.y).size(r.w, r.h)
}
fn crop(frame: Rect, clip: Rect, content: El) -> El {
    panel(clip)
        .clip_rounded(0.)
        .child(content.absolute(frame.x - clip.x, frame.y - clip.y))
}
fn card(s: &World) -> El {
    let (w, h) = (s.card.w, s.card.h);
    let mut top = el().size(w, 30.).center().child(
        text("Dusk.png")
            .font(TextStyle::new(12., 590.))
            .color(c(0xebeaf3)),
    );
    for (i, color) in [0xff625a, 0xffbd44, 0x2ccc52].into_iter().enumerate() {
        top = top.child(
            el().absolute(11. + i as f32 * 15., 10.)
                .size(10., 10.)
                .radius(5.)
                .fill(c(color)),
        );
    }
    el().size(w, h)
        .radius(13.)
        .fill(c(0x22212e))
        .clip_rounded(13.)
        .child(top)
        .child(el().absolute(0., 30.).size(w, h - 30.).pixels(&s.artwork))
        .child(
            el().absolute(0., 0.)
                .size(w, h)
                .radius(13.)
                .border(1., Color::WHITE.alpha(0.25)),
        )
}
fn chip(label: &str) -> El {
    el().h(36.)
        .px(16.)
        .center()
        .radius(18.)
        .fill(c(0x151720).alpha(0.97))
        .border(1., Color::WHITE.alpha(0.15))
        .shadow(5., 15., Color::BLACK.alpha(0.22))
        .child(
            text(label.to_owned())
                .font(TextStyle::new(13., 540.))
                .color(Color::WHITE),
        )
}
pub fn view(s: &World, cx: &mut Cx<World>) -> El {
    let (w, h) = cx.window_size();
    let (ox, oy) = s.origin();
    let panel = |rect: Rect| panel(rect.shifted(-ox, -oy));
    let crop = |frame: Rect, clip: Rect, child: El| {
        crop(frame.shifted(-ox, -oy), clip.shifted(-ox, -oy), child)
    };
    let mut root = el().size(w, h);
    if s.demo {
        root = root.gradient(c(0x171924), c(0x292739));
    }
    let crossing = s.visible_crossing();
    if s.film.is_some() {
        let images = s.snapshots.as_ref().unwrap();
        root = root.pixels(&images[1]);
        if crossing.is_none() {
            root = root.child(
                panel(s.card)
                    .radius(15.)
                    .shadow(9., 22., Color::BLACK.alpha(0.31))
                    .pixels(&images[0])
                    .border(0.7, Color::WHITE.alpha(0.22)),
            );
        }
    }
    if s.practice && s.showcase.is_none() {
        if let Some(t) = crossing {
            let near = t.source.side(s.gates[t.entry].x, !t.right);
            let far = t.emerging();
            if near.w > 0. {
                root = root.child(crop(t.source, near, card(s)));
            }
            if far.w > 0. {
                root = root.child(crop(t.projected, far, card(s)));
            }
        } else {
            root = root.child(
                panel(s.card)
                    .radius(13.)
                    .shadow(8., 24., Color::BLACK.alpha(0.35))
                    .child(card(s)),
            );
        }
        root = root.child(panel(s.card).key("practice").hit().on_drag(
            |s: &mut World, d: &mut Drag, tx: &mut Tx| {
                tx.instant();
                s.practice_drag(d)
            },
        ));
    } else if let Some(t) = crossing {
        let far = t.emerging();
        let color = c(if t.entry == 0 { 0xff873c } else { 0x3eb7ff });
        let images = s
            .snapshots
            .as_ref()
            .or_else(|| s.flight.as_ref()?.images.as_ref());
        if let Some(images) = images {
            let window = &images[0];
            let background = &images[s.viewport + 1];
            let screen = Rect::new(ox, oy, w, h);
            let r = t.source;
            // Hide the native frame, then draw both complementary crops from
            // the same snapshot. Their scale and source pixel boundary agree.
            let real = s.carried_frame.map(|r| r.0).unwrap_or_else(|| {
                s.flight
                    .as_ref()
                    .map_or_else(|| s.crossing.unwrap().source, |f| f.target)
            });
            let mask = Rect::new(real.x - 62., real.y - 46., real.w + 124., real.h + 124.);
            if s.film.is_none() && mask.intersects(screen) {
                root = root.child(panel(mask).pixels_wrap(
                    background,
                    [screen.x - mask.x, screen.y - mask.y, w, h],
                    rune::PixelsWrap::Extend,
                ));
            }
            for (rect, slice, entry) in [(r, t.remaining(), true), (t.projected, far, false)] {
                if slice.w < 0.25 || !slice.intersects(screen) {
                    continue;
                }
                let rounding = (rect.w / real.w * 14.).clamp(5., 16.);
                let outside = entry == t.right;
                let radii = if outside {
                    [rounding, 0., 0., rounding]
                } else {
                    [0., rounding, rounding, 0.]
                };
                let progress = (t.entered.w / t.source.w).clamp(0., 1.);
                let strength = 4. * progress * (1. - progress);
                let mut piece =
                    panel(slice)
                        .corners(radii)
                        .shadow(9., 22., Color::BLACK.alpha(0.31));
                // Sample one shared texture in narrow, contiguous bands next to
                // the seam. The rest of the window remains pixel aligned.
                // Draw only the textured subrectangles. Stacking a full 6K
                // image under every clip becomes expensive on two displays.
                let mut prev = 0.;
                for edge in [7., 13., 20., 28., 37., 48., 62., 84., f32::INFINITY] {
                    let end = if strength > 0.01 {
                        slice.w.min(edge)
                    } else {
                        slice.w
                    };
                    if end <= prev {
                        continue;
                    }
                    let x = if outside { slice.w - end } else { prev };
                    let pull = (1. - (prev + end) * 0.5 / 84.).max(0.).powi(3) * strength;
                    let shift = pull * (rect.h * 0.036).min(16.);
                    let dx = rect.x - slice.x - x;
                    let strip = el().absolute(x, 0.).size(end - prev, rect.h).pixels_wrap(
                        window,
                        [dx, -shift, rect.w, rect.h + 2. * shift],
                        rune::PixelsWrap::Extend,
                    );
                    piece = piece.child(strip);
                    prev = end;
                }
                root = root.child(
                    piece
                        .border(0.7, Color::WHITE.alpha(0.22))
                        .clip_corners(radii),
                );
            }
        } else if !s.capture_allowed || s.capture_error {
            let target = if t.anchored {
                t.landing(s.gates, s.areas()[1 - t.entry])
            } else {
                far
            };
            root = root.child(
                panel(target)
                    .radius(12.)
                    .fill(color.alpha(0.09))
                    .border(1.5, color.alpha(if t.ready { 0.88 } else { 0.48 })),
            );
        }
    }
    for (i, g) in s.gates.iter().enumerate() {
        root = root.child(
            el().key(if i == 0 { "blue" } else { "orange" })
                .absolute(g.x - ox - 26., g.y - oy - g.half)
                .size(52., g.half * 2.)
                .hit()
                .on_drag(move |s: &mut World, d: &mut Drag, tx: &mut Tx| {
                    tx.instant();
                    s.portal_drag(i, d)
                }),
        );
    }
    if s.viewport != 0 {
        return root;
    }
    let mut controls = row()
        .absolute(s.area.x, s.area.y + s.area.h - 64.)
        .size(s.area.w, 40.)
        .gap(10.)
        .center();
    if let Some(aim) = &s.aim {
        let mut guide = row()
            .h(42.)
            .px(17.)
            .items_center()
            .gap(10.)
            .radius(21.)
            .fill(c(0x12141e).alpha(0.97))
            .border(1., Color::WHITE.alpha(0.2))
            .shadow(6., 16., Color::BLACK.alpha(0.3));
        for (i, label, color) in [(0, "Left click", 0x51caff), (1, "Right click", 0xff9842)] {
            let placed = aim.placed & (1 << i) != 0;
            guide = guide
                .child(
                    el().size(11., 16.)
                        .radius(6.)
                        .border(2., c(color))
                        .fill(if placed { c(color) } else { Color::TRANSPARENT }),
                )
                .child(
                    text(if placed { "Placed" } else { label })
                        .font(TextStyle::new(13., 580.))
                        .color(Color::WHITE),
                )
                .child(el().size(1., 16.).fill(Color::WHITE.alpha(0.2)));
        }
        controls = controls.child(
            guide.child(
                text("Esc  Done")
                    .font(TextStyle::new(13., 540.))
                    .color(c(0xc9cbd6)),
            ),
        );
    } else if s.showcase.is_some() {
        controls = controls.child(chip("Finder preview  ·  Click to stop"));
    } else if let Some(t) = s.crossing {
        controls = controls.child(chip(if !s.practice && !s.capture_allowed {
            "Outline only · Enable Split Preview in the rings menu"
        } else if s.capture_error && !s.practice {
            "Window preview unavailable · Try reopening Rune Portal"
        } else if t.ready && s.continuous && !s.practice {
            "Drag through or release to send"
        } else if t.ready {
            "Release to send"
        } else if t.anchored {
            "Move the pointer into the ring"
        } else {
            "Keep dragging to send"
        }));
    } else if s.carried_frame.is_some() {
        controls = controls.child(chip("Drag back through to return"));
    } else if let Some((notice, _)) = s.notice {
        controls = controls.child(chip(notice));
    } else if !s.practice && (!s.capture_allowed || s.capture_error) {
        // Keep the hit region alive from mouse-down through mouse-up.
        // Global button polling also sees clicks on the overlay itself.
        controls = controls
            .child(chip(if s.capture_error {
                "Preview unavailable"
            } else {
                "Screen recording is off"
            }))
            .child(
                el().key("enable-split")
                    .h(36.)
                    .px(16.)
                    .center()
                    .radius(18.)
                    .hit()
                    .fill(c(0xebf7ff))
                    .hover_fill(c(0xc0e6ff))
                    .child(
                        text("Enable Split Preview…")
                            .font(TextStyle::new(13., 600.))
                            .color(c(0x12141e)),
                    )
                    .on_press(|s: &mut World| {
                        if !s.demo {
                            desktop::settings(true);
                        }
                        s.message("Turn on Rune Portal under Screen & System Audio Recording");
                    }),
            );
    } else if s.practice {
        controls = controls.child(chip("Drag Dusk.png into either portal"));
        if !s.demo {
            controls = controls.child(
                chip("Place portals")
                    .hit()
                    .on_press(|s: &mut World| s.start_aim()),
            );
            controls = controls.child(
                el().h(36.)
                    .px(16.)
                    .center()
                    .radius(18.)
                    .hit()
                    .fill(c(0xf3f5ff))
                    .hover_fill(c(0xd0eaff))
                    .child(
                        text("Use real windows…")
                            .color(c(0x171924))
                            .font(TextStyle::new(13., 600.)),
                    )
                    .on_press(|s: &mut World| s.enable()),
            );
        }
    }
    root = root.child(controls);
    if let Some(film) = &s.film {
        root = film.overlay(s, root);
    }
    root
}
