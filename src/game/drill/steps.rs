//! BOOT CAMP's script: the stations up the drill road (`levels/drill.txt`, one screen each) and the general's steps.

use crate::lang::en;
use crate::rules::EnemyKind::{self, Armor, Basic, Fast, Power};
use crate::rules::PowerKind::{self, Grenade, Helmet, Shovel, Star, Tank};
use bevy::math::Vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// A on any joined pad.
    Talk,
    /// A player's tank onto the target at this spot.
    Reach(Vec2),
    /// The target reached while guns (turrets, spawned for the step) fire at the recruits.
    Run(Vec2, &'static [Vec2]),
    /// Every enemy destroyed and the power-ups picked up: they appear one at a time once all the enemies are out.
    Clear(&'static [PowerKind], &'static [EnemyKind]),
}

/// What the general does to the recruits' star levels during a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stars {
    Keep,
    /// Every recruit kept at this level or above (a lost tank, or the partner who didn't pick the stars up, gets them
    /// back), so no one is left behind steel or water.
    AtLeast(u8),
    /// Back to 0 when the step begins.
    Off,
}

pub struct Step {
    pub say: &'static str,
    /// The objective, on the right panel.
    pub task: &'static str,
    /// Index into `STATIONS`: the screen the step happens on.
    pub at: usize,
    pub goal: Goal,
    pub stars: Stars,
}

const fn step(at: usize, say: &'static str, task: &'static str, goal: Goal) -> Step {
    Step { say, task, at, goal, stars: Stars::Keep }
}

const fn stars(s: Step, stars: Stars) -> Step {
    Step { stars, ..s }
}

const fn reach(x: f32, y: f32) -> Goal {
    Goal::Reach(Vec2::new(x, y))
}

/// One screen of the road. The view climbs to `bottom` and stops there until the station's steps are done.
pub struct Station {
    pub bottom: f32,
    /// Where the general's power-ups appear, in turn.
    pub items: &'static [Vec2],
    /// Where his enemies come in, in turn.
    pub foes: &'static [Vec2],
}

const fn station(screen: usize, items: &'static [Vec2], foes: &'static [Vec2]) -> Station {
    Station { bottom: screen as f32 * crate::geom::FIELD, items, foes }
}

const fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

pub const STATIONS: [Station; 8] = [
    station(0, &[], &[]),
    station(1, &[], &[]),
    station(2, &[], &[]),
    station(3, &[v(104.0, 696.0), v(152.0, 696.0)], &[]),
    station(4, &[v(40.0, 896.0), v(168.0, 896.0)], &[]),
    station(5, &[v(72.0, 1104.0), v(136.0, 1104.0)], &[]),
    // Enemies come in at the top (corners, then the middle), away from the recruits (owner: they were shot as they
    // appeared at mid-height).
    station(6, &[v(88.0, 1320.0), v(120.0, 1320.0)], &[v(8.0, 1448.0), v(200.0, 1448.0), v(104.0, 1448.0)]),
    // HQ's screen: the map's top; HQ sits at its bottom middle (`Terrain::base_pos`).
    station(7, &[v(72.0, 1512.0), v(136.0, 1512.0)], &[v(8.0, 1656.0), v(200.0, 1656.0)]),
];

/// The guns in the corridor's wall notches (station 3).
pub const GUNS: [Vec2; 3] = [v(56.0, 760.0), v(104.0, 760.0), v(152.0, 760.0)];

/// The final exam's wave; the third one flashes and drops a power-up.
pub const EXAM: [EnemyKind; 6] = [Basic, Fast, Basic, Power, Fast, Armor];

