//! Models for what a district boss brings along: its four-barrel sentry (grey, tinted like the tanks) and the parts
//! of its signature moves (`game::boss::special`, in full colour). All face up; sizes are field units.

use super::canvas::*;
use bevy::math::{Vec2, vec2 as v};
use bevy::prelude::{Handle, Image};

const RED: C = rgb(0.86, 0.20, 0.22);
const STEEL: C = rgb(0.56, 0.68, 0.78);
const DARK: C = rgb(0.20, 0.21, 0.26);
const AMBER: C = rgb(1.0, 0.72, 0.18);
const VENOM: C = rgb(0.52, 0.86, 0.12);

/// Sprites for the signature moves, drawn by `gfx::boss_moves`.
#[derive(Default)]
pub struct Moves {
    /// Jackal's hunter, two tread frames.
    pub hunter: [Handle<Image>; 2],
    /// Overlord's artillery tower and the dish turning on it.
    pub tower: Handle<Image>,
    pub dish: Handle<Image>,
    /// Twin Fang's guns: burst, heavy.
    pub guns: [Handle<Image>; 2],
    /// One of Goliath's armour plates.
    pub armour: Handle<Image>,
    /// Dredger's plough blade.
    pub blade: Handle<Image>,
    /// Manta's mortar bomb.
    pub bomb: Handle<Image>,
    /// Viper's venom and the core that feeds it.
    pub venom: Handle<Image>,
    pub core: Handle<Image>,
    /// Overlord's reactor, open after its last cross.
    pub reactor: Handle<Image>,
    /// One hit left on a part (white, tinted).
    pub lamp: Handle<Image>,
}

impl Moves {
    pub fn new(add: &mut impl FnMut(Image) -> Handle<Image>) -> Self {
        let mut add = |c: Canvas| add(c.into_image());
        Moves {
            hunter: [0, 1].map(|f| add(hunter(f))),
            tower: add(tower()),
            dish: add(dish()),
            guns: [false, true].map(|heavy| add(gun(heavy))),
            armour: add(armour()),
            blade: add(blade()),
            bomb: add(bomb()),
            venom: add(venom()),
            core: add(core()),
            reactor: add(reactor()),
            lamp: add(lamp()),
        }
    }
}

/// `c` lit from the top left across a part `size` wide at `at`.
fn lit(c: C, at: Vec2, size: f32) -> impl Fn(Vec2) -> C {
    move |p| {
        let d = (p - at) / size;
        shade(c, (1.0 + 0.45 * (d.y - d.x)).clamp(0.55, 1.45))
    }
}

fn dome(c: &mut Canvas, at: Vec2, r: f32, color: C) {
    c.paint(|p| sd_circle(p, at + v(0.3, -0.4), r + 0.3), |_| [0.0, 0.0, 0.0, 0.35]);
    c.outlined(
        |p| sd_circle(p, at, r),
        0.35,
        |p| {
            let h = 1.0 - (p.distance(at + v(-0.3, 0.3) * r) / (r * 1.5)).clamp(0.0, 1.0);
            shade(color, 0.7 + 0.7 * h * h)
        },
    );
}

/// Diagonal hazard stripes.
fn hazard(p: Vec2) -> C {
    if (p.x + p.y).rem_euclid(2.4) < 1.2 { AMBER } else { DARK }
}

/// City Run sentry: a bolted plate and a dome with a barrel each way, for its four-way volley.
pub fn sentry() -> Canvas {
    let mut c = Canvas::new(16.0, 16.0, 8.0);
    // An octagon, so it doesn't pass for a bastion turret's square plate.
    let plate = |p: Vec2| sd_box(p, Vec2::ZERO, Vec2::splat(5.4)).max((p.x.abs() + p.y.abs() - 7.8) * std::f32::consts::FRAC_1_SQRT_2);
    c.outlined(plate, 0.4, |p| gray(0.5 + 0.1 * (p.y - p.x) / 8.0));
    c.outlined(|p| plate(p) + 1.3, 0.25, |p| gray(0.32 + 0.08 * (p.x - p.y) / 6.0));
    for (x, y) in [(-3.4, -3.4), (3.4, -3.4), (-3.4, 3.4), (3.4, 3.4)] {
        c.paint(|p| sd_circle(p, v(x, y), 0.5), |p| gray(0.7 + 0.2 * (p.y - y - p.x + x)));
    }
    // Fold all four ways onto one barrel pointing up.
    let fold = |p: Vec2| if p.y.abs() > p.x.abs() { v(p.x, p.y.abs()) } else { v(p.y, p.x.abs()) };
    c.outlined(|p| sd_box(fold(p), v(0.0, 4.9), v(0.95, 2.6)), 0.3, |p| gray(0.7 + 0.3 * (1.0 - (fold(p).x / 0.95).abs())));
    c.outlined(|p| sd_box(fold(p), v(0.0, 7.1), v(1.4, 0.6)), 0.3, |_| gray(0.9));
    c.paint(|p| sd_circle(p, v(0.4, -0.5), 3.0), |_| [0.0, 0.0, 0.0, 0.35]);
    c.outlined(
        |p| sd_circle(p, Vec2::ZERO, 2.7),
        0.4,
        |p| {
            let h = 1.0 - (p.distance(v(-0.9, 0.9)) / 5.0).clamp(0.0, 1.0);
            gray(0.55 + 0.42 * h * h)
        },
    );
    c.paint(|p| sd_circle(p, Vec2::ZERO, 1.1), |_| gray(0.3));
    c
}

