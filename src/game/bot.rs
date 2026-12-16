//! CPU opponent for trying VERSUS alone (`BT_BOT=1`, ADR 0023): once player 1 joins on the title, player 2's slot
//! is `Device::Bot`, and each frame this module makes that device's input from the field, as a player's pad would.
//! - Draft: A at once (ready with the AUTO army).
//! - Stage: shoots a hostile tank (or the other base, once the bases are open) when it lines up with no steel
//!   between, after a short reaction; otherwise drives a tank-sized path (bricks count as open, shot away when it
//!   runs into them) to its goal: the other player when they come near its base or near it, else the other base
//!   (the middle of the field while the bases can't be hurt). Never shoots into its own base or ring.
//!
//! Offline only and a test aid: nothing in it touches the gameplay `Rng` or sim state.

use super::*;
use crate::geom::{CELL, rect_at};
use crate::levels::{hard_wall, neighbours, steps};
use crate::terrain::{Terrain, Tile};

/// Seconds a target must stay lined up before the bot fires (a human-ish reaction).
const REACTION: f32 = 0.25;
/// How far off a shell's line (units) a target may be and still be hit: half a tank.
pub(crate) const SLACK: f32 = 6.0;
/// The bot looks for shots this far.
const SIGHT: f32 = 220.0;
/// Seconds between re-planning the path.
const REPLAN: f32 = 0.5;
/// Seconds a new heading is kept before the path may turn the tank again (the path flickers at cell edges, which
/// made the tank spin).
const HOLD: f32 = 0.2;

pub fn plugin(app: &mut App) {
    if std::env::var("BT_BOT").is_ok() {
        app.add_systems(PreUpdate, think.after(crate::input::gather)).add_systems(Update, seat.run_if(in_state(Screen::Title)));
    }
}

/// Player 1 joined, player 2's card free: the bot takes it; it leaves with player 1.
fn seat(mut session: ResMut<Session>, net: Res<crate::net::Net>) {
    let bot = session.slots[1].as_ref().is_some_and(|s| s.device == Device::Bot);
    match (session.slots[0].is_some(), session.slots[1].is_some()) {
        (true, false) if !net.linked() => session.slots[1] = Some(Slot::new(Device::Bot)),
        (false, true) if bot => session.slots[1] = None,
        _ => {}
    }
}

#[derive(Default)]
pub(crate) struct Brain {
    /// Seconds the current shot has been lined up.
    aim: f32,
    /// The path's goal cell and the steps to it from every cell (`levels::steps`).
    goal: Option<(usize, usize)>,
    plan: Vec<Option<u32>>,
    replan: f32,
    /// Stuck check: where the tank was, how long it has hardly moved, and a sidestep in progress.
    last: Vec2,
    still: f32,
    dodge: Option<(Dir, f32)>,
    /// The path's heading, kept `HOLD` at least.
    turn: Hold,
}

/// A heading kept a while before the next turn: inputs that flip every frame (a path at a cell edge, a dodge that
/// faces a shell, then steps aside) otherwise spin the tank on the spot.
#[derive(Default)]
pub(crate) struct Hold {
    held: Option<Dir>,
    kept: f32,
}

impl Hold {
    /// `want`, unless the last heading is younger than `secs`.
    pub(crate) fn keep(&mut self, want: Dir, dt: f32, secs: f32) -> Dir {
        self.kept += dt;
        match self.held {
            Some(h) if h != want && self.kept < secs => h,
            Some(h) if h == want => h,
            _ => {
                self.held = Some(want);
                self.kept = 0.0;
                want
            }
        }
    }
}

/// The way to face from `from` so a shell hits `target` (within `slack` of its line: `SLACK` for a tank, more for a
/// big one), if any.
pub fn in_line(from: Vec2, target: Vec2, slack: f32) -> Option<Dir> {
    let d = target - from;
    if d.x.abs() <= slack {
        Some(if d.y > 0.0 { Dir::Up } else { Dir::Down })
    } else if d.y.abs() <= slack {
        Some(if d.x > 0.0 { Dir::Right } else { Dir::Left })
    } else {
        None
    }
}

