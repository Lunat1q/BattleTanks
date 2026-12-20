//! Tank sprites, drawn in grey facing up and tinted per team/type by `Sprite::color`.

use super::canvas::*;
use crate::rules::EnemyKind;
use bevy::math::Vec2;
use bevy::prelude::Image;

pub const PPU: f32 = 8.0;

/// Shape parameters of one tank model (units, tank is 16x16).
#[derive(Clone, Copy)]
struct Look {
    hull: Vec2,
    tread_w: f32,
    turret: f32,
    barrel_len: f32,
    barrel_w: f32,
    twin: bool,
    plates: bool,
    nose: bool,
    /// Bright dots on the hull's back, one per star level, so the level reads at a glance on a TV.
    pips: u8,
    /// Floats on the treads (star level 4: drives over water).
    floats: bool,
}

const BASE: Look = Look {
    hull: Vec2::new(4.4, 6.0),
    tread_w: 3.2,
    turret: 3.1,
    barrel_len: 7.4,
    barrel_w: 0.85,
    twin: false,
    plates: false,
    nose: false,
    pips: 0,
    floats: false,
};

/// Level 3 without its pips: the app icon's tank.
const HEAVY: Look = Look { barrel_len: 8.0, barrel_w: 1.15, turret: 3.6, plates: true, hull: Vec2::new(4.7, 6.3), ..BASE };

fn player_look(level: u8) -> Look {
    match level {
        0 => Look { barrel_len: 6.0, barrel_w: 0.8, ..BASE },
        1 => Look { barrel_len: 8.0, barrel_w: 1.05, pips: 1, ..BASE },
        2 => Look { barrel_len: 8.0, barrel_w: 0.75, twin: true, turret: 3.3, pips: 2, ..BASE },
        3 => Look { pips: 3, ..HEAVY },
        _ => Look { pips: 4, floats: true, ..HEAVY },
    }
}

fn enemy_look(kind: EnemyKind) -> Look {
    match kind {
        EnemyKind::Basic => Look { hull: Vec2::new(4.0, 5.4), tread_w: 3.0, turret: 2.8, barrel_len: 6.6, barrel_w: 0.8, ..BASE },
        EnemyKind::Fast => {
            Look { hull: Vec2::new(3.5, 6.6), tread_w: 2.6, turret: 2.4, barrel_len: 7.2, barrel_w: 0.7, nose: true, ..BASE }
        }
        EnemyKind::Power => Look { hull: Vec2::new(4.6, 5.8), turret: 3.5, barrel_len: 8.0, barrel_w: 1.25, ..BASE },
        EnemyKind::Armor => {
            Look { hull: Vec2::new(5.0, 6.5), tread_w: 3.0, turret: 3.7, barrel_len: 7.0, barrel_w: 1.05, plates: true, ..BASE }
        }
    }
}

fn draw(l: Look, frame: u32) -> Image {
    paint(l, frame, PPU, 16.0).into_image()
}

