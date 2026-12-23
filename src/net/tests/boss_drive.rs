//! How freely each district boss drives, in the real simulation: 60 s of its fight per scenario, at half HP (brick
//! ring, sentries) from the middle on.
use super::*;
use crate::game::bot::{SLACK, clear_shot, in_line};
use crate::game::{Enemy, Phase, Spawning, StageRun, boss::Beat, city::CityRun};
use crate::terrain::{Terrain, Tile};

const SECS: u32 = 60;

#[derive(Clone, Copy, Debug)]
enum Players {
    Still,
    Moving,
    Solo,
}

/// Wander all four ways and shoot, a new heading every 0.4 s.
fn roam(p: u32, t: u32) -> Intent {
    let mut r = Rng::new((t / 25) as u64 * 7 + p as u64 + 1);
    Intent { dir: r.chance(0.85).then(|| r.pick(&Dir::ALL)), fire: t % 30 < 18, fire_pressed: t.is_multiple_of(30), ..default() }
}

/// Everything a boss must never break.
fn hard(ter: &Terrain) -> usize {
    let hard = [Tile::Steel, Tile::Water, Tile::Wall, Tile::Gate, Tile::Secret];
    (0..ter.rows()).map(|y| (0..crate::geom::SUBS).filter(|&x| hard.contains(&ter.get(x, y))).count()).sum()
}

struct Seen {
    /// Share of its driving time (%) and the longest stretch (s) the boss was stopped by something.
    stopped: f32,
    longest: f32,
    /// Share of its free time (no warning, no signature move) it stood still to aim (%), and the longest stretch (s).
    stood: f32,
    parked: f32,
    /// Share of its free time a player stood in its sights (%).
    aimed: f32,
    /// 16-unit squares its centre visited.
    squares: usize,
}

fn watch(district: usize, players: Players) -> Seen {
    let mut app = world(Mode::City, district);
    let w = app.world_mut();
    w.resource_mut::<Session>().practice = true;
    if matches!(players, Players::Solo) {
        w.resource_mut::<Session>().slots[1] = None;
    }
    let mut time = Time::default();
    step(w, &mut time, default(), default());
    w.resource_mut::<StageRun>().phase = Phase::Play;
    step(w, &mut time, default(), default());
    let boss = w.resource::<CityRun>().boss.unwrap();
    // Enough HP to last, in the same shares.
    let mut ai = w.get_mut::<Enemy>(boss).unwrap();
    (ai.hp, ai.max_hp) = (10_000, 10_000);
    for (e, team) in w.query::<(Entity, &Tank)>().iter(w).map(|(e, t)| (e, t.team)).collect::<Vec<_>>() {
        if matches!(team, Team::Player(_)) {
            w.entity_mut(e).remove::<Spawning>().insert(crate::game::Shield(1e6));
        }
    }
    let solid = hard(w.resource::<Terrain>());
    let (mut driving, mut stopped, mut run, mut longest) = (0u32, 0u32, 0u32, 0u32);
    let (mut idle, mut still, mut parked, mut aimed) = (0u32, 0u32, 0u32, 0u32);
    let mut seen = std::collections::HashSet::new();
    let mut last = Vec2::ZERO;
    for t in 0..SECS * 60 {
        if t == SECS * 30 {
            w.get_mut::<Enemy>(boss).unwrap().hp = 5_000;
        }
        let go = |p| if matches!(players, Players::Still) { default() } else { roam(p, t) };
        let warned = w.get::<Enemy>(boss).unwrap().attack.beat != Beat::Cooldown;
        step(w, &mut time, go(0), go(1));
        let prey: Vec<Vec2> = w
            .query::<(&Tank, &Transform)>()
            .iter(w)
            .filter(|(t, _)| matches!(t.team, Team::Player(_)))
            .map(|(_, tf)| tf.translation.xy())
            .collect();
        let pos = w.get::<Transform>(boss).unwrap().translation.xy();
        let (ai, tank) = (w.get::<Enemy>(boss).unwrap(), w.get::<Tank>(boss).unwrap());
        if warned && ai.attack.beat != Beat::Cooldown {
            assert_eq!(pos, last, "district {district}: moved during a warning");
        }
        last = pos;
        seen.insert(((pos.x / 16.0) as i32, (pos.y / 16.0) as i32));
        let free = ai.attack.beat == Beat::Cooldown && ai.special.as_ref().is_none_or(|s| s.tick == 0);
        let sights = |&p: &Vec2| in_line(pos, p, SLACK) == Some(tank.dir) && clear_shot(w.resource::<Terrain>(), pos, p);
        aimed += (free && prey.iter().any(sights)) as u32;
        if free && tank.want.is_none() {
            idle += 1;
            still += 1;
            parked = parked.max(still);
        } else {
            still = 0;
        }
        if tank.want.is_some() {
            driving += 1;
            stopped += tank.blocked as u32;
            run = if tank.blocked { run + 1 } else { 0 };
            longest = longest.max(run);
        }
    }
    assert_eq!(hard(w.resource::<Terrain>()), solid, "district {district}: broke more than brick");
    Seen {
        stopped: stopped as f32 * 100.0 / driving.max(1) as f32,
        longest: longest as f32 / 60.0,
        stood: idle as f32 * 100.0 / (idle + driving).max(1) as f32,
        parked: parked as f32 / 60.0,
        aimed: aimed as f32 * 100.0 / (idle + driving).max(1) as f32,
        squares: seen.len(),
    }
}

fn all_drive_freely(players: Players) {
    for d in 1..=10 {
        let Seen { stopped, longest, stood, parked, aimed, squares } = watch(d, players);
        println!(
            "{players:?} D{d}: stopped {stopped:.1} % longest {longest:.2} s stood {stood:.0} % parked {parked:.1} s aimed {aimed:.0} % squares {squares}"
        );
        assert!(stopped < 5.0, "{players:?}, district {d}: stopped {stopped:.1} % of its driving time");
        assert!(longest <= 1.5, "{players:?}, district {d}: stuck for {longest:.2} s");
        assert!(stood < 60.0 && parked < 3.0, "{players:?}, district {d}: an easy target, stood {stood:.0} %, {parked:.1} s at once");
        assert!(squares >= 5, "{players:?}, district {d}: hardly moves ({squares} squares)");
    }
}

#[test]
fn bosses_drive_freely_round_still_players() {
    all_drive_freely(Players::Still);
}

#[test]
fn bosses_drive_freely_round_moving_players() {
    all_drive_freely(Players::Moving);
}

#[test]
fn bosses_drive_freely_against_one_player() {
    all_drive_freely(Players::Solo);
}
