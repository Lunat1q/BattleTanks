//! What a boss's signature move shows (`game::boss::special`): its models (`art_moves`) and warnings. Everything
//! reads the simulation's frozen positions and clocks, so it stays right during a freeze and after a LAN resync.

use super::boss::Warn;
use super::{Gfx, z};
use crate::game::boss::special::{DROPS, Move::*, Special, blade, facing, side};
use crate::game::{Screen, View};
use crate::geom::{Dir, FIELD};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

const AMBER: Color = Color::srgb(1., 0.72, 0.18);
const WHITE: Color = Color::srgb(1., 0.95, 0.74);
const RED: Color = Color::srgb(1., 0.18, 0.06);
const VENOM: Color = Color::srgb(0.69, 1., 0.1);
const SHADOW: Color = Color::srgba(0., 0., 0., 0.55);
/// Models over the trees, floor marks under the tanks.
const TOP: f32 = z::TREES + 0.1;
const LOW: f32 = z::TANK - 0.3;

/// Spawns this frame's sprites.
pub struct Brush<'w, 's>(pub Commands<'w, 's>);

impl Brush<'_, '_> {
    fn put(&mut self, sprite: Sprite, pos: Vec2, z: f32, angle: f32) {
        let tf = Transform::from_translation(pos.extend(z)).with_rotation(Quat::from_rotation_z(angle));
        self.0.spawn((sprite, tf, Warn, DespawnOnExit(Screen::Stage)));
    }

    pub fn rect(&mut self, pos: Vec2, size: Vec2, color: Color, z: f32, angle: f32) {
        self.put(Sprite { color, custom_size: Some(size), ..default() }, pos, z, angle);
    }

    fn art(&mut self, image: &Handle<Image>, pos: Vec2, size: Vec2, color: Color, z: f32, angle: f32) {
        self.put(Sprite { image: image.clone(), color, custom_size: Some(size), ..default() }, pos, z, angle);
    }

    /// Lit lane of `width` from `start`.
    fn lane(&mut self, start: Vec2, dir: Vec2, len: f32, width: f32, tint: Color) {
        let at = start + dir * (len / 2.);
        self.rect(at, Vec2::new(len, width), tint, LOW, dir.to_angle());
        for sign in [-1., 1.] {
            self.rect(at + dir.perp() * sign * width * 0.5, Vec2::new(len, 1.), AMBER, TOP, dir.to_angle())
        }
    }

    /// Marked square that is about to be hit.
    fn square(&mut self, at: Vec2, w: f32, tint: Color) {
        self.rect(at, Vec2::splat(w), tint, LOW, 0.);
        for v in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            self.rect(at + v * w * 0.5, Vec2::new(1., w), AMBER, TOP, v.to_angle())
        }
    }
}