/// Grey tank (16 units) centred on a `span`-unit canvas at `ppu` pixels per unit.
fn paint(l: Look, frame: u32, ppu: f32, span: f32) -> Canvas {
    let mut c = Canvas::new(span, span, ppu);
    let tw = l.tread_w;
    // Treads with moving links.
    for side in [-1.0f32, 1.0] {
        let center = Vec2::new(side * (8.0 - tw / 2.0 - 0.2), 0.0);
        let half = Vec2::new(tw / 2.0, 7.5);
        c.outlined(
            |p| sd_rbox(p, center, half, 1.0),
            0.35,
            |p| {
                let link = ((p.y + frame as f32 * 0.75) / 1.5).rem_euclid(1.0);
                let edge = ((p.x - center.x).abs() / (tw / 2.0)).powi(2);
                gray(if link < 0.35 { 0.16 } else { 0.34 } - edge * 0.08)
            },
        );
    }
    if l.floats {
        // Capsule floats over the treads' outer halves, banded, shorter than the treads so their ends still show.
        for side in [-1.0f32, 1.0] {
            let fc = Vec2::new(side * 6.75, 0.0);
            c.outlined(
                |p| sd_seg(p, fc - Vec2::Y * 4.6, fc + Vec2::Y * 4.6, 1.1),
                0.35,
                |p| {
                    let band = (p.y - fc.y + 0.5).rem_euclid(2.3) < 0.45;
                    let round = 1.0 - ((p.x - fc.x) / 1.1).powi(2);
                    gray(if band { 0.45 } else { 0.62 + 0.3 * round })
                },
            );
        }
    }
    // Hull.
    let hc = Vec2::new(0.0, -0.3);
    let hull = move |p: Vec2| {
        let body = sd_rbox(p, hc, l.hull, 1.2);
        if l.nose {
            let wedge = sd_poly(p, &[Vec2::new(-l.hull.x, 2.0), Vec2::new(0.0, l.hull.y + 1.2), Vec2::new(l.hull.x, 2.0)]);
            body.min(wedge)
        } else {
            body
        }
    };
    c.outlined(hull, 0.45, |p| {
        let t = (p - hc) / l.hull;
        let bevel = (-hull(p) / 1.0).clamp(0.0, 1.0); // 0 at edge -> 1 inside
        gray(0.62 + 0.16 * t.y - 0.08 * t.x + 0.12 * (1.0 - bevel) * (t.y - t.x).signum())
    });
    if l.pips == 0 {
        // Engine grille at the back.
        for k in 0..3 {
            let y = hc.y - l.hull.y + 1.0 + k as f32 * 0.8;
            c.paint(|p| sd_box(p, Vec2::new(0.0, y), Vec2::new(l.hull.x * 0.55, 0.18)), |_| gray(0.3));
        }
    }
    for k in 0..l.pips {
        let at = Vec2::new((k as f32 - (l.pips - 1) as f32 / 2.0) * 1.6, hc.y - l.hull.y + 1.05);
        c.outlined(|p| sd_circle(p, at, 0.55), 0.28, |_| gray(1.0));
    }
    if l.plates {
        for side in [-1.0f32, 1.0] {
            let pc = Vec2::new(side * (l.hull.x - 1.0), hc.y + 1.0);
            c.outlined(|p| sd_rbox(p, pc, Vec2::new(0.8, l.hull.y * 0.6), 0.4), 0.25, |p| gray(0.8 + 0.1 * (p.y - pc.y) / l.hull.y));
        }
    }
    // Barrel(s).
    let xs: &[f32] = if l.twin { &[-0.95, 0.95] } else { &[0.0] };
    for &x in xs {
        let (a, b) = (Vec2::new(x, 0.0), Vec2::new(x, l.barrel_len - 0.4));
        c.outlined(
            |p| sd_box(p, (a + b) / 2.0, Vec2::new(l.barrel_w / 2.0, (b.y - a.y) / 2.0)),
            0.3,
            |p| gray(0.55 + 0.25 * (1.0 - ((p.x - x) / (l.barrel_w / 2.0)).abs())),
        );
        c.outlined(|p| sd_box(p, Vec2::new(x, b.y - 0.4), Vec2::new(l.barrel_w / 2.0 + 0.25, 0.45)), 0.25, |_| gray(0.5));
    }
    // Turret with soft shadow and highlight.
    let tc = Vec2::new(0.0, -0.4);
    c.paint(|p| sd_circle(p, tc + Vec2::new(0.4, -0.5), l.turret + 0.3), |_| [0.0, 0.0, 0.0, 0.35]);
    c.outlined(
        |p| sd_circle(p, tc, l.turret),
        0.4,
        |p| {
            let h = 1.0 - (p.distance(tc + Vec2::new(-0.9, 0.9)) / (l.turret * 1.6)).clamp(0.0, 1.0);
            gray(0.6 + 0.38 * h * h)
        },
    );
    c.paint(|p| sd_circle(p, tc + Vec2::new(0.9, -0.9), l.turret * 0.3), |_| gray(0.42));
    c
}

/// `[level][frame]` player tank images.
pub fn players() -> Vec<[Image; 2]> {
    (0..=crate::rules::MAX_LEVEL).map(|lv| [draw(player_look(lv), 0), draw(player_look(lv), 1)]).collect()
}

/// `[kind][frame]` enemy tank images.
pub fn enemies() -> Vec<[Image; 2]> {
    EnemyKind::ALL.iter().map(|&k| [draw(enemy_look(k), 0), draw(enemy_look(k), 1)]).collect()
}