/// No steel (or fortress wall) between `from` and `to` along a straight line: a shell gets there, digging through
/// any bricks.
pub fn clear_shot(ter: &Terrain, from: Vec2, to: Vec2) -> bool {
    let n = (from.distance(to) / 2.0).ceil() as usize;
    (1..n).all(|i| {
        let at = from.lerp(to, i as f32 / n as f32);
        !matches!(ter.at(at.x, at.y), Tile::Steel | Tile::Wall | Tile::Gate)
    })
}

/// A tank's bottom-left cell (its centre rounded to the 8-unit grid).
pub fn cell_of(pos: Vec2) -> (usize, usize) {
    (((pos.x - 8.0) / CELL).round().max(0.0) as usize, ((pos.y - 8.0) / CELL).round().max(0.0) as usize)
}

/// The way to the neighbouring cell nearest the goal on `plan` (`w` cells wide), if `cell` is on it and not there yet.
/// Of equally near ones, `ahead` (the way it faces) wins, so it drives straight runs instead of a staircase.
pub fn next_step(plan: &[Option<u32>], w: usize, cell: (usize, usize), ahead: Option<Dir>) -> Option<Dir> {
    let at = |(x, y): (usize, usize)| if x < w { plan.get(y * w + x).copied().flatten() } else { None };
    let here = at(cell)?;
    let (x, y) = cell;
    let way = |(nx, ny): (usize, usize)| {
        if nx > x {
            Dir::Right
        } else if nx < x {
            Dir::Left
        } else if ny > y {
            Dir::Up
        } else {
            Dir::Down
        }
    };
    neighbours(x, y)
        .filter_map(|n| at(n).filter(|&d| d < here).map(|d| (d, way(n))))
        .min_by_key(|&(d, dir)| (d, Some(dir) != ahead))
        .map(|(_, dir)| dir)
}

