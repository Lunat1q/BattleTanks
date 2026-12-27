//! Gameplay numbers and pure rules. Tune here; everything is in field units (see `geom`) and seconds.

pub const PLAYER_SPEED: f32 = 48.0;
/// City Run: how fast the view may rise (units/s); twice a tank, so following never feels it, only the catch-up
/// once a boss lets go of the camera.
pub const VIEW_CATCH_UP: f32 = 2.0 * PLAYER_SPEED;
pub const START_LIVES: u32 = 2; // spare tanks, so 3 tanks in total
/// City Run districts start with one spare more: they are long and have no stage breaks.
pub const CITY_START_LIVES: u32 = START_LIVES + 1;
/// Seconds of play a player stays out before they may borrow a partner's spare tank.
pub const BORROW_WAIT: f32 = 5.0;
/// Touch controls' help (owner): a tank pushed into a wall edge slides up to this far sideways into an opening.
pub const CORNER_SLIDE: f32 = 8.0;
/// Touch controls' shell rescue: firing turns the tank to meet a shell coming at it from this close, at most once per
/// `RESCUE_GAP` seconds (owner: full aim assist would be too much).
pub const RESCUE_RANGE: f32 = 80.0;
pub const RESCUE_GAP: f32 = 15.0;
pub const EXTRA_LIFE_EVERY: u32 = 20_000;
pub const POWERUP_POINTS: u32 = 500;
/// A dropped power-up vanishes after this long (owner; the NES classic had no timer, but its next carrier replaced the
/// drop, ~7 spawns or ~20 s later). Stashes, secrets and BOOT CAMP's items stay.
pub const POWERUP_LIFE: f32 = 20.0;
/// The last seconds of `POWERUP_LIFE`: the drop blinks fast as a warning.
pub const POWERUP_WARN: f32 = 5.0;
pub const ENEMIES_PER_STAGE: usize = 20;
/// Enemies number 4, 11 and 18 carry a power-up (they flash red).
pub const BONUS_CARRIERS: [usize; 3] = [3, 10, 17];

pub const SPAWN_TIME: f32 = 1.0; // spawn twinkle before a tank becomes real

/// VERSUS NPC armies (ADR 0019): points per player, one NPC per side every `NPC_SPAWN_GAP` s with at most
/// `NPC_MAX_ALIVE` of a side on the field; every `NPC_BONUS_EVERY`th flashes and drops a power-up.
pub const ARMY_BUDGET: u32 = 20;
/// VERSUS setup choices: NPC ARMY points (0 = OFF) and ROUNDS (best of).
pub const ARMY_BUDGETS: [u32; 4] = [0, 10, 20, 30];
pub const MATCH_ROUNDS: [u32; 3] = [1, 3, 5];
pub const NPC_SPAWN_GAP: f32 = 4.0;
pub const NPC_MAX_ALIVE: usize = 4;
pub const NPC_BONUS_EVERY: usize = 4;
/// VERSUS clock: the other side (player and NPCs) stands still this long.
pub const VERSUS_FREEZE: f32 = 5.0;
/// VERSUS without armies: a power-up in the middle band this often.
pub const VERSUS_DROP_GAP: f32 = 20.0;
/// VERSUS (ADR 0022, 0023, owner): both base rings are steel for this long after a round starts (flashing brick, faster
/// towards the end), so racing to the other base first wins nothing.
pub const VERSUS_BASE_GRACE: f32 = 30.0;
/// The grace's flashes: this many a second at its start and at its end, each this long (seconds) in brick.
pub const GRACE_FLASH_RATE: (f32, f32) = (0.5, 4.0);
pub const GRACE_FLASH: f32 = 0.12;

/// AUTO army: one of each kind, cheapest first, round after round while the points last. 20 points:
/// LIGHT, SCOUT, GUNNER, HEAVY, LIGHT, SCOUT, GUNNER, LIGHT, SCOUT.
pub fn auto_army(budget: u32) -> Vec<EnemyKind> {
    let (mut army, mut left) = (Vec::new(), budget);
    loop {
        let before = army.len();
        for k in EnemyKind::ALL {
            if k.cost() <= left {
                left -= k.cost();
                army.push(k);
            }
        }
        if army.len() == before {
            return army;
        }
    }
}

