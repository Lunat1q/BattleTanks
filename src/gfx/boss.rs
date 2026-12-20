//! Warnings use the same lanes as the shells. Red bands show a boss barrage and
//! amber chevrons show incoming edge fire. A red square pulses under an arriving
//! sentry. Bosses and mini-bosses carry an HP bar under them.

use super::z;
use crate::game::boss::{BAND, Beat, entry};
use crate::game::{Enemy, Screen, Session, Sim, Spawning, Tank, View};
use crate::geom::FIELD;
use crate::geom::SUB;
use crate::rules::{self, Rank};
use bevy::prelude::*;

#[derive(Component)]
struct Warn;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, warn.run_if(in_state(Screen::Stage)).after(Sim));
}

// ponytail: respawns its few sprites every frame; keep them alive per boss if it ever shows in a profile.
fn warn(
    mut commands: Commands,
    time: Res<Time>,
    view: Res<View>,
    session: Res<Session>,
    old: Query<Entity, With<Warn>>,
    enemies: Query<(&Transform, &Enemy, &Tank, Has<Spawning>)>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 14.0).sin();
    let mut sprite = |pos: Vec2, size: Vec2, color: Color, z: f32, angle: f32| {
        commands.spawn((
            Sprite { color, custom_size: Some(size), ..default() },
            Transform::from_translation(pos.extend(z)).with_rotation(Quat::from_rotation_z(angle)),
            Warn,
            DespawnOnExit(Screen::Stage),
        ));
    };
    for (tf, enemy, tank, spawning) in &enemies {
        let p = tf.translation.xy();
        if matches!(enemy.rank, Rank::Boss | Rank::Mini) && !spawning {
            // Over the trees so it reads in a forest; under the tank, where the map's top edge can't hide it.
            let (w, y) = (tank.size, p.y - tank.size / 2.0 - SUB);
            sprite(Vec2::new(p.x, y), Vec2::new(w + 2.0, SUB), Color::srgba(0.0, 0.0, 0.0, 0.75), z::TREES + 0.5, 0.);
            let fill = bar_width(enemy.hp, enemy.max_hp, w);
            let red = Color::srgb(1.0, 0.25, 0.2);
            sprite(Vec2::new(p.x - (w - fill) / 2.0, y), Vec2::new(fill, SUB - 2.0), red, z::TREES + 0.6, 0.);
        }
        let mut put = |pos: Vec2, size: Vec2, alpha: f32| sprite(pos, size, Color::srgba(1.0, 0.18, 0.12, alpha), z::TANK - 0.5, 0.);
        match enemy.rank {
            Rank::Boss => {
                if !spawning && let Some(s) = enemy.special.as_ref() {
                    signature(s, session.stage, p, &view, pulse, &mut sprite);
                }
                let kit = rules::boss_kit(session.stage);
                let attack = enemy.attack;
                let Some(volley) = attack.warning(kit, p) else { continue };
                let g = 1.0 - attack.remaining / rules::BOSS_CHARGE;
                let a = if attack.beat == Beat::Echo {
                    let remaining = attack.remaining / rules::BOSS_ECHO;
                    0.38 - 0.23 * (remaining * 2. * std::f32::consts::TAU).cos()
                } else {
                    (0.18 + 0.24 * g) * (0.7 + 0.3 * pulse)
                };
                for (heading, at) in volley.lanes() {
                    let origin = entry(heading, at, view.bottom);
                    let dir = heading.vec();
                    let size = if heading.is_vertical() { Vec2::new(BAND, FIELD) } else { Vec2::new(FIELD, BAND) };
                    let center = origin + dir * (FIELD / 2.);
                    if volley.artillery {
                        sprite(center, size, Color::srgba(1., 0.57, 0., 0.14 + 0.15 * g), z::TANK - 0.45, 0.);
                        for i in 0..8 {
                            let tip = origin + dir * (9. + 25. * i as f32 + (g * 3.).fract() * 14.);
                            for sign in [-1., 1.] {
                                let offset = (dir.perp() * sign - dir) * 3.;
                                sprite(
                                    tip + offset,
                                    Vec2::new(9., 1.8),
                                    Color::srgba(1., 0.8, 0.16, 0.85),
                                    z::TANK - 0.2,
                                    offset.to_angle(),
                                );
                            }
                        }
                    } else {
                        sprite(center, size, Color::srgba(1.0, 0.18, 0.12, a), z::TANK - 0.5, 0.);
                    }
                }
            }
            Rank::Sentry if spawning => put(p, Vec2::splat(18.0), 0.25 + 0.4 * pulse),
            _ => {}
        }
    }
}

