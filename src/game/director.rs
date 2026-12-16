//! Trailer staging (dev only, with `BT_SHOT` / `BT_REC`): scenes for a promo video, played by no one.
//! - `BT_PILOT=1`: the keyboard players drive themselves (`bot::steer`): in VERSUS like the CPU opponent, elsewhere
//!   they shoot lined-up enemies and head for the nearest one (classic: the ones near the base, else a guard spot by
//!   it; City Run: else on up the street).
//! - `BT_GOD=1`: shells pop on the players and the base without harm (see `combat`).
//! - `BT_LEVEL=<n>`: players' star level when their tanks appear.
//! - `BT_BOSS_HP=<fraction>`: a boss or mini-boss starts with that share of its HP (the kill shot scene).
//! - `BT_GRENADE=<secs>`: a grenade drops on player 1 after that much play.
//! - `BT_VIEW_START=<units>`: City Run starts that far up, the tanks moved to the view's bottom.
//!
//! Never on in a normal run; nothing here is in the LAN lockstep.

use super::bot::{Brain, steer};
use super::*;
use crate::terrain::Terrain;

/// How far the pilot looks for enemies to hunt.
const HUNT: f32 = 160.0;

fn env_f32(k: &str) -> Option<f32> {
    std::env::var(k).ok()?.parse().ok()
}

/// `BT_GOD`: players and base unhurt (read once).
pub fn god() -> bool {
    static GOD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GOD.get_or_init(|| std::env::var_os("BT_GOD").is_some())
}

pub fn plugin(app: &mut App) {
    if std::env::var_os("BT_SHOT").is_none() && std::env::var_os("BT_REC").is_none() {
        return;
    }
    if std::env::var_os("BT_PILOT").is_some() {
        app.add_systems(PreUpdate, pilot.after(crate::input::gather));
    }
    app.add_systems(Update, stage_props.run_if(in_state(Screen::Stage)));
}

/// Where the pilot goes when nothing is in line: a spot lined up (same column, or same row if that is nearer) with
/// the nearest enemy it could shoot from there (`shootable(from, at)`); classic hunts only enemies near the base,
/// else guards beside it; elsewhere, with nothing to hunt, on up past the view's top.
pub fn pilot_goal(
    mode: Mode,
    me: usize,
    pos: Vec2,
    enemies: &[Vec2],
    base: Vec2,
    view_top: f32,
    shootable: impl Fn(Vec2, Vec2) -> bool,
) -> Vec2 {
    let line_up = |e: Vec2| if (e.x - pos.x).abs() < (e.y - pos.y).abs() { Vec2::new(e.x, pos.y) } else { Vec2::new(pos.x, e.y) };
    let from = if mode == Mode::Classic { base } else { pos };
    let mut near: Vec<Vec2> = enemies.iter().copied().filter(|e| e.distance(from) < HUNT).collect();
    near.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    match near.into_iter().map(|e| (line_up(e), e)).find(|&(spot, e)| shootable(spot, e)) {
        Some((spot, _)) => spot,
        None if mode == Mode::Classic => base + Vec2::new(if me == 0 { -32.0 } else { 32.0 }, 24.0),
        None => Vec2::new(pos.x, view_top + 24.0),
    }
}

fn pilot(
    time: Res<Time>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    paused: Res<Paused>,
    run: Option<Res<StageRun>>,
    terrain: Option<Res<Terrain>>,
    view: Res<View>,
    tanks: Query<(&Transform, &Tank), Without<Spawning>>,
    mut devices: ResMut<DeviceIntents>,
    mut brains: Local<[Brain; 2]>,
) {
    let (Some(run), Some(ter)) = (run, terrain) else { return };
    if *screen.get() != Screen::Stage || run.phase != Phase::Play || paused.0 {
        *brains = Default::default();
        return;
    }
    let dt = time.delta_secs();
    let enemies: Vec<Vec2> = tanks.iter().filter(|(_, t)| t.team == Team::Enemy).map(|(tf, _)| tf.translation.xy()).collect();
    for (p, slot) in session.slots.iter().enumerate() {
        let Some(device) = slot.as_ref().map(|s| s.device).filter(|d| matches!(d, Device::KeysLeft | Device::KeysRight)) else { continue };
        let it = if session.mode == Mode::Versus {
            super::bot::drive(&mut brains[p], dt, p, &run, &ter, &tanks)
        } else {
            let Some((pos, dir, size)) =
                tanks.iter().find(|(_, t)| t.team == Team::Player(p)).map(|(tf, t)| (tf.translation.xy(), t.dir, t.size))
            else {
                continue;
            };
            let mut targets: Vec<Vec2> = enemies.iter().copied().filter(|e| e.distance(pos) < HUNT * 1.5).collect();
            targets.sort_by(|a, b| a.distance(pos).total_cmp(&b.distance(pos)));
            let base = Vec2::new(ter.width() / 2.0, 8.0);
            let goal = pilot_goal(session.mode, p, pos, &enemies, base, view.top(), |from, at| super::bot::clear_shot(&ter, from, at));
            steer(&mut brains[p], dt, (pos, dir, size), &targets, goal, &ter, |_| true)
        };
        devices.0.retain(|(d, _)| *d != device);
        devices.0.push((device, it));
    }
}