/// VERSUS (ADR 0020, owner): tanks are unlimited, but the `deaths`-th loss of a round (1-based) waits longer to
/// come back: 1, 3, 5, 7, 10, 15 s, then 5 s more each time, at most 30 s. The spawn twinkle is part of it.
pub fn versus_respawn(deaths: u32) -> f32 {
    const FIRST: [f32; 6] = [1.0, 3.0, 5.0, 7.0, 10.0, 15.0];
    let n = deaths.max(1) as usize;
    FIRST.get(n - 1).copied().unwrap_or_else(|| 15.0 + 5.0 * (n - FIRST.len()) as f32).min(30.0)
}
pub const RESPAWN_SHIELD: f32 = 3.0;
pub const HELMET_SHIELD: f32 = 10.0;
pub const CLOCK_FREEZE: f32 = 10.0;
pub const SHOVEL_TIME: f32 = 20.0;
pub const PARALYZE_TIME: f32 = 3.0; // a player hit by the other player
/// An enemy holds its fire this long after turning (owner: they swung round and shot in the same instant).
pub const AIM_TIME: f32 = 0.6;
/// An enemy that runs into something stops this long (min, max) before it turns (owner: a boxed-in enemy spun and fired
/// every frame). Shorter than any `turn_gap`, so a pause never starts inside another.
pub const BLOCK_WAIT: (f32, f32) = (0.25, 0.6);
pub const SLIDE_TIME: f32 = 0.35; // keep moving this long after releasing on ice
pub const END_DELAY: f32 = 3.0; // stage won / lost -> next screen
pub const FINALE_HOLD: f32 = 2.5; // extra time with the gate open and all ten emblems lit
pub const FINALE_DELAY: f32 = END_DELAY + FINALE_HOLD;

pub const SLOW_BULLET: f32 = 140.0;
pub const FAST_BULLET: f32 = 240.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum EnemyKind {
    Basic,
    Fast,
    Power,
    Armor,
}

impl EnemyKind {
    pub const ALL: [EnemyKind; 4] = [EnemyKind::Basic, EnemyKind::Fast, EnemyKind::Power, EnemyKind::Armor];

    pub fn index(self) -> usize {
        self as usize
    }
    /// On screen, in the player's language.
    pub fn name(self) -> &'static str {
        crate::lang::t(
            [crate::lang::en("LIGHT"), crate::lang::en("SCOUT"), crate::lang::en("GUNNER"), crate::lang::en("HEAVY")][self.index()],
        )
    }
    /// VERSUS army points (ADR 0019).
    pub fn cost(self) -> u32 {
        [1, 2, 3, 5][self.index()]
    }
    pub fn speed(self) -> f32 {
        match self {
            EnemyKind::Basic => 30.0,
            EnemyKind::Fast => 54.0,
            EnemyKind::Power => 40.0,
            EnemyKind::Armor => 32.0,
        }
    }
    /// Seconds between unforced heading changes, (min, max). Scouts commit longer so they don't jitter.
    pub fn turn_gap(self) -> (f32, f32) {
        if self == EnemyKind::Fast { (1.4, 4.0) } else { (0.8, 3.0) }
    }
    pub fn bullet_speed(self) -> f32 {
        match self {
            EnemyKind::Basic | EnemyKind::Fast => SLOW_BULLET,
            EnemyKind::Power => FAST_BULLET,
            EnemyKind::Armor => 190.0,
        }
    }
    pub fn hp(self) -> u32 {
        if self == EnemyKind::Armor { 3 } else { 1 }
    }
    pub fn points(self) -> u32 {
        (self.index() as u32 + 1) * 100
    }
}