/// A tracked bomb: contact horns in front, hazard stripes, the charge on its back.
fn hunter(frame: u32) -> Canvas {
    let mut c = Canvas::new(16.0, 16.0, 10.0);
    for x in [-1.9, 1.9] {
        c.outlined(|p| sd_seg(p, v(x, 5.0), v(x * 1.35, 7.0), 0.4), 0.25, |_| STEEL);
        c.outlined(|p| sd_circle(p, v(x * 1.35, 7.0), 0.65), 0.2, |_| AMBER);
    }
    c.outlined(
        |p| sd_rbox(v(p.x.abs(), p.y), v(5.3, -0.4), v(1.6, 6.2), 0.8),
        0.3,
        |p| gray(if (p.y + frame as f32 * 0.8).rem_euclid(1.6) < 0.5 { 0.14 } else { 0.38 }),
    );
    let hull = [v(-4.2, -5.8), v(-4.2, 3.0), v(-2.4, 5.4), v(2.4, 5.4), v(4.2, 3.0), v(4.2, -5.8)];
    c.outlined(|p| sd_poly(p, &hull), 0.35, lit(RED, Vec2::ZERO, 11.0));
    c.paint(|p| sd_poly(p, &hull).max(3.1 - p.y) + 0.2, hazard);
    dome(&mut c, v(0.0, -1.3), 3.3, DARK);
    c.paint(|p| (sd_circle(p, v(0.0, -1.3), 2.5)).abs() - 0.22, |_| shade(RED, 1.1));
    c.outlined(
        |p| sd_circle(p, v(0.0, -1.3), 1.1),
        0.25,
        |p| mix(rgb(1.0, 0.95, 0.7), rgb(1.0, 0.35, 0.1), p.distance(v(-0.3, -1.0)) / 1.3),
    );
    c
}

/// The post Overlord calls artillery from: four braced feet and a round deck for the dish.
fn tower() -> Canvas {
    let mut c = Canvas::new(16.0, 16.0, 10.0);
    c.outlined(|p| sd_seg(p.abs(), Vec2::ZERO, v(5.9, 5.9), 0.9), 0.3, |p| shade(STEEL, 0.75 + 0.03 * (p.y - p.x)));
    for (x, y) in [(-5.9, -5.9), (5.9, -5.9), (-5.9, 5.9), (5.9, 5.9)] {
        c.outlined(|p| sd_rbox(p, v(x, y), v(1.6, 1.6), 0.5), 0.3, lit(DARK, v(x, y), 3.0));
        c.paint(|p| sd_circle(p, v(x, y), 0.55), |_| STEEL);
    }
    c.outlined(|p| sd_circle(p, Vec2::ZERO, 5.5), 0.35, lit(RED, Vec2::ZERO, 11.0));
    c.paint(
        |p| (p.length() - 4.6).abs() - 0.45,
        |p| if (p.to_angle() * 8.0 / std::f32::consts::PI).rem_euclid(2.0) < 1.0 { AMBER } else { DARK },
    );
    dome(&mut c, Vec2::ZERO, 3.6, DARK);
    c
}

fn dish() -> Canvas {
    let mut c = Canvas::new(12.0, 12.0, 10.0);
    c.outlined(|p| sd_seg(p, Vec2::ZERO, v(0.0, 3.9), 0.35), 0.25, |_| STEEL);
    c.outlined(|p| sd_circle(p, v(0.0, 4.1), 0.75), 0.25, |_| AMBER);
    // A slice of a ring, hollow side to the horn.
    let bowl = |p: Vec2| ((p - v(0.0, 4.6)).length() - 5.6).abs().max(p.y - 1.2) - 0.75;
    c.outlined(bowl, 0.3, |p| shade(STEEL, if p.x.rem_euclid(1.5) < 0.3 { 0.7 } else { 1.25 }));
    c.outlined(|p| sd_circle(p, v(0.0, -0.9), 1.2), 0.25, |_| DARK);
    c
}

