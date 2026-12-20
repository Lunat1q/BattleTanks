//! District armour. A 16-unit design grid, displayed at 32 in the field. All ten share
//! the same centreline and muzzle plane as the original boss. Only the track links move.
use super::canvas::*;
use bevy::math::{Vec2, vec2 as v};
use bevy::prelude::Image;

#[derive(Clone, Copy)]
enum Model {
    Anvil,
    Jackal,
    Manta,
    Ram,
    TwinFang,
    Dredger,
    Lancer,
    Viper,
    Goliath,
    Overlord,
}
use Model::*;

const MODELS: [Model; crate::rules::CITY_DISTRICTS] = [Anvil, Jackal, Manta, Ram, TwinFang, Dredger, Lancer, Viper, Goliath, Overlord];

pub fn bosses() -> Vec<[Image; 2]> {
    MODELS.into_iter().map(|model| [0, 1].map(|frame| paint(model, frame).into_image())).collect()
}

/// Bevels and an inset keyline keep the plates legible under the red damage tint.
fn plate(c: &mut Canvas, shape: impl Fn(Vec2) -> f32, light: f32) {
    c.outlined(&shape, 0.26, |p| {
        let depth = -shape(p);
        let edge = if depth < 0.32 {
            if shape(p + v(-0.12, 0.18)) > -depth { 0.23 } else { -0.22 }
        } else if depth < 0.46 {
            -0.12
        } else {
            0.
        };
        gray((light + edge + 0.014 * (p.y - p.x)).clamp(0.12, 1.))
    });
}

fn slab(c: &mut Canvas, at: Vec2, half: Vec2, light: f32) {
    plate(c, |p| sd_rbox(p, at, half, 0.35), light);
}

/// Coordinates describe a plate on the right. Mirror it on the other flank.
fn wings(c: &mut Canvas, points: &[Vec2], light: f32) {
    plate(c, |p| sd_poly(v(p.x.abs(), p.y), points), light);
}

fn tracks(c: &mut Canvas, frame: u32, x: f32, y: f32, width: f32, length: f32) {
    let half = v(width, length) * 0.5;
    c.outlined(
        |p| sd_rbox(v(p.x.abs(), p.y), v(x, y), half, 0.55),
        0.24,
        |p| {
            let u = (p.x.abs() - x).abs() / half.x;
            let t = (p.y + frame as f32 * 0.65).rem_euclid(1.3);
            gray(if u > 0.84 || t < 0.28 {
                0.13
            } else if t < 0.51 {
                0.60
            } else {
                0.32
            })
        },
    );
}

fn gun(c: &mut Canvas, width: f32) {
    c.outlined(|p| sd_box(p, v(0., 3.8), v(width, 3.8)), 0.23, |p| gray(0.9 - 0.42 * (p.x / width).abs()));
    slab(c, v(0., 7.05), v(width + 0.23, 0.62), 0.54);
}