/// Highest star level. Level 4 keeps level 3's gun, drives over water and works as armour.
pub const MAX_LEVEL: u8 = 4;
pub const SWIM_LEVEL: u8 = 4;
/// A hit on level-4 armour: this long blinking and untouchable, then the stars drop as if the tank were lost.
pub const ARMOUR_TIME: f32 = 3.0;

/// Does an enemy hit cost this player's stars instead of the tank?
pub fn armour_holds(level: u8) -> bool {
    level >= MAX_LEVEL
}

/// EASY MODE: spare tanks added at the start of a classic run or a district try.
pub const EASY_EXTRA_LIVES: u32 = 2;

/// Shield after (re)spawning; EASY MODE doubles it so a fresh tank isn't shot at the spawn.
pub fn respawn_shield(easy: bool) -> f32 {
    if easy { RESPAWN_SHIELD * 2.0 } else { RESPAWN_SHIELD }
}

/// Star level after losing a tank (or spending level-4 armour): back to 0, or one star less in EASY MODE.
pub fn level_after_loss(level: u8, easy_mode: bool) -> u8 {
    if easy_mode { level.saturating_sub(1) } else { 0 }
}

/// What a player's gun can do at a star level (0..=MAX_LEVEL).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct GunStats {
    pub bullet_speed: f32,
    pub max_bullets: usize,
    /// Breaks steel, digs twice as deep into bricks, and cuts the first trees it flies into.
    pub power: bool,
}

pub fn player_gun(level: u8) -> GunStats {
    match level {
        0 => GunStats { bullet_speed: SLOW_BULLET, max_bullets: 1, power: false },
        1 => GunStats { bullet_speed: FAST_BULLET, max_bullets: 1, power: false },
        2 => GunStats { bullet_speed: FAST_BULLET, max_bullets: 2, power: false },
        _ => GunStats { bullet_speed: FAST_BULLET, max_bullets: 2, power: true },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PowerKind {
    Helmet,
    Clock,
    Shovel,
    Star,
    Grenade,
    Tank,
}

impl PowerKind {
    pub const ALL: [PowerKind; 6] =
        [PowerKind::Helmet, PowerKind::Clock, PowerKind::Shovel, PowerKind::Star, PowerKind::Grenade, PowerKind::Tank];
}

/// City Run: what an enemy is beyond its `EnemyKind` (which still sets speed and bullet).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Rank {
    Normal,
    /// Bastion gun on a fortress wall: never moves, aims at the nearest player.
    Turret,
    /// Big tank mid-district; the camera waits until it's dead.
    Mini,
    /// District boss at the top of the map; killing it clears the district.
    Boss,
    /// Gun the boss calls in (`game::boss`): never moves, fires all four ways at once, falls with the boss.
    Sentry,
}

/// Seconds a district boss stands still with the firing lanes lit before a volley.
pub const BOSS_CHARGE: f32 = 1.2;

/// Seconds between a district boss's barrages: more often further in, and in a rage (`BossKit::rage`) even more.
pub fn boss_barrage_gap(d: usize, rage: bool) -> f32 {
    (8.0 - 0.35 * d.min(10) as f32) * if rage { RAGE_GAP } else { 1.0 }
}

/// One charge has one source. Hunt chooses the boss axis closest to a player.
/// Edge attacks lock onto the nearest player's position when the charge starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strike {
    Cross,
    Row,
    Column,
    Hunt,
    FromLeft,
    FromTop,
    FromTopLeft,
    FromBottomRight,
}

