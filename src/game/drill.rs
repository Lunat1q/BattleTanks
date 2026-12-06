//! BOOT CAMP (PLAY -> BOOT CAMP): General Boomsworth drills the recruits on one fixed field (`levels/drill.txt`).
//! A list of steps, each one line from the general and a goal: press A, drive onto a flag, or clear what he sends
//! (a power-up to pick up once his enemies are out, the enemies to destroy). Losing a tank or stunning the partner
//! makes him angry; HQ falling (or shot by a recruit) too, and the step starts over; dawdling makes him grumble.
//! Tanks never run out. Offline only, a practice run (`Session::practice`): nothing counts.

use super::stage::{ENEMY_SPAWNS, spawn_enemy};
use super::*;
use crate::geom::{overlaps, rect_at};
use crate::rng::Rng;
use crate::rules::{EnemyKind, PowerKind, Rank};
use crate::terrain::{Terrain, Tile};
use EnemyKind::{Armor, Basic, Fast, Power};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// A on any joined pad.
    Talk,
    /// A player's tank onto the flag at this spot.
    Reach(Vec2),
    /// The power-up picked up (it appears once all the enemies are out) and every enemy destroyed.
    Clear(Option<PowerKind>, &'static [EnemyKind]),
}

pub struct Step {
    pub say: &'static str,
    /// The objective, on the right panel.
    pub task: &'static str,
    pub goal: Goal,
}

const fn step(say: &'static str, task: &'static str, goal: Goal) -> Step {
    Step { say, task, goal }
}

const fn flag(x: f32, y: f32) -> Goal {
    Goal::Reach(Vec2::new(x, y))
}

/// The final exam's wave; the third one flashes and drops a power-up.
const EXAM: [EnemyKind; 6] = [Basic, Fast, Basic, Power, Fast, Armor];