/// A gun pod on Twin Fang's flank. Its muzzle sits 5 units in front of the middle, where the shells leave.
fn gun(heavy: bool) -> Canvas {
    let mut c = Canvas::new(10.0, 20.0, 10.0);
    let w = if heavy { 1.75 } else { 0.95 };
    c.outlined(|p| sd_box(p, v(0.0, 3.0), v(w, 5.0)), 0.3, |p| shade(STEEL, 0.6 + 0.7 * (1.0 - (p.x / w).abs())));
    if heavy {
        c.outlined(|p| sd_rbox(p, v(0.0, 7.5), v(2.6, 1.3), 0.4), 0.3, lit(STEEL, v(0.0, 7.5), 5.0));
        c.paint(|p| sd_box(p, v(0.0, 7.5), v(2.6, 0.3)), |_| DARK);
    } else {
        for y in [2.4, 4.2, 6.0] {
            c.paint(|p| sd_box(p, v(0.0, y), v(w + 0.35, 0.3)), |_| DARK);
        }
        c.outlined(|p| sd_box(p, v(0.0, 7.9), v(1.35, 0.6)), 0.25, |_| STEEL);
    }
    let house = [v(-3.6, -8.6), v(-3.6, -1.6), v(-2.2, 0.4), v(2.2, 0.4), v(3.6, -1.6), v(3.6, -8.6)];
    c.outlined(|p| sd_poly(p, &house), 0.35, lit(RED, v(0.0, -4.0), 9.0));
    c.outlined(|p| sd_rbox(p, v(0.0, -4.9), v(1.5, 3.2), 0.5), 0.2, |_| DARK);
    c
}

/// Bolted slab, outer face up: bevelled ends, joints between its five segments.
fn armour() -> Canvas {
    let mut c = Canvas::new(35.0, 8.0, 10.0);
    let slab = [v(-16.6, -2.6), v(-14.2, 2.8), v(14.2, 2.8), v(16.6, -2.6)];
    c.outlined(
        |p| sd_poly(p, &slab),
        0.4,
        |p| {
            let joint = (p.x + 2.8).rem_euclid(5.6);
            let k = if !(0.3..5.3).contains(&joint) { 0.45 } else { 1.0 - 0.05 * (joint - 2.8) };
            shade(STEEL, k * if p.y > 1.7 { 1.4 } else { 0.95 })
        },
    );
    for x in [-14.0, 14.0] {
        c.paint(|p| sd_circle(p, v(x, -0.9), 0.6), |_| shade(STEEL, 0.5));
    }
    c
}

/// Plough blade: hazard-striped mouldboard, cutting teeth in front.
fn blade() -> Canvas {
    let mut c = Canvas::new(54.0, 13.0, 8.0);
    for i in -4..=4 {
        let x = i as f32 * 5.8;
        let tooth = [v(x - 2.3, 0.5), v(x, 5.6), v(x + 2.3, 0.5)];
        c.outlined(|p| sd_poly(p, &tooth), 0.35, |p| shade(STEEL, if p.x < x { 1.45 } else { 0.85 }));
    }
    let board = [v(-26.0, -5.0), v(-26.0, 2.2), v(-24.0, 1.4), v(24.0, 1.4), v(26.0, 2.2), v(26.0, -5.0)];
    c.outlined(|p| sd_poly(p, &board), 0.4, |p| shade(STEEL, if p.y > 0.4 { 1.4 } else { 0.8 }));
    c.paint(|p| sd_box(p, v(0.0, -2.3), v(24.5, 1.4)), |p| hazard(p * 0.6));
    c
}

/// Finned mortar bomb.
fn bomb() -> Canvas {
    let mut c = Canvas::new(8.0, 10.0, 12.0);
    c.outlined(|p| sd_poly(v(p.x.abs(), p.y), &[v(0.0, -1.5), v(2.3, -4.3), v(0.0, -3.4)]), 0.25, |_| STEEL);
    let body = |p: Vec2| sd_circle(p * v(1.0, 0.8), v(0.0, 0.6), 2.5);
    c.outlined(body, 0.35, lit(gray(0.36), v(0.0, 0.8), 6.0));
    c.paint(|p| body(p).max((p.y - 0.4).abs() - 0.55), |_| AMBER);
    c
}

