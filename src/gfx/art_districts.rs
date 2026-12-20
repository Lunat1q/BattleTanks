//! District landmarks. The terrain owns collision and decides when gates open.
use super::canvas::*;
use bevy::math::vec2 as v;
use bevy::prelude::Image;

pub fn emblem(n: usize) -> Image {
    let mut c = Canvas::new(32., 32., 4.);
    if n == 1 {
        // The road leads into the city. Leave the scarecrow on its own achievement.
        c.paint(|p| sd_circle(p, v(4., 5.), 7.), |_| rgb(0.99, 0.65, 0.25));
        for (x, top) in [(-8., 4.), (-3., 10.), (2., 5.), (7., 2.)] {
            c.paint(
                |p| sd_box(p, v(x, top * 0.5 - 1.), v(2.3, top * 0.5 + 1.)),
                |p| {
                    if p.x < x - 0.3 && (p.y - top).rem_euclid(3.) < 1. { rgb(1., 0.85, 0.51) } else { rgb(0.29, 0.36, 0.48) }
                },
            );
        }
        c.paint(
            |p| sd_poly(p, &[v(-3., -2.), v(3., -2.), v(12., -11.), v(-12., -11.)]),
            |p| {
                if p.x.abs() > -p.y - 0.6 {
                    rgb(0.78, 0.8, 0.83)
                } else if p.x.abs() < -p.y * 0.13 && (p.y + 3.).rem_euclid(5.) < 3. {
                    rgb(1., 0.76, 0.3)
                } else {
                    rgb(0.22, 0.24, 0.28)
                }
            },
        );
    } else {
        super::badge_city::district(n, &mut c);
    }
    c.into_image()
}

pub const CITADEL_GATE: usize = 9;

/// The four-by-two gate in the bastion wall. The pointed iron bars and the shield
/// share one silhouette across the whole opening, including off-grid bastions.
pub fn portcullis() -> Image {
    let mut c = Canvas::new(32., 16., super::art_world::PPU);
    let steel = rgb(0.56, 0.65, 0.77);
    let brass = rgb(0.95, 0.76, 0.34);
    c.fill(|_| rgb(0.05, 0.07, 0.12));
    // A row of seven downward-facing spikes.
    let bar = [v(-1., 8.), v(1., 8.), v(1., -4.), v(1.65, -4.), v(0., -7.8), v(-1.65, -4.), v(-1., -4.)];
    let local = |x: f32| (x + 2.).rem_euclid(4.) - 2.;
    c.paint(|p| sd_poly(v(local(p.x), p.y), &bar).max(p.x.abs() - 14.), |p| shade(steel, if local(p.x) < 0. { 1.18 } else { 0.68 }));
    for y in [5.6, -2.4] {
        c.outlined(|p| sd_box(p, v(0., y), v(16., 1.15)), 0.33, |p| shade(steel, if p.y > y + 0.6 { 1.1 } else { 0.55 }));
        c.paint(|p| sd_circle(v(local(p.x), p.y), v(0., y), 0.46), |_| brass);
    }
    let shield = [v(-5.2, 5.8), v(0., 7.), v(5.2, 5.8), v(4.5, -2.), v(0., -6.5), v(-4.5, -2.)];
    c.outlined(
        |p| sd_poly(p, &shield),
        0.5,
        |p| {
            if sd_poly(p, &shield) > -0.85 { brass } else { shade(rgb(0.17, 0.24, 0.43), if p.x < 0. { 1.25 } else { 0.8 }) }
        },
    );
    let crest = star(v(0., 1.), 3.6, 1.85, 5);
    c.paint(|p| sd_poly(p, &crest), |_| brass);
    c.into_image()
}