fn paint(model: Model, frame: u32) -> Canvas {
    let mut c = Canvas::new(16., 16., 10.);
    let a = &mut c;
    // Each hull has a different stance, even as a solid cut-out.
    match model {
        Anvil => {
            tracks(a, frame, 5.7, -1.8, 3.2, 11.5);
            slab(a, v(0., -1.), v(4.4, 6.3), 0.47);
            slab(a, v(0., 3.5), v(7.7, 2.4), 0.70);
            slab(a, v(0., -1.), v(2.9, 4.5), 0.34);
        }
        Jackal => {
            tracks(a, frame, 6., -1.45, 3.1, 11.65);
            slab(a, v(0., -0.8), v(4.6, 6.), 0.36);
            wings(a, &[v(1.55, 0.55), v(6.1, 7.5), v(6.6, -2.6), v(3.3, -4.1)], 0.68);
            wings(a, &[v(4.1, 1.), v(5.9, 4.7), v(6.2, -1.)], 0.24);
        }
        Manta => {
            tracks(a, frame, 5.95, -0.9, 3.1, 11.8);
            slab(a, v(0., -1.1), v(3.1, 6.3), 0.43);
            wings(a, &[v(0., 6.), v(7.6, 2.), v(7.6, -4.9), v(3., -3.), v(0., -3.)], 0.65);
            wings(a, &[v(4.5, 1.4), v(6.6, 0.3), v(6.6, -3.7), v(5., -2.)], 0.32);
        }
        Ram => {
            tracks(a, frame, 5.4, -0.7, 3.6, 13.6);
            slab(a, v(0., -1.6), v(4.5, 5.8), 0.46);
            wings(a, &[v(1.3, 3.5), v(6.4, 7.6), v(7.6, 7.), v(7.6, 3.), v(4., 0.), v(1., 1.)], 0.82);
        }
        TwinFang => {
            slab(a, v(0., -1.), v(6.6, 3.9), 0.39);
            tracks(a, frame, 6.1, 0., 3., 15.);
            wings(a, &[v(3., 4.), v(4.5, 6.6), v(5.9, 4.9), v(5.9, -5.6), v(3., -6.8)], 0.64);
        }
        Dredger => {
            tracks(a, frame, 5.6, -2., 3.4, 11.2);
            slab(a, v(0., -1.), v(4., 5.7), 0.44);
            slab(a, v(0., 5.4), v(7.65, 1.4), 0.72);
            for x in -3..=3 {
                slab(a, v(x as f32 * 2.15, 6.75), v(0.57, 0.72), 0.68);
            }
            wings(a, &[v(3., 4.2), v(5., 4.2), v(6.4, -2.5), v(4.7, -2.5)], 0.76);
        }
        Lancer => {
            tracks(a, frame, 5.7, -2.9, 3.6, 9.3);
            slab(a, v(0., -1.), v(4.7, 5.7), 0.38);
            wings(a, &[v(1.9, 5.7), v(4.8, 3.), v(7.5, -5.1), v(4.2, -3.8), v(2., 0.)], 0.72);
        }
        Viper => {
            tracks(a, frame, 5.9, 1., 3.2, 11.5);
            slab(a, v(0., -1.), v(4.6, 5.), 0.33);
            wings(a, &[v(1., 1.), v(7.2, 5.2), v(7.55, 1.4), v(4.7, -7.6), v(3., -3.)], 0.7);
            wings(a, &[v(4., 1.), v(6.4, 3.1), v(4.9, -4.)], 0.23);
        }
        Goliath => {
            slab(a, Vec2::ZERO, v(5.6, 7.5), 0.46);
            for y in [-4.5, 4.5] {
                tracks(a, frame, 6.05, y, 3.35, 6.1);
            }
            slab(a, Vec2::ZERO, v(6.2, 2.2), 0.72);
        }
        Overlord => {
            tracks(a, frame, 6.0, -1.5, 3.3, 11.6);
            slab(a, v(0., -2.), v(5.3, 5.55), 0.52);
            wings(a, &[v(1., 1.), v(3.1, 7.6), v(4.6, 3.9), v(7.55, 6.2), v(7.55, 0.), v(4., -3.)], 0.82);
            wings(a, &[v(4., -2.), v(7.55, -0.7), v(7.55, -3.), v(4., -5.)], 0.64);
        }
    }
    // The standard shot comes from the centre even on split hulls.
    if !matches!(model, TwinFang) {
        for y in [-5.9, -5.15, -4.4] {
            a.paint(|p| sd_box(p, v(0., y), v(2.15, 0.18)), |_| gray(0.16));
        }
    }
    match model {
        TwinFang => {
            wings(a, &[v(1., 2.), v(1.85, 6.9), v(2.55, 3.), v(2., 1.)], 0.78);
            gun(a, 0.62);
        }
        Manta | Viper | Overlord => {
            slab(a, v(0., 3.3), v(1.65, 2.35), 0.5);
            gun(a, 0.82);
        }
        Goliath => gun(a, 1.3),
        Lancer => gun(a, 0.54),
        _ => gun(a, 0.9),
    }
    match model {
        Anvil => {
            slab(a, v(0., 0.8), v(4.3, 1.9), 0.84);
            slab(a, v(0., -1.5), v(2.1, 1.65), 0.64);
        }
        Jackal | Lancer => plate(
            a,
            |p| sd_poly(p, &[v(0., if matches!(model, Lancer) { 3. } else { 4.6 }), v(3.3, -1.3), v(2., -4.), v(-2., -4.), v(-3.3, -1.3)]),
            0.8,
        ),
        Manta => plate(a, |p| sd_circle(p * v(0.72, 1.25), Vec2::ZERO, 3.45), 0.82),
        Ram => plate(a, |p| sd_rbox(p, v(0., -0.7), v(3.7, 3.7), 2.), 0.66),
        TwinFang => plate(a, |p| sd_rbox(v(p.x.abs(), p.y), v(1.72, -0.5), v(1.48, 3.85), 1.), 0.81),
        Dredger => slab(a, v(0., -1.), v(3.3, 2.6), 0.72),
        Viper => plate(a, |p| sd_poly(p, &[v(0., 4.6), v(3.7, 1.), v(0., -4.8), v(-3.7, 1.)]), 0.87),
        Goliath => {
            slab(a, Vec2::ZERO, v(4.45, 4.1), 0.78);
            slab(a, Vec2::ZERO, v(3.1, 2.9), 0.43);
        }
        Overlord => plate(a, |p| sd_circle(p, Vec2::ZERO, 4.35), 0.36),
    }
    match model {
        Overlord => {
            let crest = star(Vec2::ZERO, 3.6, 1.85, 5);
            a.outlined(|p| sd_poly(p, &crest), 0.2, |_| gray(0.99));
        }
        TwinFang => a.paint(|p| sd_box(v(p.x.abs(), p.y), v(1.7, -1.), v(0.48, 1.7)), |_| gray(0.21)),
        Jackal | Viper => wings(a, &[v(0.3, 0.4), v(2., 1.35), v(1.3, -0.45), v(0.3, -0.78)], 0.21),
        _ => {
            let at = v(0., -0.6);
            let size = if matches!(model, Goliath | Ram) { 2.2 } else { 1.3 };
            plate(a, |p| sd_circle(p, at, size), 0.5);
            a.paint(|p| sd_circle(p, at, size * 0.5), |_| gray(0.24));
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silhouettes_are_distinct_and_only_treads_move() {
        let mut outlines: Vec<Vec<bool>> = Vec::new();
        for model in MODELS {
            let [a, b] = [0, 1].map(|frame| paint(model, frame).rgba8());
            assert_ne!(a, b, "visible track animation");
            let mask = |bytes: &[u8]| bytes.as_chunks::<4>().0.iter().map(|p| p[3] > 127).collect::<Vec<_>>();
            let silhouette = mask(&a);
            assert_eq!(silhouette, mask(&b));
            for other in &outlines {
                let different = other.iter().zip(&silhouette).filter(|(x, y)| x != y).count();
                assert!(different > silhouette.len() / 20, "less than 5% of the sprite differs");
            }
            outlines.push(silhouette);
        }
    }
}
