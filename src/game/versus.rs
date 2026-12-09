//! VERSUS (ADR 0019, 0020): two players, two bases, one point-symmetric map. Player 1 defends the bottom base,
//! player 2 the top one. Tanks are unlimited, but each loss waits longer to come back; a round ends when a base
//! falls. A match counts round wins. Each player may bring an NPC army (`Armies`) that drips onto the field from
//! their back corners and fights for their side.

use super::*;
use crate::geom::{overlaps, rect_at};
use crate::rng::Rng;
use crate::rules::EnemyKind;
use crate::terrain::Tile;

// Spots by side on a square field `field` units wide (`FIELD`, or twice that for LARGE; ADR 0023): player 1's as in
// classic, player 2's turned 180 degrees.

/// Base centres: the middle of each back row.
pub fn bases(field: f32) -> [Vec2; 2] {
    let b = Vec2::new(field / 2.0, 8.0);
    [b, Vec2::splat(field) - b]
}

/// Each player starts beside their own base (player 1 two tiles left of it, the classic spot), facing the other.
pub fn spawns(field: f32) -> [(Vec2, Dir); 2] {
    let s = Vec2::new(field / 2.0 - 32.0, 8.0);
    [(s, Dir::Up), (Vec2::splat(field) - s, Dir::Down)]
}

/// NPCs enter in the two corners of their side's back row, in turn.
pub fn npc_spawns(field: f32) -> [[Vec2; 2]; 2] {
    let (a, b) = (Vec2::new(8.0, 8.0), Vec2::new(field - 8.0, 8.0));
    let f = Vec2::splat(field);
    [[a, b], [f - a, f - b]]
}

/// The match: its setup (VERSUS SETUP, the draft) and the rounds so far.
#[derive(Resource, Default)]
pub struct Match {
    /// Rounds won per player.
    pub wins: [u32; 2],
    /// Rounds played, the one on the field included.
    pub round: usize,
    /// The last round: its winner, `None` for a draw.
    pub last: Option<usize>,
    /// NPC army points per player (0 = no armies: a plain duel with timed power-ups).
    pub budget: u32,
    /// Best of this many rounds.
    pub rounds: u32,
    /// The map, 1-based among the maps of its size; 0 = RANDOM, a new one each round.
    pub map: usize,
    /// LARGE: a field twice as wide and tall (ADR 0023), seen zoomed out.
    pub large: bool,
    /// Each player's drafted army (empty without armies).
    pub armies: [Vec<EnemyKind>; 2],
}

impl Match {
    /// A new match, both armies AUTO until the draft says otherwise.
    pub fn new(map: usize, budget: u32, rounds: u32) -> Self {
        let auto = rules::auto_army(budget);
        Match { round: 1, budget, rounds, map, armies: [auto.clone(), auto], ..default() }
    }

    /// Once the match is decided (a majority of `rounds` won, or every round played): `Some(winner)`,
    /// `Some(None)` for a drawn match. Drawn rounds count as played but win nothing.
    pub fn result(&self) -> Option<Option<usize>> {
        let [a, b] = self.wins;
        let need = self.rounds / 2 + 1;
        (a >= need || b >= need || self.round >= self.rounds as usize).then(|| match a.cmp(&b) {
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Equal => None,
        })
    }

    /// Same setup and armies, scores back to nothing.
    pub fn rematch(&mut self) {
        (self.wins, self.round, self.last) = ([0; 2], 1, None);
    }

    /// The next round's map: the chosen one, or for RANDOM any of them.
    pub fn pick_map(&self, rng: &mut Rng) -> usize {
        if self.map > 0 { self.map } else { 1 + rng.below(crate::versus_map::count(self.large) as u32) as usize }
    }
}

/// One side's NPC army this round.
#[derive(Default)]
pub struct Army {
    /// Spawn order (the army shuffled by the gameplay `Rng`, so LAN peers agree).
    pub roster: Vec<EnemyKind>,
    pub next: usize,
    /// Seconds to the next NPC.
    pub timer: f32,
    /// Which back corner is next.
    pub point: usize,
}