/// The texture repeats every 208 units. Keep its brightest paint below the value of steel and shells.
pub fn paving(n: usize) -> Image {
    let mut c = Canvas::new(208., 208., 1.);
    c.fill(|p| {
        let x = p.x.abs();
        let y = p.y.abs();
        let line = |s: f32, period: f32| (s + period * 0.5).rem_euclid(period) - period * 0.5;
        let (tone, amount) = match n {
            // Outskirts. A weathered access road fades into uneven grass verges.
            1 => {
                let wear = noise(p / 6.5, 43, 32);
                let verge = noise(p / 26., 44, 8);
                let grass = ((x - 36.) / 9. + (verge - 0.5) * 1.6 + (wear - 0.5) * 0.5).clamp(0., 1.);
                if x < 1. && line(p.y, 26.).abs() < 6. {
                    (rgb(0.59, 0.47, 0.23), 0.22 * wear)
                } else if (x - 33.).abs() < 1. {
                    (rgb(0.42, 0.45, 0.46), 0.15 * wear)
                } else {
                    let surface = mix(rgb(0.16, 0.18, 0.21), rgb(0.14, 0.24, 0.13), grass);
                    (surface, 0.16 + grass * (0.27 * verge + 0.2 * wear))
                }
            }
            // Market bays flank both sides of the street.
            2 => {
                let bay = (x - 61.).abs() < 18. && (line(p.y, 52.).abs() < 1. || (x - 44.).abs() < 1.);
                let stripe = (x - 40.).abs() < 2. && line(p.y, 8.).abs() < 2.;
                (rgb(0.44, 0.31, 0.16), if bay || stripe { 0.22 } else { 0.03 })
            }
            // Two rows of slotted canal drains.
            3 => {
                let d = (x - 52.).abs();
                if d < 4. && line(p.y, 4.) < 0. {
                    (rgb(0.01, 0.04, 0.05), 0.72)
                } else {
                    (rgb(0.21, 0.38, 0.42), if d < 5. { 0.25 } else { 0.065 })
                }
            }
            // Old Town staggered cobblestones.
            4 => {
                let row = (p.y / 8.).floor();
                let seam = line(p.x + row * 8., 16.).abs() < 1. || p.y.rem_euclid(8.) < 1.;
                if seam {
                    (gray(0.025), 0.44)
                } else {
                    (rgb(0.36, 0.27, 0.25), 0.06 + 0.065 * hash(((p.x + row * 8.) / 16.).round() as i32, row as i32, 14))
                }
            }
            // Ironworks plate seams, rivets and worn safety paint.
            5 => {
                let u = line(p.x, 52.).abs();
                let w = line(p.y, 52.).abs();
                if (x - 52.).abs() < 3. && line(p.x + p.y, 12.) > 0. {
                    (rgb(0.51, 0.31, 0.10), 0.19)
                } else if u.min(w) < 1. {
                    (gray(0.02), 0.56)
                } else {
                    (rgb(0.35, 0.33, 0.32), if v(u - 3.5, w - 3.5).length() < 1.2 { 0.36 } else { 0.045 })
                }
            }
            // Frost blown across the path in thin drifts.
            6 => {
                let wind = noise(v(p.x, p.y * 5.) / 26., 13, 8);
                (rgb(0.36, 0.48, 0.55), 0.035 + 0.19 * wind.powi(3))
            }
            // Timber quay, with paired bolts securing the planks.
            7 => {
                let board = line(p.y, 8.);
                if board.abs() > 3. || (line(x - 24., 52.).abs() < 1. && board.abs() < 1.) {
                    (gray(0.025), 0.54)
                } else {
                    (rgb(0.34, 0.23, 0.15), 0.08 + 0.12 * hash(0, (p.y / 8.).round() as i32, 17))
                }
            }
            // Rail beds run along the two outer lanes.
            8 => {
                let d = (x - 52.).abs();
                if (d - 8.).abs() < 1. {
                    (rgb(0.33, 0.35, 0.37), 0.35)
                } else {
                    (rgb(0.32, 0.21, 0.14), if d < 13. && line(p.y, 13.).abs() < 2.5 { 0.27 } else { 0.03 })
                }
            }
            // Diamond inlays and a central parade route.
            _ => {
                let border = (x - 27.).abs();
                let inlay = line(x + y, 26.).abs() < 1. || line(x - y, 26.).abs() < 1.;
                if border < 1.5 || (x < 26. && inlay) {
                    (rgb(0.47, 0.34, 0.17), 0.19)
                } else {
                    (rgb(0.36, 0.10, 0.15), if x < 26. { 0.22 } else { 0.04 })
                }
            }
        };
        alpha(tone, amount * (0.54 + 0.46 * hash(p.x.floor() as i32, p.y.floor() as i32, 38)))
    });
    c.into_image()
}