// The indicators use the simulation's frozen positions and clocks, including during freeze and LAN resync.
fn signature(
    s: &crate::game::boss::special::Special,
    d: usize,
    p: Vec2,
    view: &View,
    pulse: f32,
    draw: &mut impl FnMut(Vec2, Vec2, Color, f32, f32),
) {
    use crate::game::boss::special::{DROPS, Move::*, blade, side};
    let amber = Color::srgb(1., 0.72, 0.18);
    let white = Color::srgb(1., 0.95, 0.74);
    let red = Color::srgb(1., 0.18, 0.06);
    let dark = Color::srgb(0.22, 0.08, 0.09);
    let steel = Color::srgb(0.48, 0.63, 0.74);
    let tint = Color::srgba(1., 0.24, 0.05, 0.15 + 0.15 * pulse);
    let top = z::TREES + 0.1;
    let low = z::TANK - 0.3;
    let forward = s.dir.vec();
    let across = side(s.dir);
    if d == 9 {
        for (i, v) in [forward, across, -across].into_iter().enumerate() {
            let hp = s.plates[i];
            if hp == 0 {
                continue;
            }
            let at = p + v * 16.;
            draw(at, Vec2::new(5., 32.), dark, top, v.to_angle());
            draw(at, Vec2::new(4., 30.), steel, top + 0.01, v.to_angle());
            for j in 0..hp {
                draw(at + v.perp() * (j as f32 * 5.5 - 11.), Vec2::new(3., 4.), white, top + 0.02, v.to_angle())
            }
        }
    }
    let Some((kind, t)) = s.current(d) else { return };
    let lane = |draw: &mut dyn FnMut(Vec2, Vec2, Color, f32, f32), start: Vec2, dir: Vec2, len: f32, width: f32| {
        let at = start + dir * (len / 2.);
        draw(at, Vec2::new(len, width), tint, low, dir.to_angle());
        for sign in [-1., 1.] {
            draw(at + dir.perp() * sign * width * 0.5, Vec2::new(len, 1.), amber, top, dir.to_angle())
        }
    };
    let square = |draw: &mut dyn FnMut(Vec2, Vec2, Color, f32, f32), at: Vec2, w: f32| {
        draw(at, Vec2::splat(w), tint, low, 0.);
        for v in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            draw(at + v * w * 0.5, Vec2::new(1., w), amber, top, v.to_angle())
        }
    };
    match kind {
        Slam if t <= 102 => {
            square(draw, p, 128.);
            let w = if t < 72 { 32. + 96. * t as f32 / 72. } else { 32. + (t - 72) as f32 * 3.2 };
            square(draw, p, w);
        }
        Hunters | Towers => {
            for (i, u) in s.parts[..2].iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                if kind == Towers {
                    if i == 0 {
                        lane(draw, Vec2::new(s.aim.x, view.top()), Vec2::NEG_Y, FIELD, 24.)
                    } else {
                        lane(draw, Vec2::new(0., s.aim.y), Vec2::X, FIELD, 24.)
                    }
                } else if u.fuse > 0 {
                    square(draw, u.pos, 44.)
                }
                draw(u.pos, Vec2::splat(14.), dark, top, 0.);
                draw(u.pos, Vec2::splat(10.), red, top + 0.02, 0.);
                for x in [-6., 6.] {
                    draw(u.pos + Vec2::X * x, Vec2::new(3., 14.), steel, top + 0.03, 0.)
                }
                if kind == Towers {
                    draw(u.pos, Vec2::splat(8.), white, top + 0.04, t as f32 * 0.06);
                    for n in 0..u.hp {
                        draw(u.pos + Vec2::new(-3. + 6. * n as f32, -6.), Vec2::new(4., 2.), amber, top + 0.05, 0.)
                    }
                } else {
                    draw(u.pos, Vec2::splat(5. + pulse * 2.), if u.fuse > 0 { white } else { dark }, top + 0.04, 0.);
                }
            }
        }
        Mortar => {
            for (i, start) in [0, 78].into_iter().enumerate() {
                if !(start..start + 90).contains(&t) {
                    continue;
                }
                let at = s.parts[i].pos;
                square(draw, at, 32.);
                for v in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                    draw(at + v * (14. - (t - start) as f32 * 0.12), Vec2::new(5., 1.5), white, top, v.to_angle());
                }
                if t >= start + 36 {
                    let f = (t - start - 36) as f32 / 54.;
                    let ground = (p + forward * 16.).lerp(at, f);
                    let pos = ground + Vec2::Y * (f * std::f32::consts::PI).sin() * 24.;
                    draw(ground, Vec2::splat(6.), Color::srgba(0., 0., 0., 0.52), low, 0.);
                    draw(pos, Vec2::splat(6.), dark, top + 0.1, f * 6.);
                    draw(pos, Vec2::splat(4.), amber, top + 0.2, f * 6.);
                }
            }
        }
        Rush if t < 72 => {
            lane(draw, p + forward * 16., forward, 96., 32.);
            for sign in [-1., 1.] {
                let exhaust = p + across * sign * 10. - forward * 18.;
                draw(exhaust, Vec2::new(4. + pulse * 6., 4.), amber, low, forward.to_angle());
                for n in 0..5 {
                    let tip = p + forward * (24. + n as f32 * 18. + (t % 12) as f32);
                    draw(tip + across * sign * 3., Vec2::new(9., 1.6), white, top, (forward - across * sign).to_angle())
                }
            }
        }
        Rush if s.stopped => {
            for i in 0..3 {
                let v = Vec2::from_angle(i as f32 * 2.094 + t as f32 * 0.08);
                draw(p + v * 18., Vec2::splat(3.), amber, top, v.to_angle())
            }
        }
        Guns if t < 168 => {
            for (i, u) in s.parts[..2].iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                if i == usize::from(t >= 84) && t % 84 < 53 {
                    lane(draw, u.pos, forward, FIELD, if i == 0 { 6. } else { 12. })
                }
                draw(u.pos - forward * 5., Vec2::new(17., 6.), dark, top, forward.to_angle());
                draw(u.pos - forward * 4., Vec2::new(15., 4.), red, top + 0.02, forward.to_angle());
                for n in 0..u.hp {
                    draw(u.pos - forward * (5. + n as f32 * 4.), Vec2::splat(2.), white, top + 0.04, 0.);
                }
            }
        }
        Plough if s.parts[0].hp > 0 => {
            let at = s.parts[0].pos;
            if t < 66 {
                lane(draw, at, forward, FIELD, 52.)
            }
            draw(at, blade(at, s.dir).size(), dark, top, 0.);
            draw(at, blade(at, s.dir).size() - Vec2::splat(2.), steel, top + 0.02, 0.);
            for n in -3..=3 {
                draw(at + across * (n as f32 * 7.), Vec2::new(9., 2.), amber, top + 0.04, (forward + across).to_angle())
            }
        }
        Rail if t < 103 => {
            let start = p + s.aim * 16.;
            let angle = s.aim.to_angle();
            let mid = start + s.aim * s.distance * 0.5;
            draw(mid, Vec2::new(s.distance, 8.), tint, low, angle);
            if t < 54 {
                for i in 0..(s.distance / 7.).ceil() as usize {
                    let from = i as f32 * 7.;
                    let len = (s.distance - from).min(4.);
                    draw(start + s.aim * (from + len * 0.5), Vec2::new(len, 1.5), amber, top, angle)
                }
            } else {
                let fired = t >= 93;
                draw(mid, Vec2::new(s.distance, if fired { 6. } else { 1.5 }), if fired { white } else { red }, top, angle);
            }
            draw(start, Vec2::splat(3.), white, top + 0.1, angle)
        }
        Trail => {
            if t < 24 {
                for n in 0..8 {
                    draw(p + forward * (20. + n as f32 * 15.), Vec2::new(7., 2.), Color::srgb(0.69, 1., 0.1), low, forward.to_angle())
                }
            }
            for (i, u) in s.parts.iter().enumerate() {
                if u.hp == 0 {
                    continue;
                }
                let armed = t >= DROPS[i] + 48;
                draw(u.pos, Vec2::splat(36.), Color::srgba(0.57, 1., 0., if armed { 0.38 } else { 0.13 }), low, 0.);
                draw(u.pos, Vec2::splat(12.), dark, low + 0.05, 0.);
                draw(u.pos, Vec2::splat(8.), if armed { Color::srgb(0.69, 1., 0.1) } else { amber }, low + 0.08, 0.);
                draw(u.pos, Vec2::new(2., 5.), dark, low + 0.1, 0.)
            }
        }
        Crown if t <= 102 => {
            lane(draw, Vec2::new(0., p.y), Vec2::X, FIELD, 24.);
            lane(draw, Vec2::new(p.x, view.bottom), Vec2::Y, FIELD, 24.);
        }
        Crown => {
            draw(p, Vec2::splat(12. + pulse * 2.), amber, top, 0.);
            draw(p, Vec2::splat(8.), white, top + 0.1, 0.785);
        }
        _ => (),
    }
}

/// Filled width of an HP bar `width` wide: never less than one unit while the tank lives, so the last hit shows.
fn bar_width(hp: u32, max_hp: u32, width: f32) -> f32 {
    if hp == 0 { 0.0 } else { (width * hp as f32 / max_hp.max(1) as f32).max(1.0) }
}

#[cfg(test)]
mod tests {
    use super::bar_width;

    #[test]
    fn hp_bar_shrinks_with_the_hp_and_keeps_a_sliver() {
        assert_eq!(bar_width(50, 50, 32.0), 32.0);
        assert_eq!(bar_width(25, 50, 32.0), 16.0);
        assert_eq!(bar_width(1, 500, 32.0), 1.0);
        assert_eq!(bar_width(0, 50, 32.0), 0.0);
    }
}