/// Both armies, plus the timed power-up clock when there are none.
#[derive(Resource, Default)]
pub struct Armies {
    pub sides: [Army; 2],
    pub drop_in: f32,
}

impl Armies {
    /// The round's armies: each player's drafted army, shuffled.
    pub fn new(armies: &[Vec<EnemyKind>; 2], rng: &mut Rng) -> Self {
        let mut army = |side: usize| {
            let mut roster = armies[side].clone();
            rng.shuffle(&mut roster);
            Army { roster, ..default() }
        };
        Armies { sides: [army(0), army(1)], drop_in: rules::VERSUS_DROP_GAP }
    }
}

/// Is the `n`th NPC (0-based) of a side a power-up carrier? Every 4th, as in classic.
pub fn carrier(n: usize) -> bool {
    (n + 1).is_multiple_of(rules::NPC_BONUS_EVERY)
}

/// Each side's next NPC every `NPC_SPAWN_GAP` s while fewer than `NPC_MAX_ALIVE` of it are on the field, in a free
/// back corner; without armies, a power-up in the middle band every `VERSUS_DROP_GAP` s.
pub fn spawn_npcs(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<StageRun>,
    session: Res<Session>,
    armies: Option<ResMut<Armies>>,
    tanks: Query<(&Transform, &Tank)>,
    terrain: Res<crate::terrain::Terrain>,
    mut rng: ResMut<Rng>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Some(mut armies) = armies.filter(|_| session.mode == Mode::Versus && run.phase == Phase::Play) else { return };
    let dt = time.delta_secs();
    if armies.sides.iter().all(|a| a.roster.is_empty()) {
        armies.drop_in -= dt;
        if armies.drop_in <= 0.0 {
            armies.drop_in = rules::VERSUS_DROP_GAP;
            let pos = super::powerup::middle_spot(&mut rng, &terrain);
            let kind = rng.pick(&rules::PowerKind::ALL);
            commands.spawn((PowerUp(kind), Transform::from_translation(pos.extend(0.0)), DespawnOnExit(Screen::Stage)));
            sfx.write(Sfx::PowerAppear);
        }
        return;
    }
    for side in 0..2 {
        let army = &mut armies.sides[side];
        if army.next >= army.roster.len() {
            continue;
        }
        army.timer -= dt;
        let alive = tanks.iter().filter(|(_, t)| t.team == Team::Npc(side)).count();
        if army.timer > 0.0 || alive >= rules::NPC_MAX_ALIVE {
            continue;
        }
        let pos = npc_spawns(terrain.width())[side][army.point % 2];
        army.point += 1;
        if tanks.iter().any(|(tf, t)| overlaps(rect_at(pos, 16.0), rect_at(tf.translation.xy(), t.size))) {
            continue; // occupied: the other corner next frame
        }
        let kind = army.roster[army.next];
        let e = super::stage::spawn_enemy(&mut commands, kind, rules::Rank::Normal, pos, carrier(army.next), 0, &mut rng);
        commands.entity(e).insert(Tank::new(Team::Npc(side), spawns(terrain.width())[side].1, rules::Rank::Normal.speed(kind)));
        army.next += 1;
        army.timer = rules::NPC_SPAWN_GAP;
    }
}

/// The base rings `clock` seconds into a round's play (ADR 0023, owner): steel for `VERSUS_BASE_GRACE` s, flashing
/// brick for `GRACE_FLASH` s at a rate rising from `GRACE_FLASH_RATE.0` to `.1` a second, so the end is plain to see;
/// `None` once the bases are open. Each steel phase rebuilds the ring (as the shovel does), and a flash is too short
/// to shoot through two brick rows and the base.
pub fn grace_ring(clock: f32) -> Option<Tile> {
    let total = rules::VERSUS_BASE_GRACE;
    if clock >= total {
        return None;
    }
    let (r0, r1) = rules::GRACE_FLASH_RATE;
    let rate = r0 + (r1 - r0) * clock / total;
    // Flashes so far: the rate, rising evenly, integrated over the time played.
    let flashes = r0 * clock + (r1 - r0) * clock * clock / (2.0 * total);
    Some(if flashes.fract() > 1.0 - rules::GRACE_FLASH * rate { Tile::Brick } else { Tile::Steel })
}