/// `goal`, or the nearest cell round it a tank fits in (the goal may sit in steel or a ring), as a plan's target.
fn plan_to(ter: &Terrain, goal: (usize, usize)) -> Vec<Option<u32>> {
    let w = ter.cols() / 2;
    for r in 0..4usize {
        for dy in -(r as isize)..=r as isize {
            for dx in -(r as isize)..=r as isize {
                let (x, y) = (goal.0 as isize + dx, goal.1 as isize + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && crate::levels::fits(ter, x as usize, y as usize, &hard_wall) {
                    return steps(ter, (x as usize, y as usize), hard_wall);
                }
            }
        }
    }
    Vec::new()
}

fn think(
    time: Res<Time>,
    screen: Res<State<Screen>>,
    session: Res<Session>,
    paused: Res<Paused>,
    run: Option<Res<StageRun>>,
    terrain: Option<Res<Terrain>>,
    tanks: Query<(&Transform, &Tank), Without<Spawning>>,
    mut devices: ResMut<DeviceIntents>,
    mut brain: Local<Brain>,
) {
    let mut it = Intent::default();
    let me = session.slots.iter().position(|s| s.as_ref().is_some_and(|s| s.device == Device::Bot));
    match (screen.get(), me, run, terrain) {
        (Screen::Draft, Some(_), _, _) => it.confirm = true,
        (Screen::Stage, Some(p), Some(run), Some(ter)) if session.mode == Mode::Versus && run.phase == Phase::Play && !paused.0 => {
            it = drive(&mut brain, time.delta_secs(), p, &run, &ter, &tanks);
        }
        _ => *brain = Brain::default(),
    }
    // Always listed, so the slot never reads as a lost controller.
    devices.0.push((Device::Bot, it));
}

pub(crate) fn drive(
    brain: &mut Brain,
    dt: f32,
    p: usize,
    run: &StageRun,
    ter: &Terrain,
    tanks: &Query<(&Transform, &Tank), Without<Spawning>>,
) -> Intent {
    let Some((pos, facing, size)) =
        tanks.iter().find(|(_, t)| t.team == Team::Player(p)).map(|(tf, t)| (tf.translation.xy(), t.dir, t.size))
    else {
        return Intent::default();
    };
    let field = ter.width();
    let [mine, theirs] = [p, 1 - p].map(|s| super::versus::bases(field)[s]);
    let open = super::versus::grace_ring(run.clock).is_none();
    let foe = tanks.iter().find(|(_, t)| t.team == Team::Player(1 - p)).map(|(tf, _)| tf.translation.xy());
    let mut targets: Vec<(Vec2, f32)> = tanks
        .iter()
        .filter(|(_, t)| t.team.side() == Some(1 - p))
        .map(|(tf, _)| (tf.translation.xy(), SLACK))
        .filter(|t| t.0.distance(pos) < SIGHT)
        .collect();
    if open && run.base_alive[1 - p] {
        targets.push((theirs, SLACK));
    }
    targets.sort_by(|a, b| a.0.distance(pos).total_cmp(&b.0.distance(pos)));
    // Where to go: the other player if they threaten its base or come close, else the other base; while the bases
    // can't be hurt, a spot two thirds of the way there, to wait for them to open.
    let goal = match foe {
        Some(f) if f.distance(mine) < field * 0.3 || f.distance(pos) < 90.0 => f,
        _ if open => theirs,
        Some(f) if f.distance(pos) < 150.0 => f,
        _ => mine.lerp(theirs, 0.65),
    };
    steer(brain, dt, (pos, facing, size), &targets, goal, ter, |d| !super::enemy::into_own_fort(pos, d, p, field))
}

/// One tank's input towards `goal`: shoot the nearest of `targets` (centre, slack) that lines up with no steel between (after
/// `REACTION`), else follow a tank-sized path (bricks shot away), sidestepping when stuck. `safe` vetoes firing a way
/// (its own base). Shared by the VERSUS bot and the trailer pilot (`game::director`).
pub(crate) fn steer(
    brain: &mut Brain,
    dt: f32,
    (pos, facing, size): (Vec2, Dir, f32),
    targets: &[(Vec2, f32)],
    goal: Vec2,
    ter: &Terrain,
    safe: impl Fn(Dir) -> bool,
) -> Intent {
    let mut it = Intent::default();
    // Keep shooting the way it faces while something there lines up (a little further off, so a target drifting
    // along its edge doesn't swing it to and fro), else turn to the nearest that lines up.
    let ok = |d: Dir| safe(d);
    let line = |extra: f32| {
        targets.iter().filter_map(move |&(t, slack)| in_line(pos, t, slack + extra).filter(|&d| clear_shot(ter, pos, t) && ok(d)))
    };
    let shot = line(3.0).find(|&d| d == facing).or_else(|| line(0.0).next());
    if let Some(d) = shot {
        brain.aim += dt;
        it.dir = Some(d);
        it.fire = brain.aim >= REACTION && facing == d;
        return it;
    }
    brain.aim = 0.0;
    let goal_cell = cell_of(goal);
    brain.replan -= dt;
    if brain.goal != Some(goal_cell) && brain.replan <= 0.0 || brain.plan.is_empty() {
        brain.plan = plan_to(ter, goal_cell);
        brain.goal = Some(goal_cell);
        brain.replan = REPLAN;
    }

    // Stuck (a tank in the way, or a snap that never fits): sidestep for a moment.
    brain.still = if pos.distance(brain.last) < 0.5 { brain.still + dt } else { 0.0 };
    brain.last = pos;
    if let Some((d, left)) = brain.dodge {
        brain.dodge = (left > dt).then_some((d, left - dt));
        it.dir = Some(d);
        return it;
    }
    let step = next_step(&brain.plan, ter.cols() / 2, cell_of(pos), Some(facing));
    // Near the goal: close the last units straight until a shot would line up (`SLACK`), then wait.
    let off = goal - pos;
    if step.is_none() && pos.distance(goal) < 2.0 * CELL && off.abs().max_element() < SLACK - 1.0 {
        return it;
    }
    let want = step.unwrap_or_else(|| {
        let d = goal - pos;
        if d.x.abs() > d.y.abs() {
            if d.x > 0.0 { Dir::Right } else { Dir::Left }
        } else if d.y > 0.0 {
            Dir::Up
        } else {
            Dir::Down
        }
    });
    let want = brain.turn.keep(want, dt, HOLD);
    if brain.still > 0.6 {
        brain.still = 0.0;
        let side = if want.is_vertical() { [Dir::Left, Dir::Right] } else { [Dir::Up, Dir::Down] };
        brain.dodge = Some((side[(pos.x + pos.y) as usize % 2], 0.4));
    }
    it.dir = Some(want);
    // Bricks ahead: shoot them away (never towards its own fort).
    let ahead = rect_at(pos + want.vec() * 4.0, size);
    let bricks = ter.blocks_tank(ahead) && ter.only(ahead, Tile::Brick);
    it.fire = facing == want && bricks && safe(want);
    it
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_up_only_within_half_a_tank() {
        let at = Vec2::new(100.0, 100.0);
        assert_eq!(in_line(at, Vec2::new(105.0, 300.0), SLACK), Some(Dir::Up));
        assert_eq!(in_line(at, Vec2::new(20.0, 96.0), SLACK), Some(Dir::Left));
        assert_eq!(in_line(at, Vec2::new(110.0, 20.0), SLACK), None);
    }

    #[test]
    fn steel_blocks_a_shot_bricks_do_not() {
        let mut ter = Terrain::default();
        let (a, b) = (Vec2::new(100.0, 20.0), Vec2::new(100.0, 180.0));
        assert!(clear_shot(&ter, a, b));
        ter.set(25, 25, Tile::Brick);
        assert!(clear_shot(&ter, a, b), "a shell digs through");
        ter.set(25, 26, Tile::Steel);
        assert!(!clear_shot(&ter, a, b));
    }

    #[test]
    fn a_new_heading_is_kept_a_moment() {
        let mut turn = Hold::default();
        assert_eq!(turn.keep(Dir::Up, 0.016, HOLD), Dir::Up);
        assert_eq!(turn.keep(Dir::Left, 0.016, HOLD), Dir::Up, "the path flickered");
        assert_eq!(turn.keep(Dir::Left, HOLD, HOLD), Dir::Left, "held long enough");
        assert_eq!(turn.keep(Dir::Left, 0.016, HOLD), Dir::Left);
    }

    #[test]
    fn follows_the_plan_downhill() {
        let ter = crate::versus_map::load(1, true);
        let goal = cell_of(crate::game::versus::bases(ter.width())[0]);
        let plan = plan_to(&ter, goal);
        let w = ter.cols() / 2;
        // Walk the plan from player 2's spawn: every step gets nearer, and it gets there.
        let mut cell = cell_of(crate::game::versus::spawns(ter.width())[1].0);
        let (mut moves, mut turns, mut last) = (0, 0, None);
        while let Some(d) = next_step(&plan, w, cell, last) {
            let v = d.vec();
            cell = ((cell.0 as f32 + v.x) as usize, (cell.1 as f32 + v.y) as usize);
            moves += 1;
            turns += (last.is_some_and(|l| l != d)) as usize;
            last = Some(d);
            assert!(moves < w * w, "goes round in circles");
        }
        assert_eq!(plan[cell.1 * w + cell.0], Some(0), "ends on the goal");
        assert!(moves > w / 2, "a real drive across the field");
        assert!(turns * 4 < moves, "straight runs, not a staircase: {turns} turns in {moves} steps");
    }

    #[test]
    fn of_equal_steps_keeps_going_the_way_it_faces() {
        // Open 3 x 3 plan, goal top-right: from the bottom-left both Up and Right are a step nearer.
        let plan: Vec<Option<u32>> = (0..9).map(|i| Some((2 - i % 3) + (2 - i / 3))).collect();
        assert_eq!(next_step(&plan, 3, (0, 0), Some(Dir::Up)), Some(Dir::Up));
        assert_eq!(next_step(&plan, 3, (0, 0), Some(Dir::Right)), Some(Dir::Right));
    }
}