pub const STEPS: [Step; 24] = [
    step(0, en("ATTENTION, RECRUIT! I AM GENERAL BOOMSWORTH, AND AS OF TODAY YOU ARE MY PROBLEM."), en("PRESS A"), Goal::Talk),
    step(0, en("HQ IS AT THE END OF THIS ROAD. I'LL DRILL YOU ALL THE WAY THERE. TRY TO KEEP UP."), en("PRESS A"), Goal::Talk),
    step(
        0,
        en("LET'S SEE YOU DRIVE. STICK OR D-PAD. ROLL ONTO THAT GLOWING SQUARE. TODAY, PREFERABLY!"),
        en("DRIVE TO THE TARGET"),
        reach(24.0, 64.0),
    ),
    step(
        0,
        en("BRICK WALL. PRESS A TO FIRE. SHELLS EAT BRICK FOR BREAKFAST. BLAST THROUGH!"),
        en("SHOOT THROUGH THE BRICK"),
        reach(104.0, 168.0),
    ),
    step(
        1,
        en("STEEL! YOUR SHELLS JUST BOUNCE OFF. NEVER ARGUE WITH STEEL. DRIVE AROUND IT."),
        en("GO ROUND THE STEEL"),
        reach(104.0, 320.0),
    ),
    step(
        1,
        en("WATER. TANKS DO NOT SWIM, RECRUIT. SHELLS FLY OVER IT, YOU DON'T. FIND THE GAP."),
        en("CROSS AT THE GAP"),
        reach(32.0, 384.0),
    ),
    step(2, en("TREES HIDE YOUR TANK. GET IN THERE. I CAN'T SEE YOU. FINALLY, SOME PEACE."), en("HIDE IN THE TREES"), reach(48.0, 504.0)),
    step(
        2,
        en("ICE! LET GO OF THE STICK AND YOU KEEP SLIDING. STOP ON THE SQUARE. NO CRYING ON MY ICE."),
        en("STOP ON THE ICE"),
        reach(152.0, 600.0),
    ),
    step(
        3,
        en("HELMET: A FORCE FIELD FOR TEN SECONDS. GRAB IT. YOU'LL WANT IT IN A MOMENT."),
        en("PICK UP THE HELMET"),
        Goal::Clear(&[Helmet], &[]),
    ),
    step(
        3,
        en("GUNS! WHILE YOUR HELMET GLOWS, THEIR SHELLS CAN'T TOUCH YOU. RUN THAT CORRIDOR!"),
        en("RUN PAST THE GUNS"),
        Goal::Run(v(184.0, 744.0), &GUNS),
    ),
    step(
        4,
        en("STARS! EACH ONE MAKES YOUR GUN NASTIER. AT THREE STARS IT BREAKS STEEL."),
        en("PICK UP THREE STARS"),
        Goal::Clear(&[Star, Star, Star], &[]),
    ),
    stars(
        step(
            4,
            en("REMEMBER STEEL? NOW YOU GET TO ARGUE. BLAST YOUR WAY INTO THAT VAULT!"),
            en("BREAK INTO THE STEEL"),
            reach(104.0, 960.0),
        ),
        Stars::AtLeast(3),
    ),
    step(
        5,
        en("A FOURTH STAR. NOW YOUR TANK FLOATS. YES, FLOATS. DON'T ASK ME HOW."),
        en("PICK UP THE FOURTH STAR"),
        Goal::Clear(&[Star], &[]),
    ),
    stars(
        step(
            5,
            en("SWIM TO THAT ISLAND. FOUR STARS ALSO TAKE ONE HIT FOR YOU. ONE! THEN THEY'RE GONE."),
            en("SWIM TO THE ISLAND"),
            reach(104.0, 1160.0),
        ),
        Stars::AtLeast(4),
    ),
    stars(
        step(
            6,
            en("PLAYTIME'S OVER, STARS OFF. A LIGHT TANK: SLOW, DIM, EASY. LIKE YOU. DESTROY IT!"),
            en("DESTROY THE LIGHT TANK"),
            Goal::Clear(&[], &[Basic]),
        ),
        Stars::Off,
    ),
    step(6, en("A SCOUT. FAST AS GOSSIP. AIM WHERE IT'S GOING, NOT WHERE IT WAS!"), en("DESTROY THE SCOUT"), Goal::Clear(&[], &[Fast])),
    step(6, en("A GUNNER. ITS SHELLS ARE QUICK. SHOOT FIRST. SHOOT SECOND TOO."), en("DESTROY THE GUNNER"), Goal::Clear(&[], &[Power])),
    step(6, en("A HEAVY. TAKES THREE HITS AND GOES PALE AS IT HURTS. KEEP POUNDING!"), en("DESTROY THE HEAVY"), Goal::Clear(&[], &[Armor])),
    step(
        6,
        en("THREE OF THEM! ONCE THEY'RE ALL OUT, GRAB THE GRENADE. EVERY ENEMY GOES POP."),
        en("GRAB THE GRENADE"),
        Goal::Clear(&[Grenade], &[Basic, Basic, Basic]),
    ),
    step(
        6,
        en("CLOCK: GRAB IT AND THEY ALL FREEZE. THEN YOU DO THE OBVIOUS."),
        en("FREEZE THEM, FINISH THEM"),
        Goal::Clear(&[PowerKind::Clock], &[Fast, Basic, Fast]),
    ),
    step(
        7,
        en("THAT GOLD STAR IS HQ. IF IT GOES BOOM, WE GO HOME IN A BOX. A SHOVEL WALLS IT IN STEEL."),
        en("PICK UP THE SHOVEL"),
        Goal::Clear(&[Shovel], &[]),
    ),
    step(7, en("AN EXTRA TANK. DON'T GET ATTACHED. YOU'LL LOSE IT. THEY ALL DO."), en("PICK UP THE TANK"), Goal::Clear(&[Tank], &[])),
    step(
        7,
        en("FINAL EXAM! SIX TANKS ARE COMING FOR HQ. FLASHING ONES DROP GOODIES. DEFEND!"),
        en("DEFEND HQ: 6 TANKS"),
        Goal::Clear(&[], &EXAM),
    ),
    // The last line depends on how the drill went (`graduation`).
    step(7, "", en("PRESS A"), Goal::Talk),
];