impl Strike {
    pub fn artillery(self) -> bool {
        matches!(self, Strike::FromLeft | Strike::FromTop | Strike::FromTopLeft | Strike::FromBottomRight)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BossKit {
    pub cycle: &'static [Strike],
    /// District 3 on: only volleys from the boss echo.
    pub echo: bool,
    /// District 5 on: at 1/3 HP it drives faster and barrages more often.
    pub rage: bool,
    /// District 7 on: at 1/2 HP it raises a brick ring round itself, once.
    pub fortify: bool,
    /// Extra rest before artillery, as a share of the whole cycle (Goliath, owner: 30 % longer between strikes).
    pub artillery_rest: f32,
}

impl BossKit {
    /// Seconds one round of the cycle takes with `gap` s of rest after each attack, `artillery_rest` left out.
    fn round(&self, gap: f32) -> f32 {
        self.cycle.iter().map(|s| gap + BOSS_CHARGE + if self.echo && !s.artillery() { BOSS_ECHO } else { 0.0 }).sum()
    }

    /// Seconds of rest before attack `next` of the cycle.
    pub fn rest(&self, next: usize, gap: f32) -> f32 {
        gap + if self.cycle[next % self.cycle.len()].artillery() { self.artillery_rest * self.round(gap) } else { 0.0 }
    }
}

pub fn boss_kit(d: usize) -> BossKit {
    use Strike::*;
    let cycle: &[Strike] = match d {
        2 => &[Hunt, Cross],                                 // Jackal
        3 => &[Row, Cross],                                  // Manta
        4 => &[Column, Cross],                               // Ram
        6 => &[Row, Column, Cross],                          // Dredger
        7 => &[FromTop, Cross],                              // Lancer
        8 => &[FromLeft, Cross, FromTop, Cross],             // Viper
        9 => &[FromTopLeft, Cross],                          // Goliath
        10 => &[Cross, FromBottomRight, Cross, FromTopLeft], // Overlord
        _ => &[Cross],                                       // Anvil, Twin Fang (with echo)
    };
    BossKit { cycle, echo: d >= 3, rage: d >= 5, fortify: d >= 7, artillery_rest: if d == 9 { 0.3 } else { 0.0 } }
}

/// How a district boss drives between its attacks: weights for the spots it can shoot from (`boss::drive`), in units
/// of distance.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BossStyle {
    /// Distance it likes to keep to its target.
    pub range: f32,
    /// Weight of the way there: low roams, high takes the nearest spot.
    pub travel: f32,
    /// Pull to the middle of the arena, and against changing its height (it strafes).
    pub home: f32,
    pub lateral: f32,
    /// Shies away from spots a player already aims at.
    pub flank: f32,
    /// Dice on every spot.
    pub noise: f32,
    /// Seconds it sticks to a spot in all, and how long of that it may stand still to shoot.
    pub keep: f32,
    pub hold: f32,
    /// Leaves the line of fire after `BOSS_EVADE_HITS`.
    pub evade: bool,
    /// Takes the players in turn instead of the nearest one.
    pub switch: bool,
    /// Cost of a cell with brick under it (open ground 3; the crushing itself makes it 4).
    pub crush: u32,
}

/// Hits a boss takes on one spot before it evades.
pub const BOSS_EVADE_HITS: u32 = 5;
/// A boss driving through brick crushes it at this share of its speed.
pub const CRUSH_SPEED: f32 = 0.75;

/// `picks`: spots it has picked so far (Overlord goes through three tempers).
pub fn boss_style(d: usize, picks: u8) -> BossStyle {
    let pursue = BossStyle {
        range: 56.0,
        travel: 0.5,
        home: 0.0,
        lateral: 0.0,
        flank: 0.0,
        noise: 12.0,
        keep: 5.0,
        hold: 1.2,
        evade: false,
        switch: false,
        crush: 6,
    };
    let flank = BossStyle { range: 72.0, travel: 0.3, flank: 90.0, keep: 3.5, hold: 1.0, evade: true, ..pursue };
    let strafe = BossStyle { range: 120.0, lateral: 0.8, evade: true, hold: 1.0, ..pursue };
    match d {
        2 => flank,                                                                                // Jackal
        3 => strafe,                                                                               // Manta
        4 => BossStyle { range: 40.0, crush: 4, hold: 0.9, ..pursue },                             // Ram
        5 => BossStyle { range: 80.0, switch: true, keep: 3.5, hold: 1.0, ..pursue },              // Twin Fang
        6 => BossStyle { range: 88.0, home: 1.2, ..pursue },                                       // Dredger
        7 => BossStyle { range: 150.0, evade: true, ..pursue },                                    // Lancer
        8 => BossStyle { range: 80.0, noise: 110.0, keep: 3.0, hold: 0.9, evade: true, ..pursue }, // Viper
        9 => BossStyle { range: 48.0, travel: 0.8, keep: 6.0, hold: 1.6, ..pursue },               // Goliath
        10 => [pursue, flank, strafe][picks as usize % 3],                                         // Overlord
        _ => pursue,                                                                               // Anvil
    }
}

/// Seconds from a boss barrage to its echo.
pub const BOSS_ECHO: f32 = 0.5;
/// A raging boss: barrage gap and speed factors.
pub const RAGE_GAP: f32 = 0.6;
pub const RAGE_SPEED: f32 = 1.5;

/// A boss's HP phase: 0 full, 1 at 2/3 (sentries), 2 at 1/2 (fortify), 3 at 1/3 (rage).
pub fn boss_phase(hp: u32, max: u32) -> u8 {
    match hp {
        h if h * 3 <= max => 3,
        h if h * 2 <= max => 2,
        h if h * 3 <= max * 2 => 1,
        _ => 0,
    }
}

/// Sentries a district boss keeps up once it is down to 2/3 HP.
pub fn sentry_cap(d: usize) -> usize {
    if d == 9 { 1 } else { 1 + d / 5 }
}

/// Seconds between a boss's sentry calls when it has its own clock for them; `None`: one after every red barrage.
/// Goliath (owner): half as long again as the 12.6 s its red barrages used to be apart (less in a rage).
pub fn sentry_wait(d: usize, gap: f32) -> Option<f32> {
    (d == 9).then(|| 1.5 * boss_kit(d).round(gap))
}

impl Rank {
    /// Side of the square hit box in field units.
    pub fn size(self) -> f32 {
        match self {
            Rank::Normal | Rank::Turret | Rank::Sentry => 16.0,
            Rank::Mini => 24.0,
            Rank::Boss => 32.0,
        }
    }
    /// Hit points in district `d` (1-based) against `players`; `Normal` uses the kind's own HP. Only the boss is
    /// tougher against two.
    pub fn hp(self, kind: EnemyKind, d: usize, players: usize) -> u32 {
        let d = d as u32;
        match self {
            Rank::Normal => kind.hp(),
            Rank::Turret => 2 + d / 3,
            Rank::Mini => 8 + d,
            Rank::Boss => {
                let hp = 28 + 4 * d;
                // Overlord 30 % on top (owner: the last boss was way too easy).
                let hp = if d == 10 { hp * 13 / 10 } else { hp };
                hp * if players > 1 { 3 } else { 2 } / 2
            }
            Rank::Sentry => 2 + d / 4,
        }
    }
    pub fn points(self, kind: EnemyKind) -> u32 {
        match self {
            Rank::Normal => kind.points(),
            Rank::Turret => 500,
            Rank::Mini => 1000,
            Rank::Boss => 5000,
            Rank::Sentry => 200,
        }
    }
    pub fn speed(self, kind: EnemyKind) -> f32 {
        match self {
            Rank::Normal => kind.speed(),
            Rank::Turret | Rank::Sentry => 0.0,
            Rank::Mini => 34.0,
            Rank::Boss => 26.0,
        }
    }
    /// Bullets it may have in flight.
    pub fn max_bullets(self) -> usize {
        match self {
            Rank::Normal | Rank::Turret | Rank::Sentry => 1,
            Rank::Mini => 2,
            Rank::Boss => 3,
        }
    }
    /// Seconds between shots, (min, max): later districts shoot more often.
    pub fn fire_gap(self, d: usize) -> (f32, f32) {
        let k = 1.0 - d.min(10) as f32 * 0.04;
        match self {
            Rank::Normal => (0.4, 1.6),
            Rank::Turret => (0.9 * k, 2.2 * k),
            Rank::Mini => (0.35 * k, 1.0 * k),
            Rank::Boss => (0.25 * k, 0.7 * k),
            Rank::Sentry => (1.6 * k, 2.6 * k),
        }
    }
}

pub const CITY_DISTRICTS: usize = 10;
/// Every Nth enemy placed in a district carries a power-up.
pub const CITY_BONUS_EVERY: usize = 5;

/// Seconds between City Run reinforcements from the top of the view.
pub fn reinforce_interval(district: usize, players: usize) -> f32 {
    (7.0 - district as f32 * 0.35 - players.saturating_sub(1) as f32 * 1.0).max(2.5)
}

/// Extra lives earned by going from `old` to `new` points.
pub fn extra_lives(old: u32, new: u32) -> u32 {
    new / EXTRA_LIFE_EVERY - old / EXTRA_LIFE_EVERY
}

/// Seconds between enemy spawns: faster on later stages and with two players.
pub fn spawn_interval(stage: usize, players: usize) -> f32 {
    let base = 3.2 - stage as f32 * 0.06 - (players.saturating_sub(1)) as f32 * 0.4;
    base.max(1.0)
}

/// Fastest possible classic stage clear, in tenths of a second: the 20th enemy spawns 19 intervals in and becomes
/// real after its twinkle. Integer maths (same formula as `spawn_interval`) so the score server gets the same number.
pub fn fastest_clear_tenths(stage: usize, players: usize) -> u32 {
    let interval = (320 - 6 * stage as i64 - 40 * (players.max(1) as i64 - 1)).max(100); // hundredths
    (19 * interval / 10) as u32 + (SPAWN_TIME * 10.0) as u32
}

/// Par = fastest clear + this; every second under par is worth `TIME_BONUS_PER_SEC`.
pub const PAR_MARGIN_TENTHS: u32 = 1200;
pub const TIME_BONUS_PER_SEC: u32 = 20;

/// Classic stage clear bonus for a clear in `tenths`, rounded down to tens; each player gets it.
pub fn time_bonus(stage: usize, players: usize, tenths: u32) -> u32 {
    let par = fastest_clear_tenths(stage, players) + PAR_MARGIN_TENTHS;
    par.saturating_sub(tenths) * TIME_BONUS_PER_SEC / 100 * 10
}

/// Enemies allowed on the field at once.
// ponytail: 4 like the classic for 1P; 6 for 2P so co-op stays busy. Tune on the couch.
pub fn max_enemies(players: usize) -> usize {
    if players >= 2 { 6 } else { 4 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_life_on_each_threshold() {
        assert_eq!(extra_lives(19_900, 20_000), 1);
        assert_eq!(extra_lives(19_900, 40_100), 2);
        assert_eq!(extra_lives(20_000, 20_400), 0);
    }

    #[test]
    fn guns_grow_with_level() {
        assert_eq!(player_gun(0).max_bullets, 1);
        assert!(player_gun(1).bullet_speed > player_gun(0).bullet_speed);
        assert_eq!(player_gun(2).max_bullets, 2);
        assert!(player_gun(3).power && player_gun(MAX_LEVEL).power && player_gun(9).power);
    }

    #[test]
    fn losing_a_tank_costs_stars() {
        assert!(armour_holds(MAX_LEVEL) && !armour_holds(3));
        assert_eq!(level_after_loss(MAX_LEVEL, false), 0);
        assert_eq!(level_after_loss(MAX_LEVEL, true), 3, "EASY MODE costs one star");
        assert_eq!(level_after_loss(0, true), 0);
        assert!(respawn_shield(true) > respawn_shield(false));
    }

    #[test]
    fn spawn_interval_has_a_floor() {
        assert!(spawn_interval(1, 1) > spawn_interval(1, 2));
        assert_eq!(spawn_interval(500, 2), 1.0);
    }

    #[test]
    fn time_bonus_rewards_fast_clears() {
        let fastest = fastest_clear_tenths(1, 1);
        assert!(((19.0 * spawn_interval(1, 1) + SPAWN_TIME) * 10.0 - fastest as f32).abs() < 1.0);
        assert_eq!(fastest_clear_tenths(999, 2), 200, "floor of 1 s per spawn");
        assert_eq!(time_bonus(1, 1, fastest), 2400);
        assert_eq!(time_bonus(1, 1, fastest + 605), 1190, "60.5 s slower");
        assert_eq!(time_bonus(1, 1, fastest + PAR_MARGIN_TENTHS), 0);
        assert_eq!(time_bonus(1, 1, 99_999), 0);
        // Same vector as the score server's RunRulesTests.Shares_its_numbers_with_the_game (score_server repo).
        assert_eq!((fastest_clear_tenths(7, 2), time_bonus(7, 2, 1500)), (462, 320));
    }

    #[test]
    fn each_district_has_its_own_attack_rhythm() {
        for d in 1..=CITY_DISTRICTS {
            let k = boss_kit(d);
            assert!(k.cycle.contains(&Strike::Cross));
            assert!((1..d).all(|other| boss_kit(other) != k));
            assert_eq!((k.echo, k.rage, k.fortify), (d >= 3, d >= 5, d >= 7));
        }
        assert!(boss_barrage_gap(10, true) > 2.0 * BOSS_CHARGE, "time to shoot back between barrages");
        // Goliath's artillery: 30 % longer from strike to strike, its other rest unchanged.
        let (k, gap) = (boss_kit(9), boss_barrage_gap(9, false));
        let every = k.rest(0, gap) + k.rest(1, gap) + 2.0 * BOSS_CHARGE + BOSS_ECHO;
        assert!((every - 1.3 * 12.6).abs() < 0.01 && k.rest(1, gap) == gap, "{every}");
        assert!((sentry_wait(9, gap).unwrap() - 1.5 * 12.6).abs() < 0.01);
        assert_eq!([8, 9, 10].map(sentry_cap), [2, 1, 3]);
        assert_eq!([30, 20, 15, 10, 1].map(|h| boss_phase(h, 30)), [0, 1, 2, 3, 3]);
    }

    #[test]
    fn bosses_grow_with_the_district() {
        let boss = |d, players| Rank::Boss.hp(EnemyKind::Power, d, players);
        assert_eq!([boss(1, 1), boss(1, 2), boss(10, 1), boss(10, 2)], [32, 48, 88, 132]);
        assert_eq!(Rank::Mini.hp(EnemyKind::Armor, 3, 1), Rank::Mini.hp(EnemyKind::Armor, 3, 2));
        assert!(Rank::Mini.hp(EnemyKind::Armor, 1, 1) > EnemyKind::Armor.hp());
        assert_eq!(Rank::Normal.hp(EnemyKind::Armor, 9, 2), 3);
        assert_eq!(Rank::Turret.speed(EnemyKind::Power), 0.0);
        assert!(Rank::Boss.fire_gap(10).1 < Rank::Boss.fire_gap(1).1);
        assert!(reinforce_interval(1, 1) > reinforce_interval(10, 2));
        assert_eq!(reinforce_interval(100, 2), 2.5);
    }

    #[test]
    fn enemy_points_and_hp() {
        assert_eq!(EnemyKind::Basic.points(), 100);
        assert_eq!(EnemyKind::Armor.points(), 400);
        assert_eq!(EnemyKind::Armor.hp(), 3);
    }

    #[test]
    fn scouts_are_quick_but_not_twitchy() {
        let fastest = EnemyKind::ALL.iter().max_by(|a, b| a.speed().total_cmp(&b.speed())).unwrap();
        assert_eq!(*fastest, EnemyKind::Fast);
        assert!(EnemyKind::Fast.speed() < 1.2 * PLAYER_SPEED, "a player can still chase one down");
        assert!(EnemyKind::Fast.turn_gap().0 > EnemyKind::Basic.turn_gap().0);
    }
}