pub const STEPS: [Step; 20] = [
    step("ATTENTION, RECRUIT! I AM GENERAL BOOMSWORTH, AND AS OF TODAY YOU ARE MY PROBLEM.", "PRESS A", Goal::Talk),
    step("THAT GOLD STAR BEHIND YOU IS HQ. IF HQ GOES BOOM, WE ALL GO HOME. IN A BOX.", "PRESS A", Goal::Talk),
    step("LET'S SEE YOU DRIVE. STICK OR D-PAD. ROLL ONTO THAT FLAG. TODAY, PREFERABLY!", "DRIVE TO THE FLAG", flag(24.0, 48.0)),
    step("BRICK WALL. PRESS A TO FIRE. SHELLS EAT BRICK FOR BREAKFAST. BLAST THROUGH!", "SHOOT THROUGH THE BRICK", flag(24.0, 104.0)),
    step("STEEL! YOUR SHELLS JUST BOUNCE OFF. NEVER ARGUE WITH STEEL. DRIVE AROUND IT.", "GO ROUND THE STEEL", flag(24.0, 152.0)),
    step("WATER. TANKS DO NOT SWIM, RECRUIT. SHELLS FLY OVER IT, YOU DON'T. FIND THE GAP.", "CROSS AT THE GAP", flag(72.0, 184.0)),
    step("TREES HIDE YOUR TANK. GET IN THERE. I CAN'T SEE YOU. FINALLY, SOME PEACE.", "HIDE IN THE TREES", flag(136.0, 168.0)),
    step("ICE! LET GO OF THE STICK AND YOU KEEP SLIDING. NO CRYING ON MY ICE.", "SLIDE DOWN THE ICE", flag(168.0, 48.0)),
    step(
        "A STAR! GRAB IT. EVERY STAR MAKES YOUR GUN NASTIER. FOUR STARS AND YOU EVEN SWIM.",
        "PICK UP THE STAR",
        Goal::Clear(Some(PowerKind::Star), &[]),
    ),
    step(
        "HELMET: A FORCE FIELD FOR TEN SECONDS. LIKE A HUG, BUT ARMOURED.",
        "PICK UP THE HELMET",
        Goal::Clear(Some(PowerKind::Helmet), &[]),
    ),
    step("AN EXTRA TANK. DON'T GET ATTACHED. YOU'LL LOSE IT. THEY ALL DO.", "PICK UP THE TANK", Goal::Clear(Some(PowerKind::Tank), &[])),
    step("SHOVEL: STEEL WALLS AROUND HQ FOR A WHILE. HQ LOVES A SHOVEL.", "PICK UP THE SHOVEL", Goal::Clear(Some(PowerKind::Shovel), &[])),
    step("ENEMY! A LIGHT TANK. SLOW, DIM, EASY. A LOT LIKE YOU. DESTROY IT!", "DESTROY THE LIGHT TANK", Goal::Clear(None, &[Basic])),
    step("A SCOUT. FAST AS GOSSIP. AIM WHERE IT'S GOING, NOT WHERE IT WAS!", "DESTROY THE SCOUT", Goal::Clear(None, &[Fast])),
    step("A GUNNER. ITS SHELLS ARE QUICK. SHOOT FIRST. SHOOT SECOND TOO.", "DESTROY THE GUNNER", Goal::Clear(None, &[Power])),
    step("A HEAVY. TAKES THREE HITS AND GOES PALE AS IT HURTS. KEEP POUNDING!", "DESTROY THE HEAVY", Goal::Clear(None, &[Armor])),
    step(
        "THREE OF THEM! ONCE THEY'RE ALL OUT, GRAB THE GRENADE. EVERY ENEMY GOES POP.",
        "GRAB THE GRENADE",
        Goal::Clear(Some(PowerKind::Grenade), &[Basic, Basic, Basic]),
    ),
    step(
        "CLOCK: GRAB IT AND THEY ALL FREEZE. THEN YOU DO THE OBVIOUS.",
        "FREEZE THEM, FINISH THEM",
        Goal::Clear(Some(PowerKind::Clock), &[Fast, Basic, Fast]),
    ),
    step("FINAL EXAM! SIX TANKS ARE COMING FOR HQ. FLASHING ONES DROP GOODIES. DEFEND!", "DEFEND HQ: 6 TANKS", Goal::Clear(None, &EXAM)),
    // The last line depends on how the drill went (`graduation`).
    step("", "PRESS A", Goal::Talk),
];

const LOST: [&str; 6] = [
    "MY TANK! THAT'S COMING OUT OF YOUR PAY!",
    "WHAT WAS THAT?! DID YOU CLOSE YOUR EYES?!",
    "ANOTHER ONE?! DO YOU KNOW WHAT THOSE COST?!",
    "SHELLS ARE FOR DODGING, RECRUIT! DODGING!",
    "I'VE SEEN BETTER DRIVING FROM A SHOPPING CART!",
    "MY GRANDMOTHER DODGES BETTER, AND SHE'S A STATUE!",
];
const STUNNED: &str = "STOP SHOOTING EACH OTHER! SAVE IT FOR THE ENEMY!";
const OWN_HQ: &str = "YOU SHOT HQ?! OUR OWN HQ?! FROM THE TOP!";
const HQ_LOST: &str = "THEY BLEW UP HQ! UNBELIEVABLE! FROM THE TOP!";
const NAG: [&str; 2] = ["I'M NOT GETTING ANY YOUNGER, RECRUIT!", "ANY DAY NOW! THE WAR WON'T WAIT!"];
const PRAISE: [&str; 6] =
    ["ADEQUATE.", "FINE. NEXT!", "HMPF. LUCKY.", "DON'T LET IT GO TO YOUR HEAD.", "THAT'LL DO.", "ACCEPTABLE. BARELY."];