pub const LOST: [&str; 6] = [
    en("MY TANK! THAT'S COMING OUT OF YOUR PAY!"),
    en("WHAT WAS THAT?! DID YOU CLOSE YOUR EYES?!"),
    en("ANOTHER ONE?! DO YOU KNOW WHAT THOSE COST?!"),
    en("SHELLS ARE FOR DODGING, RECRUIT! DODGING!"),
    en("I'VE SEEN BETTER DRIVING FROM A SHOPPING CART!"),
    en("MY GRANDMOTHER DODGES BETTER, AND SHE'S A STATUE!"),
];
pub const STUNNED: &str = en("STOP SHOOTING EACH OTHER! SAVE IT FOR THE ENEMY!");
pub const OWN_HQ: &str = en("YOU SHOT HQ?! OUR OWN HQ?! FROM THE TOP!");
pub const HQ_LOST: &str = en("THEY BLEW UP HQ! UNBELIEVABLE! FROM THE TOP!");
pub const NAG: [&str; 2] = [en("I'M NOT GETTING ANY YOUNGER, RECRUIT!"), en("ANY DAY NOW! THE WAR WON'T WAIT!")];
pub const PRAISE: [&str; 6] = [
    en("ADEQUATE."),
    en("FINE. NEXT!"),
    en("HMPF. LUCKY."),
    en("DON'T LET IT GO TO YOUR HEAD."),
    en("THAT'LL DO."),
    en("ACCEPTABLE. BARELY."),
];

/// Achievements for finishing, by how many times he got angry.
pub fn medals(anger: u32) -> &'static [&'static str] {
    if anger == 0 { &["boot_camp", "boot_camp_flawless"] } else { &["boot_camp"] }
}

/// His last words, by how many times he got angry.
pub fn graduation(anger: u32) -> &'static str {
    match anger {
        0 => en("FLAWLESS. I'M NOT CRYING, IT'S THE SMOKE. YOU'RE A TANKER NOW. DISMISSED!"),
        1..=3 => en("NOT BAD, RECRUIT. NOT GOOD, BUT NOT BAD. YOU PASS. DISMISSED!"),
        4..=8 => en("YOU PASS. BARELY. I'LL BE IN MY OFFICE, BREATHING INTO A PAPER BAG. DISMISSED!"),
        _ => en("YOU PASS, BUT ONLY BECAUSE I CAN'T TAKE ANY MORE. GET OUT OF MY SIGHT!"),
    }
}