/// City Run mini-boss and boss: heavier models, painted finer because they're drawn 24 and 32 units wide.
const MINI: Look =
    Look { hull: Vec2::new(5.0, 6.5), tread_w: 3.2, turret: 3.8, barrel_len: 8.0, barrel_w: 0.8, twin: true, plates: true, ..BASE };
const BOSS: Look = Look {
    hull: Vec2::new(5.4, 6.8),
    tread_w: 2.6,
    turret: 4.3,
    barrel_len: 8.0,
    barrel_w: 0.9,
    twin: true,
    plates: true,
    nose: true,
    ..BASE
};

pub fn mini() -> [Image; 2] {
    [0, 1].map(|f| paint(MINI, f, 12.0, 16.0).into_image())
}

/// District silhouettes. All use the same footprint and gun origin in the simulation.
pub fn bosses() -> Vec<[Image; 2]> {
    let models: [Look; crate::rules::CITY_DISTRICTS] = [
        Look { twin: false, nose: false, barrel_w: 1.45, ..BOSS },
        Look { hull: Vec2::new(4.0, 6.7), turret: 3.2, plates: false, tread_w: 3.8, ..BOSS },
        Look { nose: false, floats: true, ..BOSS },
        Look { twin: false, barrel_w: 1.7, turret: 3.6, nose: true, tread_w: 3.6, ..BOSS },
        Look { turret: 3.3, tread_w: 4., barrel_w: 1.2, nose: false, ..BOSS },
        Look { twin: false, barrel_w: 1.35, floats: true, plates: false, ..BOSS },
        Look { hull: Vec2::new(4.2, 6.7), turret: 3.6, tread_w: 3.6, twin: false, nose: false, ..BOSS },
        Look { nose: true, plates: false, floats: true, turret: 3.7, ..BOSS },
        Look { turret: 4.8, barrel_w: 1.8, twin: false, nose: true, ..BOSS },
        BOSS,
    ];
    models.into_iter().map(|look| [0, 1].map(|f| paint(look, f, 16.0, 16.0).into_image())).collect()
}

/// Bastion gun: riveted armour plate with a domed gun, facing up like the tanks.
pub fn turret() -> Image {
    let mut c = Canvas::new(16.0, 16.0, PPU);
    c.outlined(|p| sd_rbox(p, Vec2::ZERO, Vec2::splat(7.3), 1.6), 0.45, |p| gray(0.52 + 0.1 * (p.y - p.x) / 8.0));
    c.outlined(|p| sd_rbox(p, Vec2::ZERO, Vec2::splat(5.3), 1.0), 0.3, |p| gray(0.36 + 0.08 * (p.x - p.y) / 6.0));
    for (x, y) in [(-5.9, -5.9), (5.9, -5.9), (-5.9, 5.9), (5.9, 5.9)] {
        c.paint(|p| sd_circle(p, Vec2::new(x, y), 0.65), |p| gray(0.6 + 0.2 * (y - p.y + p.x - x)));
    }
    c.outlined(|p| sd_box(p, Vec2::new(0.0, 4.2), Vec2::new(0.85, 3.6)), 0.3, |p| gray(0.5 + 0.3 * (1.0 - (p.x / 0.85).abs())));
    c.paint(|p| sd_circle(p, Vec2::new(0.4, -0.5), 3.8), |_| [0.0, 0.0, 0.0, 0.35]);
    c.outlined(
        |p| sd_circle(p, Vec2::ZERO, 3.5),
        0.4,
        |p| {
            let h = 1.0 - (p.distance(Vec2::new(-1.0, 1.0)) / 5.5).clamp(0.0, 1.0);
            gray(0.55 + 0.42 * h * h)
        },
    );
    c.into_image()
}

/// Heavy player tank model (star level 3 without pips), grey, for the app icon.
pub fn hero(ppu: f32, span: f32) -> Canvas {
    paint(HEAVY, 0, ppu, span)
}

/// An enemy model, grey, facing up, for store art.
#[cfg(test)]
pub fn enemy_art(kind: EnemyKind, ppu: f32, span: f32) -> Canvas {
    paint(enemy_look(kind), 0, ppu, span)
}