/// The round is over once a base has fallen: `Some(winner)`, `Some(None)` for a draw (both on the same tick),
/// `None` while it goes on.
pub fn outcome(base_alive: [bool; 2]) -> Option<Option<usize>> {
    match base_alive {
        [true, true] => None,
        [false, false] => Some(None),
        [alive0, _] => Some(Some(usize::from(!alive0))),
    }
}

/// A fresh round: no losses yet, star level 0.
pub fn reset_slots(session: &mut Session) {
    for s in session.slots.iter_mut().flatten() {
        let device = s.device;
        *s = Slot::new(device);
    }
}

/// A lost tank: the player waits out `rules::versus_respawn` (the spawn twinkle included) instead of using a spare.
pub fn lost_tank(slot: &mut Slot) {
    slot.deaths += 1;
    slot.out = true;
    slot.out_wait = rules::versus_respawn(slot.deaths) - rules::SPAWN_TIME;
}

/// A player whose wait is over comes back beside their base (`out_wait` counts down in `stage::borrow_life`).
pub fn respawn(mut commands: Commands, mut session: ResMut<Session>, run: Res<StageRun>, terrain: Res<crate::terrain::Terrain>) {
    if session.mode != Mode::Versus || run.phase != Phase::Play {
        return;
    }
    for (p, slot) in session.slots.iter_mut().enumerate() {
        if let Some(s) = slot.as_mut().filter(|s| s.out && s.out_wait <= 0.0) {
            s.out = false;
            let (at, facing) = spawns(terrain.width())[p];
            super::stage::spawn_player(&mut commands, p, s.level, at, facing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::FIELD;

    #[test]
    fn a_round_goes_to_whoever_still_has_a_base() {
        assert_eq!(outcome([true, true]), None);
        assert_eq!(outcome([false, true]), Some(Some(1)), "player 1's base fell");
        assert_eq!(outcome([true, false]), Some(Some(0)));
        assert_eq!(outcome([false, false]), Some(None), "both on one tick: a draw");
    }

    #[test]
    fn each_loss_waits_longer_and_nobody_runs_out() {
        let mut s = Slot::new(crate::input::Device::KeysLeft);
        let waits: Vec<f32> = (0..9)
            .map(|_| {
                lost_tank(&mut s);
                s.out_wait + rules::SPAWN_TIME
            })
            .collect();
        assert_eq!(waits, [1.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 25.0, 30.0]);
        lost_tank(&mut s);
        assert_eq!(s.out_wait + rules::SPAWN_TIME, 30.0, "capped");
        assert_eq!(s.lives, rules::START_LIVES, "no spares spent");
    }

    #[test]
    fn armies_spend_the_budget_and_flash_every_fourth() {
        use EnemyKind::*;
        assert_eq!(rules::auto_army(20), [Basic, Fast, Power, Armor, Basic, Fast, Power, Basic, Fast]);
        assert_eq!(rules::auto_army(20).iter().map(|k| k.cost()).sum::<u32>(), 20);
        for budget in [0, 1, 10, 30] {
            let spent: u32 = rules::auto_army(budget).iter().map(|k| k.cost()).sum();
            assert_eq!(spent, budget, "budget {budget}");
        }
        let a = Armies::new(&Match::new(1, 20, 3).armies, &mut Rng::new(7));
        let mut sorted = a.sides[0].roster.clone();
        sorted.sort_by_key(|k| k.index());
        let mut auto = rules::auto_army(20);
        auto.sort_by_key(|k| k.index());
        assert_eq!(sorted, auto, "shuffled, same army");
        assert_eq!((0..9).filter(|&n| carrier(n)).collect::<Vec<_>>(), [3, 7]);
        assert_eq!(Team::Npc(1).side(), Team::Player(1).side());
    }

    #[test]
    fn a_match_is_best_of_its_rounds() {
        let mut m = Match::new(0, 0, 3);
        let play = |m: &mut Match, winner: Option<usize>| {
            if let Some(w) = winner {
                m.wins[w] += 1;
            }
            let r = m.result();
            m.round += 1;
            r
        };
        assert_eq!(play(&mut m, Some(0)), None);
        assert_eq!(play(&mut m, Some(0)), Some(Some(0)), "2 of 3: decided early");
        m.rematch();
        assert_eq!((m.wins, m.round, m.armies[0].len()), ([0; 2], 1, 0));
        assert_eq!(play(&mut m, None), None);
        assert_eq!(play(&mut m, Some(1)), None);
        assert_eq!(play(&mut m, None), Some(Some(1)), "every round played: most wins");
        let mut one = Match::new(2, 20, 1);
        assert_eq!(play(&mut one, None), Some(None), "a drawn single round draws the match");
        assert_eq!(one.armies[1], rules::auto_army(20));
        let mut rng = Rng::new(3);
        assert_eq!(one.pick_map(&mut rng), 2);
        assert!((0..20).all(|_| (1..=crate::versus_map::count(false)).contains(&Match::new(0, 0, 1).pick_map(&mut rng))));
        let large = Match { large: true, ..Match::new(0, 0, 1) };
        assert!((0..20).all(|_| (1..=crate::versus_map::count(true)).contains(&large.pick_map(&mut rng))));
    }

    #[test]
    fn the_rings_stay_steel_through_the_grace_flashing_faster_towards_its_end() {
        let total = rules::VERSUS_BASE_GRACE;
        let samples = |from: f32, to: f32| (0..1000).map(move |i| grace_ring(from + (to - from) * i as f32 / 1000.0));
        assert_eq!(grace_ring(0.0), Some(Tile::Steel), "steel from the first moment");
        assert_eq!(grace_ring(total), None, "then the bases are open");
        let brick = |from, to| samples(from, to).filter(|t| *t == Some(Tile::Brick)).count();
        let flips = |from, to| samples(from, to).collect::<Vec<_>>().windows(2).filter(|w| w[0] != w[1]).count();
        assert!(brick(0.0, 5.0) < 100, "mostly steel early: {}", brick(0.0, 5.0));
        assert!(flips(0.0, 5.0) < flips(total - 5.0, total), "blinks faster at the end");
        assert!(flips(0.0, 5.0) >= 2, "but it does blink early on");
        // No flash is long enough to shoot through: under 0.13 s of brick in a row anywhere.
        let mut run = 0.0f32;
        let mut longest = 0.0f32;
        for i in 0..30000 {
            let t = i as f32 * total / 30000.0;
            run = if grace_ring(t) == Some(Tile::Brick) { run + total / 30000.0 } else { 0.0 };
            longest = longest.max(run);
        }
        assert!(longest < 0.13, "longest flash {longest}");
    }

    #[test]
    fn sides_mirror_each_other() {
        for field in [FIELD, 2.0 * FIELD] {
            let f = Vec2::splat(field);
            for (a, b) in npc_spawns(field)[0].iter().zip(npc_spawns(field)[1]) {
                assert_eq!(*a, f - b);
            }
            for side in 0..2 {
                assert_eq!(spawns(field)[side].0, f - spawns(field)[1 - side].0);
                assert_eq!(bases(field)[side], f - bases(field)[1 - side]);
            }
            let t = crate::terrain::Terrain::sized((field / 4.0) as usize, (field / 4.0) as usize);
            assert_eq!(bases(field)[0], t.base_pos(), "the base sits in its ring");
        }
        assert_eq!(spawns(FIELD)[0].0, super::super::stage::PLAYER_SPAWNS[0]);
        assert_eq!(bases(FIELD)[0], super::super::stage::BASE_POS);
        assert_eq!(bases(2.0 * FIELD)[1], Vec2::new(208.0, 408.0), "LARGE: top middle of a 416 field");
    }
}