/// The staging knobs that act on a live stage (see the module doc).
fn stage_props(
    mut commands: Commands,
    mut session: ResMut<Session>,
    run: Res<StageRun>,
    mut view: ResMut<View>,
    terrain: Res<Terrain>,
    mut tanks: Query<(Ref<Tank>, &mut Gun, &mut Transform)>,
    mut new_enemies: Query<&mut Enemy, Added<Enemy>>,
    mut grenade: Local<bool>,
    mut moved: Local<bool>,
) {
    let level = env_f32("BT_LEVEL").map(|l| (l as u8).min(rules::MAX_LEVEL));
    let start = env_f32("BT_VIEW_START").filter(|_| !*moved && session.mode == Mode::City);
    if let Some(v) = start {
        view.bottom = v;
    }
    for (tank, mut gun, mut tf) in tanks.iter_mut().filter(|(t, ..)| t.is_added()) {
        let Team::Player(i) = tank.team else { continue };
        if let (Some(l), Some(s)) = (level, session.slots[i].as_mut()) {
            s.level = l;
            gun.stats = rules::player_gun(l);
        }
        if start.is_some() {
            let at = super::stage::respawn_point(super::stage::PLAYER_SPAWNS[i], view.bottom, &terrain, None);
            tf.translation = at.extend(tf.translation.z);
            *moved = true;
        }
    }
    if let Some(f) = env_f32("BT_BOSS_HP") {
        for mut e in new_enemies.iter_mut().filter(|e| matches!(e.rank, Rank::Boss | Rank::Mini)) {
            e.hp = ((e.max_hp as f32 * f).ceil() as u32).max(1);
        }
    }
    if env_f32("BT_GRENADE").is_some_and(|s| !*grenade && run.phase == Phase::Play && run.clock >= s)
        && let Some((_, _, tf)) = tanks.iter().find(|(t, ..)| t.team == Team::Player(0))
    {
        super::powerup::drop(&mut commands, rules::PowerKind::Grenade, tf.translation.xy());
        *grenade = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_pilot_guards_the_base_until_an_enemy_comes_near_it() {
        let base = Vec2::new(104.0, 8.0);
        let far = [Vec2::new(100.0, 190.0)];
        assert_eq!(pilot_goal(Mode::Classic, 0, Vec2::ZERO, &far, base, 208.0, |_, _| true), base + Vec2::new(-32.0, 24.0));
        let close = [Vec2::new(150.0, 60.0), Vec2::new(100.0, 190.0)];
        let pos = Vec2::new(140.0, 20.0);
        assert_eq!(pilot_goal(Mode::Classic, 1, pos, &close, base, 208.0, |_, _| true), Vec2::new(150.0, 20.0), "under it");
    }

    #[test]
    fn city_pilot_lines_up_on_an_enemy_it_can_shoot_else_drives_on_up() {
        let pos = Vec2::new(60.0, 300.0);
        assert_eq!(pilot_goal(Mode::City, 0, pos, &[], Vec2::ZERO, 400.0, |_, _| true), Vec2::new(60.0, 424.0));
        let foes = [Vec2::new(140.0, 310.0), Vec2::new(90.0, 380.0)];
        assert_eq!(pilot_goal(Mode::City, 0, pos, &foes, Vec2::ZERO, 400.0, |_, _| true), Vec2::new(60.0, 310.0), "same row");
        // Behind a wall from there: the next one, in its column.
        let walled = |_: Vec2, at: Vec2| at != foes[0];
        assert_eq!(pilot_goal(Mode::City, 0, pos, &foes, Vec2::ZERO, 400.0, walled), Vec2::new(90.0, 300.0));
    }
}