pub fn signature(s: &Special, d: usize, p: Vec2, view: &View, players: &[Vec2], pulse: f32, gfx: &Gfx, brush: &mut Brush) {
    let art = &gfx.moves;
    let tint = Color::srgba(1., 0.24, 0.05, 0.15 + 0.15 * pulse);
    let forward = s.dir.vec();
    let across = side(s.dir);
    let lamp = |brush: &mut Brush, at: Vec2, color: Color| brush.art(&art.lamp, at, Vec2::splat(3.), color, TOP + 0.05, 0.);
    if d == 9 {
        for (i, dir) in [s.dir, facing(across), facing(-across)].into_iter().enumerate() {
            let hp = s.plates[i];
            if hp == 0 {
                continue;
            }
            let at = p + dir.vec() * 16.;
            brush.art(&art.armour, at, Vec2::new(35., 8.), Color::WHITE, TOP, dir.angle());
            for j in 0..hp {
                lamp(brush, at + side(dir) * (j as f32 - (hp - 1) as f32 / 2.) * 5.6, AMBER)
            }
        }
    }
    let Some((kind, t)) = s.current(d) else { return };
    match kind {
        Slam if t <= 102 => {
            brush.square(p, 128., tint);
            let w = if t < 72 { 32. + 96. * t as f32 / 72. } else { 32. + (t - 72) as f32 * 3.2 };
            brush.square(p, w, tint);
        }
        Hunters | Towers => {
            for (i, u) in s.parts[..2].iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                brush.art(&gfx.dot, u.pos, Vec2::splat(20.), SHADOW, TOP - 0.01, 0.);
                if kind == Towers {
                    if i == 0 {
                        brush.lane(Vec2::new(s.aim.x, view.top()), Vec2::NEG_Y, FIELD, 24., tint)
                    } else {
                        brush.lane(Vec2::new(0., s.aim.y), Vec2::X, FIELD, 24., tint)
                    }
                    brush.art(&art.tower, u.pos, Vec2::splat(16.), Color::WHITE, TOP, 0.);
                    brush.art(&art.dish, u.pos, Vec2::splat(12.), Color::WHITE, TOP + 0.02, t as f32 * 0.06);
                    for n in 0..u.hp {
                        lamp(brush, u.pos + Vec2::new(-5.9 + 11.8 * n as f32, -5.9), AMBER)
                    }
                    continue;
                }
                // It drives at the nearest player (`Special::frame`), or towards the lit square once the fuse burns.
                let target = players.iter().copied().min_by(|a, b| a.distance_squared(u.pos).total_cmp(&b.distance_squared(u.pos)));
                let dir = target.map_or(Dir::Down, |q| facing(q - u.pos));
                let rolling = t >= 36 && u.fuse == 0;
                let frame = if rolling { t as usize / 3 % 2 } else { 0 };
                brush.art(&art.hunter[frame], u.pos, Vec2::splat(16.), Color::WHITE, TOP, dir.angle());
                if u.fuse > 0 {
                    brush.square(u.pos, 44., tint);
                    let glow = Color::srgba(1., 0.85, 0.5, pulse);
                    brush.art(&gfx.dot, u.pos, Vec2::splat(20.), glow, TOP + 0.02, 0.);
                }
            }
        }
        Mortar => {
            for (i, start) in [0, 78].into_iter().enumerate() {
                if !(start..start + 90).contains(&t) {
                    continue;
                }
                let at = s.parts[i].pos;
                brush.square(at, 32., tint);
                for v in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                    brush.rect(at + v * (14. - (t - start) as f32 * 0.12), Vec2::new(5., 1.5), WHITE, TOP, v.to_angle());
                }
                if t >= start + 36 {
                    let f = (t - start - 36) as f32 / 54.;
                    let from = p + forward * 16.;
                    let ground = from.lerp(at, f);
                    let height = (f * PI).sin();
                    // Nose along the arc it draws on the screen.
                    let heading = at - from + Vec2::Y * (f * PI).cos() * PI * 24.;
                    brush.art(&gfx.dot, ground, Vec2::splat(10.), SHADOW, LOW, 0.);
                    let size = Vec2::new(8., 10.) * (1. + 0.3 * height);
                    brush.art(&art.bomb, ground + Vec2::Y * height * 24., size, Color::WHITE, TOP + 0.1, heading.to_angle() - FRAC_PI_2);
                }
            }
        }
        Rush if t < 72 => {
            brush.lane(p + forward * 16., forward, 96., 32., tint);
            for sign in [-1., 1.] {
                let exhaust = p + across * sign * 10. - forward * 18.;
                brush.art(&gfx.dot, exhaust, Vec2::new(14. + pulse * 8., 9.), Color::srgb(1., 0.45, 0.1), TOP, forward.to_angle());
                brush.art(&gfx.dot, exhaust, Vec2::new(8. + pulse * 4., 5.), WHITE, TOP + 0.01, forward.to_angle());
                for n in 0..5 {
                    let tip = p + forward * (24. + n as f32 * 18. + (t % 12) as f32);
                    brush.rect(tip + across * sign * 3., Vec2::new(9., 1.6), WHITE, TOP, (forward - across * sign).to_angle())
                }
            }
        }
        // It ran into something: stars round its head.
        Rush if s.stopped => {
            for i in 0..4 {
                let v = Vec2::from_angle(i as f32 * FRAC_PI_2 + t as f32 * 0.08) * Vec2::new(15., 9.);
                // The far side of the ring looks smaller.
                let size = 8. - v.y * 0.15;
                brush.art(&gfx.gold_star, p + v, Vec2::splat(size), Color::WHITE, TOP - v.y * 0.001, 0.)
            }
        }
        Guns if t < 168 => {
            for (i, u) in s.parts[..2].iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                if i == usize::from(t >= 84) && t % 84 < 53 {
                    brush.lane(u.pos, forward, FIELD, if i == 0 { 6. } else { 12. }, tint)
                }
                brush.art(&art.guns[i], u.pos - forward * 5., Vec2::new(10., 20.), Color::WHITE, TOP + 0.02, s.dir.angle());
                for n in 0..u.hp {
                    lamp(brush, u.pos - forward * (7.8 + n as f32 * 2.1), AMBER)
                }
            }
        }
        Plough if s.parts[0].hp > 0 => {
            let part = s.parts[0];
            if t < 66 {
                brush.lane(part.pos, forward, FIELD, 52., tint)
            }
            debug_assert_eq!(blade(part.pos, Dir::Up).size(), Vec2::new(52., 10.), "the model covers what cuts");
            brush.art(&art.blade, part.pos, Vec2::new(54., 13.), Color::WHITE, TOP, s.dir.angle());
            for n in 0..part.hp {
                lamp(brush, part.pos + across * (n as f32 * 44. - 22.) - forward * 1.8, RED)
            }
        }
        Rail if t < 103 => {
            let start = p + s.aim * 16.;
            let angle = s.aim.to_angle();
            let mid = start + s.aim * s.distance * 0.5;
            brush.rect(mid, Vec2::new(s.distance, 8.), tint, LOW, angle);
            if t < 54 {
                for i in 0..(s.distance / 7.).ceil() as usize {
                    let from = i as f32 * 7.;
                    let len = (s.distance - from).min(4.);
                    brush.rect(start + s.aim * (from + len * 0.5), Vec2::new(len, 1.5), AMBER, TOP, angle)
                }
            } else {
                let fired = t >= 93;
                let (width, color) = if fired { (6., WHITE) } else { (1.5, RED) };
                brush.rect(mid, Vec2::new(s.distance, width), color, TOP, angle);
            }
            // The muzzle glows as it charges.
            brush.art(&gfx.dot, start, Vec2::splat(6. + t.min(93) as f32 * 0.13), WHITE, TOP + 0.1, angle)
        }
        Trail => {
            if t < 24 {
                for n in 0..8 {
                    brush.rect(p + forward * (20. + n as f32 * 15.), Vec2::new(7., 2.), VENOM, LOW, forward.to_angle())
                }
            }
            for (i, u) in s.parts.iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                let armed = t >= DROPS[i] + 48;
                // Each puddle turned its own way, and one shape doesn't repeat along the trail.
                let turn = i as f32 * FRAC_PI_2;
                brush.art(&art.venom, u.pos, Vec2::splat(36.), Color::WHITE.with_alpha(if armed { 0.85 } else { 0.3 }), LOW, turn);
                let eye = if armed { Color::srgb(0.8, 1., 0.35) } else { AMBER };
                brush.art(&art.core, u.pos, Vec2::splat(13.), eye, LOW + 0.05, 0.);
            }
        }
        Crown if t <= 102 => {
            brush.lane(Vec2::new(0., p.y), Vec2::X, FIELD, 24., tint);
            brush.lane(Vec2::new(p.x, view.bottom), Vec2::Y, FIELD, 24., tint);
        }
        // Its reactor lies open: double damage.
        Crown => {
            brush.art(&gfx.dot, p, Vec2::splat(30. + pulse * 8.), Color::srgba(1., 0.6, 0.15, 0.8), TOP, 0.);
            brush.art(&art.reactor, p, Vec2::splat(20.), Color::WHITE, TOP + 0.1, s.dir.angle());
        }
        _ => (),
    }
}