/// Bubbling puddle filling the square that hurts.
fn venom() -> Canvas {
    let mut c = Canvas::new(36.0, 36.0, 6.0);
    let edge = |p: Vec2| sd_rbox(p, Vec2::ZERO, Vec2::splat(16.6), 8.0) + 2.4 * (noise(p * 0.22, 5, 64) - 0.3);
    c.paint(edge, |p| {
        let rim = (1.0 + edge(p) / 2.0).clamp(0.0, 1.0);
        alpha(shade(VENOM, 0.75 + 0.5 * noise(p * 0.3, 9, 64) - 0.35 * rim), 0.72 + 0.28 * rim)
    });
    for (x, y, r) in
        [(-9.5, 8.0, 2.1), (10.0, 9.5, 1.5), (11.0, -5.5, 2.4), (-7.5, -10.5, 1.7), (2.5, 12.0, 1.2), (-12.5, -1.5, 1.3), (4.0, -12.0, 1.4)]
    {
        c.paint(|p| (sd_circle(p, v(x, y), r)).abs() - 0.3, |_| shade(VENOM, 0.45));
        c.paint(|p| sd_circle(p, v(x - r * 0.3, y + r * 0.3), r * 0.3), |_| rgb(0.93, 1.0, 0.75));
    }
    c
}

/// The canister in the middle of a puddle: steel collar, a viper's eye (white glass, tinted by the sprite).
fn core() -> Canvas {
    let mut c = Canvas::new(13.0, 13.0, 10.0);
    c.outlined(|p| sd_poly(p, &star(Vec2::ZERO, 6.0, 4.9, 8)), 0.3, lit(gray(0.4), Vec2::ZERO, 11.0));
    c.outlined(|p| sd_circle(p, Vec2::ZERO, 3.6), 0.35, |p| gray(1.0 - 0.09 * p.distance(v(-0.8, 0.8))));
    // Slit pupil: the overlap of two circles.
    c.paint(|p| sd_circle(v(p.x.abs(), p.y), v(-3.3, 0.0), 4.2), |_| DARK);
    c
}

/// Overlord's hatch swung open in four leaves, the reactor glowing inside.
fn reactor() -> Canvas {
    let mut c = Canvas::new(20.0, 20.0, 8.0);
    let fold = |p: Vec2| if p.y.abs() > p.x.abs() { v(p.x, p.y.abs()) } else { v(p.y, p.x.abs()) };
    let leaf = [v(-3.6, 5.0), v(-2.4, 8.8), v(2.4, 8.8), v(3.6, 5.0)];
    c.outlined(|p| sd_poly(fold(p), &leaf), 0.35, |p| if fold(p).y > 7.6 { AMBER } else { shade(STEEL, 0.9 + 0.03 * (p.y - p.x)) });
    c.outlined(|p| sd_circle(p, Vec2::ZERO, 5.6), 0.4, |_| DARK);
    c.paint(
        |p| sd_circle(p, Vec2::ZERO, 4.7),
        |p| {
            let r = p.length() / 4.7;
            mix(rgb(1.0, 1.0, 0.92), rgb(1.0, 0.45, 0.08), r * r)
        },
    );
    for k in 0..3 {
        let d = Vec2::from_angle(k as f32 * std::f32::consts::PI / 3.0);
        c.paint(|p| sd_seg(p, d * -5.2, d * 5.2, 0.28).max(2.0 - p.length()), |_| DARK);
    }
    c
}

fn lamp() -> Canvas {
    let mut c = Canvas::new(3.0, 3.0, 12.0);
    c.outlined(|p| sd_circle(p, Vec2::ZERO, 0.95), 0.3, |p| gray(1.0 - 0.3 * p.distance(v(-0.3, 0.3))));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opaque pixels of a square sprite, by row.
    fn solid(c: &Canvas) -> Vec<bool> {
        c.rgba8().as_chunks::<4>().0.iter().map(|p| p[3] > 127).collect()
    }

    #[test]
    fn a_sentry_has_a_barrel_for_each_way_it_shoots() {
        let c = sentry();
        let n = c.size().0 as usize;
        let s = solid(&c);
        assert!((0..n * n).all(|i| s[i] == s[(n - 1 - i % n) * n + i / n]), "looks the same after a quarter turn");
        let rim = (0..n).filter(|&x| s[4 * n + x]).count();
        assert!((8..n / 3).contains(&rim), "only a barrel reaches the edge, {rim} px");
    }

    #[test]
    fn hunters_drive_on_moving_treads() {
        let [a, b] = [0, 1].map(hunter);
        assert_ne!(a.rgba8(), b.rgba8());
        assert_eq!(solid(&a), solid(&b));
    }
}
