//! Warnings use the same lanes as the shells. Red bands show a boss barrage and
//! amber chevrons show incoming edge fire. A red square pulses under an arriving
//! sentry. Bosses and mini-bosses carry an HP bar under them.

use super::boss_moves::{Brush, signature};
use super::{Gfx, z};
use crate::game::boss::{BAND, Beat, entry};
use crate::game::{Enemy, Screen, Session, Sim, Spawning, Tank, Team, View};
use crate::geom::FIELD;
use crate::geom::SUB;
use crate::rules::{self, Rank};
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct Warn;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, warn.run_if(in_state(Screen::Stage)).after(Sim));
}

// ponytail: respawns its few sprites every frame; keep them alive per boss if it ever shows in a profile.
fn warn(
    mut commands: Commands,
    time: Res<Time>,
    gfx: Res<Gfx>,
    view: Res<View>,
    session: Res<Session>,
    old: Query<Entity, With<Warn>>,
    enemies: Query<(&Transform, &Enemy, &Tank, Has<Spawning>)>,
    tanks: Query<(&Transform, &Tank), Without<Spawning>>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 14.0).sin();
    let players: Vec<Vec2> = tanks.iter().filter(|(_, t)| matches!(t.team, Team::Player(_))).map(|(tf, _)| tf.translation.xy()).collect();
    let mut brush = Brush(commands);
    for (tf, enemy, tank, spawning) in &enemies {
        let p = tf.translation.xy();
        if matches!(enemy.rank, Rank::Boss | Rank::Mini) && !spawning {
            // Over the trees so it reads in a forest; under the tank, where the map's top edge can't hide it.
            let (w, y) = (tank.size, p.y - tank.size / 2.0 - SUB);
            brush.rect(Vec2::new(p.x, y), Vec2::new(w + 2.0, SUB), Color::srgba(0.0, 0.0, 0.0, 0.75), z::TREES + 0.5, 0.);
            let fill = bar_width(enemy.hp, enemy.max_hp, w);
            let red = Color::srgb(1.0, 0.25, 0.2);
            brush.rect(Vec2::new(p.x - (w - fill) / 2.0, y), Vec2::new(fill, SUB - 2.0), red, z::TREES + 0.6, 0.);
        }
        match enemy.rank {
            Rank::Boss => {
                if !spawning && let Some(s) = enemy.special.as_ref() {
                    signature(s, session.stage, p, &view, &players, pulse, &gfx, &mut brush);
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
                        brush.rect(center, size, Color::srgba(1., 0.57, 0., 0.14 + 0.15 * g), z::TANK - 0.45, 0.);
                        for i in 0..8 {
                            let tip = origin + dir * (9. + 25. * i as f32 + (g * 3.).fract() * 14.);
                            for sign in [-1., 1.] {
                                let offset = (dir.perp() * sign - dir) * 3.;
                                brush.rect(
                                    tip + offset,
                                    Vec2::new(9., 1.8),
                                    Color::srgba(1., 0.8, 0.16, 0.85),
                                    z::TANK - 0.2,
                                    offset.to_angle(),
                                );
                            }
                        }
                    } else {
                        brush.rect(center, size, Color::srgba(1.0, 0.18, 0.12, a), z::TANK - 0.5, 0.);
                    }
                }
            }
            Rank::Sentry if spawning => {
                let red = Color::srgba(1.0, 0.18, 0.12, 0.25 + 0.4 * pulse);
                brush.rect(p, Vec2::splat(18.0), red, z::TANK - 0.5, 0.)
            }
            _ => {}
        }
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