/// Where the general's power-ups appear (in turn): open ground in the middle, above HQ.
const ITEM_SPOTS: [Vec2; 2] = [Vec2::new(88.0, 72.0), Vec2::new(120.0, 72.0)];
/// At most this many of his enemies at once.
const MAX_FOES: usize = 4;
/// Seconds between his enemies, and from the last one to the power-up (they've stopped twinkling by then).
const FOE_GAP: f32 = 1.6;
const PRAISE_TIME: f32 = 1.6;
const YELL_TIME: f32 = 3.0;
/// Seconds on one step before he grumbles (once).
const NAG_AFTER: f32 = 40.0;

/// The general's face.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Stern,
    Angry,
    Pleased,
}

/// His last words, by how many times he got angry.
pub fn graduation(anger: u32) -> &'static str {
    match anger {
        0 => "FLAWLESS. I'M NOT CRYING, IT'S THE SMOKE. YOU'RE A TANKER NOW. DISMISSED!",
        1..=3 => "NOT BAD, RECRUIT. NOT GOOD, BUT NOT BAD. YOU PASS. DISMISSED!",
        4..=8 => "YOU PASS. BARELY. I'LL BE IN MY OFFICE, BREATHING INTO A PAPER BAG. DISMISSED!",
        _ => "YOU PASS, BUT ONLY BECAUSE I CAN'T TAKE ANY MORE. GET OUT OF MY SIGHT!",
    }
}

#[derive(Resource, Default)]
pub struct Drill {
    pub step: usize,
    /// Seconds on this step.
    pub t: f32,
    /// Its flag is out / its timers are set.
    begun: bool,
    /// Goal met: the general praises this long, then the next step.
    praise: f32,
    /// Enemies of this step sent so far.
    sent: usize,
    spawn_in: f32,
    /// The step's power-up has appeared.
    item: bool,
    /// Times he got angry: tanks lost, partners stunned, HQ lost.
    pub anger: u32,
    yell: Option<(&'static str, Mood)>,
    yell_for: f32,
    nagged: bool,
}

impl Drill {
    /// What the general says now, and his face.
    pub fn line(&self) -> (&'static str, Mood) {
        if let Some(y) = self.yell {
            return y;
        }
        if self.praise > 0.0 {
            return (PRAISE[self.step % PRAISE.len()], Mood::Pleased);
        }
        let last = self.step + 1 == STEPS.len();
        if last {
            (graduation(self.anger), if self.anger < 4 { Mood::Pleased } else { Mood::Angry })
        } else {
            (STEPS[self.step].say, Mood::Stern)
        }
    }

    fn yell(&mut self, line: &'static str, mood: Mood) {
        self.yell = Some((line, mood));
        self.yell_for = YELL_TIME;
    }

    /// The step from the start: a new one, or this one again after HQ fell.
    fn restart(&mut self, step: usize) {
        *self = Drill { step, anger: self.anger, yell: self.yell, yell_for: self.yell_for, ..default() };
    }
}

/// Flag on a `Reach` step; `ui::drill` draws it.
#[derive(Component)]
pub struct Mark;
/// The general's power-up on a `Clear` step.
#[derive(Component)]
pub struct Item;
/// The general's enemies on a `Clear` step.
#[derive(Component)]
pub struct Foe;

pub fn start(commands: &mut Commands) {
    commands.insert_resource(Drill::default());
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, run.in_set(Sim).after(stage::check_end).run_if(resource_exists::<Drill>))
        .add_systems(OnExit(Screen::Stage), |mut commands: Commands| commands.remove_resource::<Drill>());
}

/// A player's tank sits on the flag at `at` (centres within a few units: the tank snaps to the 8-unit grid).
pub fn on_flag(at: Vec2, tank: Vec2) -> bool {
    at.distance(tank) < 6.0
}

fn run(
    mut commands: Commands,
    time: Res<Time>,
    mut drill: ResMut<Drill>,
    mut run: ResMut<StageRun>,
    mut session: ResMut<Session>,
    devices: Res<DeviceIntents>,
    mut terrain: ResMut<Terrain>,
    mut feats: MessageReader<Feat>,
    tanks: Query<(&Tank, &Transform)>,
    marks: Query<Entity, With<Mark>>,
    items: Query<Entity, With<Item>>,
    foes: Query<Entity, With<Foe>>,
    mut rng: ResMut<Rng>,
    mut sfx: MessageWriter<Sfx>,
    mut progress: ResMut<super::progress::Progress>,
    mut pull: ResMut<super::cloud::Pull>,
) {
    if run.phase != Phase::Play {
        return;
    }
    let dt = time.delta_secs();
    let d = &mut *drill;
    // Tanks never run out in boot camp.
    for s in session.slots.iter_mut().flatten() {
        s.lives = s.lives.max(2);
    }
    d.t += dt;
    d.yell_for -= dt;
    if d.yell_for <= 0.0 {
        d.yell = None;
    }
    let mut own_goal = false;
    for f in feats.read() {
        match *f {
            Feat::Lost { .. } => {
                d.yell(LOST[d.anger as usize % LOST.len()], Mood::Angry);
                d.anger += 1;
            }
            Feat::Stun { .. } => {
                d.yell(STUNNED, Mood::Angry);
                d.anger += 1;
            }
            Feat::OwnBase { .. } => own_goal = true,
            _ => {}
        }
    }
    if !run.base_alive[0] {
        d.yell(if own_goal { OWN_HQ } else { HQ_LOST }, Mood::Angry);
        d.anger += 1;
        run.base_alive[0] = true;
        run.shovel[0] = 0.0;
        terrain.set_ring(0, Tile::Brick);
        marks.iter().chain(&items).chain(&foes).for_each(|e| commands.entity(e).despawn());
        d.restart(d.step);
        return;
    }
    if d.praise > 0.0 {
        d.praise -= dt;
        if d.praise <= 0.0 {
            d.restart(d.step + 1);
        }
        return;
    }
    let goal = STEPS[d.step].goal;
    if !d.begun {
        d.begun = true;
        d.spawn_in = 1.0;
        if let Goal::Reach(at) = goal {
            commands.spawn((Mark, Transform::from_translation(at.extend(0.0)), DespawnOnExit(Screen::Stage)));
        }
    }
    if goal != Goal::Talk && d.t > NAG_AFTER && !d.nagged {
        d.nagged = true;
        d.yell(NAG[d.step % NAG.len()], Mood::Angry);
    }
    let done = match goal {
        Goal::Talk => d.t > 0.5 && (0..2).any(|i| session.intent(i, &devices).confirm),
        Goal::Reach(at) => tanks.iter().any(|(t, tf)| matches!(t.team, Team::Player(_)) && on_flag(at, tf.translation.xy())),
        Goal::Clear(item, list) => {
            d.spawn_in -= dt;
            let at = [ENEMY_SPAWNS[0], ENEMY_SPAWNS[1]][d.sent % 2];
            let free = !tanks.iter().any(|(t, tf)| overlaps(rect_at(at, 16.0), rect_at(tf.translation.xy(), t.size)));
            if d.sent < list.len() && d.spawn_in <= 0.0 && foes.iter().count() < MAX_FOES && free {
                let bonus = list == &EXAM[..] && d.sent == 2;
                let e = spawn_enemy(&mut commands, list[d.sent], Rank::Normal, at, bonus, 1, &mut rng);
                commands.entity(e).insert(Foe);
                d.sent += 1;
                d.spawn_in = FOE_GAP;
            }
            if let Some(kind) = item.filter(|_| !d.item && d.sent == list.len() && d.spawn_in <= 0.0) {
                let at = ITEM_SPOTS[d.step % 2];
                commands.spawn((PowerUp(kind), Item, Transform::from_translation(at.extend(0.0)), DespawnOnExit(Screen::Stage)));
                sfx.write(Sfx::PowerAppear);
                d.item = true;
                // A frame for the spawn to land, so the empty query below isn't read as "picked up".
                d.spawn_in = 0.1;
            }
            d.spawn_in <= 0.0 && d.sent == list.len() && (item.is_none() || d.item) && items.is_empty() && foes.is_empty()
        }
    };
    if !done {
        return;
    }
    marks.iter().for_each(|e| commands.entity(e).despawn());
    if d.step + 1 == STEPS.len() {
        run.phase = Phase::Won;
        run.timer = rules::END_DELAY;
        sfx.write(Sfx::ExtraLife);
        // Finished: the other modes open (`Progress::drilled`), saved here and in the cloud copy.
        if !progress.drill {
            progress.drill = true;
            progress.save_local();
            pull.want = true;
        }
    } else if goal == Goal::Talk {
        d.restart(d.step + 1);
        sfx.write(Sfx::MenuMove);
    } else {
        d.praise = PRAISE_TIME;
        sfx.write(Sfx::MenuPick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::CELLS;
    use crate::levels::{self, hard_wall};

    fn cell(p: Vec2) -> usize {
        ((p.y - 8.0) / 8.0) as usize * CELLS + ((p.x - 8.0) / 8.0) as usize
    }

    #[test]
    fn every_flag_and_power_up_is_open_ground_a_recruit_can_reach() {
        let ter = levels::drill();
        let reach = levels::steps(&ter, (8, 0), hard_wall);
        let flags = STEPS.iter().filter_map(|s| if let Goal::Reach(p) = s.goal { Some(p) } else { None });
        for p in flags.chain(ITEM_SPOTS) {
            assert!(!ter.blocks_tank(rect_at(p, 16.0)), "{p} is blocked");
            assert!(reach[cell(p)].is_some(), "{p} can't be reached");
        }
    }

    #[test]
    fn the_brick_flag_is_a_shot_away_and_a_long_drive_round() {
        let ter = levels::drill();
        let Goal::Reach(first) = STEPS[2].goal else { panic!("step 2 is the first flag") };
        let Goal::Reach(brick) = STEPS[3].goal else { panic!("step 3 is the brick wall") };
        let from = |p: Vec2| (((p.x - 8.0) / 8.0) as usize, ((p.y - 8.0) / 8.0) as usize);
        let no_brick = levels::steps(&ter, from(first), |x, y, t| t == Tile::Brick || hard_wall(x, y, t));
        let shot = levels::steps(&ter, from(first), hard_wall);
        assert!(levels::steps(&ter, (8, 0), |x, y, t| t == Tile::Brick || hard_wall(x, y, t))[cell(first)].is_some());
        let (round, through) = (no_brick[cell(brick)].unwrap(), shot[cell(brick)].unwrap());
        assert!(round > through * 5, "the way round ({round} cells) must be far longer than through the wall ({through})");
    }

    #[test]
    fn the_general_talks_in_lines_that_fit_and_ends_by_mood() {
        assert!(STEPS.iter().all(|s| s.say.len() <= 90 && s.task.len() <= 26), "lines fit the panels");
        assert_eq!(STEPS.last().unwrap().goal, Goal::Talk);
        assert_ne!(graduation(0), graduation(2));
        assert_ne!(graduation(5), graduation(20));
        let mut d = Drill { step: STEPS.len() - 1, ..default() };
        assert_eq!(d.line(), (graduation(0), Mood::Pleased));
        d.anger = 9;
        assert_eq!(d.line().1, Mood::Angry);
        d.yell(STUNNED, Mood::Angry);
        d.restart(3);
        assert_eq!((d.step, d.anger, d.line().0), (3, 9, STUNNED), "a restart keeps his anger and what he's yelling");
        assert!(on_flag(Vec2::new(24.0, 48.0), Vec2::new(24.0, 52.0)) && !on_flag(Vec2::new(24.0, 48.0), Vec2::new(24.0, 56.0)));
    }
}
