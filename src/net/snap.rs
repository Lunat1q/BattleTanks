//! The live stage as bytes. Both machines hash it every few ticks; when the hashes differ, both load the host's
//! copy after the same tick (`net::lockstep`). Loading respawns every simulated entity in the snapshot's order, so
//! the two worlds also iterate alike again. Outside a stage it is just the screen and the session, enough to notice
//! that two machines are on different screens (which a snapshot can't fix: the session ends).

use super::wire::{R, W, index};
use crate::city_map::Spawn;
use crate::game::city::CityRun;
use crate::game::versus::{Armies, Match};
use crate::game::*;
use crate::geom::Dir;
use crate::input::Device;
use crate::rng::Rng;
use crate::rules::{EnemyKind, GunStats, PowerKind, Rank};
use crate::terrain::{Terrain, Tile};
use bevy::prelude::*;

/// Keep existing wire IDs stable. A new menu needs its own ID even though only stages can be restored.
fn screen_id(screen: Screen) -> u8 {
    match screen {
        Screen::Title => 0,
        Screen::Stage => 1,
        Screen::Results => 2,
        Screen::GameOver => 3,
        Screen::Settings => 4,
        Screen::CityMap => 5,
        Screen::Board => 6,
        Screen::HiScores => 7,
        Screen::Lan => 8,
        Screen::Achievements => 9,
        Screen::Unlocks => 10,
        Screen::VersusResults => 11,
        Screen::VersusSetup => 12,
        Screen::Draft => 13,
        Screen::Play => 14,
        Screen::StageSelect => 15,
        Screen::Controls => 16,
        Screen::Bunker => 17,
    }
}

const RANKS: [Rank; 5] = [Rank::Normal, Rank::Turret, Rank::Mini, Rank::Boss, Rank::Sentry];
const PHASES: [Phase; 4] = [Phase::Intro, Phase::Play, Phase::Won, Phase::Lost];
const MODES: [Mode; 4] = [Mode::Classic, Mode::City, Mode::Versus, Mode::Drill];
/// No entity (a dead bullet owner, no boss yet).
const NONE: u32 = u32::MAX;

pub fn hash(world: &mut World) -> u64 {
    super::wire::fnv(&take(world))
}

/// The screen, the session and, on a live stage, everything the simulation reads.
pub fn take(world: &mut World) -> Vec<u8> {
    let mut w = W::default();
    let screen = *world.resource::<State<Screen>>().get();
    w.u8(screen_id(screen));
    put_session(&mut w, world.resource::<Session>());
    if screen != Screen::Stage || !world.contains_resource::<StageRun>() || !world.contains_resource::<Terrain>() {
        return w.0;
    }
    let mut q = world.query::<(Entity, &NetId)>();
    let mut ents: Vec<(NetId, Entity)> = q.iter(world).map(|(e, id)| (*id, e)).collect();
    ents.sort();
    let slot = |e: Entity| ents.iter().position(|(_, x)| *x == e).map_or(NONE, |i| i as u32);

    w.u64(world.resource::<Rng>().0).bool(world.resource::<Paused>().0).f32(world.resource::<View>().bottom);
    put_run(&mut w, world.resource::<StageRun>());
    let t = world.resource::<Terrain>();
    w.usize(t.cols).usize(t.rows).usize(t.tiles.len());
    t.tiles.iter().for_each(|tile| _ = w.u8(index(&Tile::ALL, tile)));
    match world.get_resource::<CityRun>() {
        Some(c) => put_city(w.bool(true), c, slot),
        None => _ = w.bool(false),
    }
    let versus =
        world.get_resource::<Match>().zip(world.get_resource::<Armies>()).filter(|_| world.resource::<Session>().mode == Mode::Versus);
    match versus {
        Some((m, a)) => super::versus::put(w.bool(true), m, a),
        None => _ = w.bool(false),
    }
    w.usize(ents.len());
    for &(_, e) in &ents {
        let tf = world.get::<Transform>(e).map_or(Vec2::ZERO, |t| t.translation.xy());
        if let (Some(tank), Some(gun)) = (world.get::<Tank>(e), world.get::<Gun>(e)) {
            w.u8(0);
            put_tank(&mut w, tank, gun, world.get::<Enemy>(e));
            for v in [
                world.get::<Spawning>(e).map(|s| s.0),
                world.get::<Shield>(e).map(|s| s.0),
                world.get::<Paralyzed>(e).map(|s| s.0),
                world.get::<HitFlash>(e).map(|s| s.0),
                world.get::<Armour>(e).map(|s| s.0),
            ] {
                put_opt(&mut w, v);
            }
        } else if let Some(b) = world.get::<Bullet>(e) {
            w.u8(1).u32(slot(b.owner)).u8(team(b.team)).u8(index(&Dir::ALL, &b.dir)).f32(b.speed).bool(b.power).bool(b.trees).bool(b.heavy);
        } else if let Some(p) = world.get::<PowerUp>(e) {
            w.u8(2).u8(index(&PowerKind::ALL, &p.0)).bool(world.get::<Stash>(e).is_some());
            put_opt(&mut w, world.get::<Expires>(e).map(|x| x.0));
        } else {
            w.u8(3 + world.get::<Base>(e).map_or(0, |b| b.0 as u8)); // a base: 3 player 1's, 4 player 2's
        }
        w.vec2(tf);
    }
    w.0
}

/// Loads `bytes` from `take` on a live stage. `None` (nothing changed) if it isn't one, or the bytes don't parse.
pub fn apply(world: &mut World, bytes: &[u8]) -> Option<()> {
    let mut r = R(bytes);
    (r.u8()? == screen_id(Screen::Stage) && *world.resource::<State<Screen>>().get() == Screen::Stage).then_some(())?;
    let sess = get_session(&mut r)?;
    let (rng, paused, bottom) = (r.u64()?, r.bool()?, r.f32()?);
    let run = get_run(&mut r)?;
    let cols = r.usize()?;
    let rows = r.usize()?;
    let tiles = (0..r.usize()?).map(|_| r.pick(&Tile::ALL)).collect::<Option<Vec<_>>>()?;
    let city = if r.bool()? { Some(get_city(&mut r)?) } else { None };
    let versus = if r.bool()? { Some(super::versus::get(&mut r)?) } else { None };
    let things = (0..r.usize()?).map(|_| get_thing(&mut r)).collect::<Option<Vec<_>>>()?;

    // Parsed in full: now replace the world's stage.
    let mut q = world.query_filtered::<Entity, With<NetId>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.despawn(e);
    }
    let fresh: Vec<Entity> = things.iter().map(|_| world.spawn_empty().id()).collect();
    let ent = |s: u32| fresh.get(s as usize).copied().unwrap_or(Entity::PLACEHOLDER);
    for (&e, thing) in fresh.iter().zip(things) {
        let mut ec = world.entity_mut(e);
        ec.insert((Transform::from_translation(thing.pos.extend(0.0)), DespawnOnExit(Screen::Stage)));
        match thing.kind {
            Kind::Tank { tank, gun, enemy, timers: [spawning, shield, para, flash, armour] } => {
                ec.insert((tank, gun));
                if let Some(en) = enemy {
                    ec.insert(en);
                }
                if let Some(v) = spawning {
                    ec.insert(Spawning(v));
                }
                if let Some(v) = shield {
                    ec.insert(Shield(v));
                }
                if let Some(v) = para {
                    ec.insert(Paralyzed(v));
                }
                if let Some(v) = flash {
                    ec.insert(HitFlash(v));
                }
                if let Some(v) = armour {
                    ec.insert(Armour(v));
                }
            }
            Kind::Bullet { owner, team, dir, speed, power, trees, heavy } => {
                _ = ec.insert(Bullet { owner: ent(owner), team, dir, speed, power, trees, heavy })
            }
            Kind::Power { kind, stash, life } => {
                ec.insert(PowerUp(kind));
                if stash {
                    ec.insert(Stash);
                }
                if let Some(v) = life {
                    ec.insert(Expires(v));
                }
            }
            Kind::Base(side) => _ = ec.insert(Base(side)),
        }
    }
    let mut session = world.resource_mut::<Session>();
    for (i, new) in sess.slots.into_iter().enumerate() {
        // Devices stay this machine's own (both say `Net(i)` in a session), and so does the local hi score.
        let device = session.slots[i].as_ref().map_or(Device::Net(i as u8), |s| s.device);
        session.slots[i] = new.map(|s| Slot { device, ..s });
    }
    session.report = sess.report;
    session.retry_city = sess.retry_city;
    (session.mode, session.stage, session.bonus, session.log) = (sess.mode, sess.stage, sess.bonus, sess.log);
    world.insert_resource(Rng(rng));
    world.resource_mut::<Paused>().0 = paused;
    world.resource_mut::<View>().bottom = bottom;
    world.insert_resource(run);
    // No BOOT CAMP over LAN, so base 0 is where every other mode has it.
    let mut terrain = Terrain { tiles, cols, rows, dirty: Vec::new(), base_y: 0 };
    terrain.dirty = terrain.cells().collect(); // the renderer redraws every cell
    world.insert_resource(terrain);
    match city {
        Some((mut c, turrets, boss)) => {
            c.turrets.iter_mut().zip(turrets).for_each(|(t, s)| t.0 = ent(s));
            c.boss = boss.map(ent);
            world.insert_resource(c);
        }
        None => _ = world.remove_resource::<CityRun>(),
    }
    if let Some((duel, armies)) = versus {
        world.insert_resource(duel);
        world.insert_resource(armies);
    }
    Some(())
}

fn team(t: Team) -> u8 {
    match t {
        Team::Player(i) => i as u8,
        Team::Npc(side) => 100 + side as u8,
        Team::Enemy => 255,
    }
}

fn get_team(r: &mut R) -> Option<Team> {
    Some(match r.u8()? {
        255 => Team::Enemy,
        n @ 100..=101 => Team::Npc(n as usize - 100),
        i => Team::Player(i as usize),
    })
}

fn put_opt(w: &mut W, v: Option<f32>) {
    match v {
        Some(v) => _ = w.bool(true).f32(v),
        None => _ = w.bool(false),
    }
}

fn get_opt(r: &mut R) -> Option<Option<f32>> {
    Some(if r.bool()? { Some(r.f32()?) } else { None })
}

fn put_session(w: &mut W, s: &Session) {
    for slot in &s.slots {
        match slot {
            None => _ = w.bool(false),
            Some(p) => {
                w.bool(true).u32(p.lives).u32(p.score).u8(p.level).bool(p.out).f32(p.out_wait).u32(p.pickups).u32(p.frags).u32(p.deaths);
                p.kills.iter().chain(&p.big).for_each(|&k| _ = w.u32(k));
            }
        }
    }
    w.u8(index(&MODES, &s.mode)).usize(s.stage).u32(s.bonus).usize(s.log.len());
    if s.mode == Mode::City {
        let a = &s.report;
        w.bool(s.retry_city).u32(a.destroyed).u32(a.lost).u32(a.secrets).u32(a.progress).u32(a.boss_hp.unwrap_or(u32::MAX)).bool(a.frozen);
        for v in a.big {
            w.u32(v);
        }
    }
    for l in &s.log {
        w.usize(l.stage).u32(l.tenths).bool(l.won).usize(l.kills.len());
        for ((k, p), b) in l.kills.iter().zip(&l.pickups).zip(l.big.iter().chain(std::iter::repeat(&[0; 3]))) {
            k.iter().chain(b).for_each(|&v| _ = w.u32(v));
            w.u32(*p);
        }
        w.bool(!l.big.is_empty());
    }
}

/// A parsed session; slot devices are placeholders (each machine keeps its own).
struct SessionData {
    slots: [Option<Slot>; 2],
    mode: Mode,
    stage: usize,
    bonus: u32,
    log: Vec<StageLog>,
    report: city::Report,
    retry_city: bool,
}

fn get_session(r: &mut R) -> Option<SessionData> {
    let mut slots = [None, None];
    for s in &mut slots {
        if r.bool()? {
            let mut slot = Slot::new(Device::Net(0));
            (slot.lives, slot.score, slot.level, slot.out, slot.out_wait, slot.pickups, slot.frags, slot.deaths) =
                (r.u32()?, r.u32()?, r.u8()?, r.bool()?, r.f32()?, r.u32()?, r.u32()?, r.u32()?);
            for k in slot.kills.iter_mut().chain(&mut slot.big) {
                *k = r.u32()?;
            }
            *s = Some(slot);
        }
    }
    let (mode, stage, bonus) = (r.pick(&MODES)?, r.usize()?, r.u32()?);
    let mut log = Vec::new();
    let n = r.usize()?;
    let (retry_city, report) = if mode == Mode::City {
        let retry = r.bool()?;
        let (destroyed, lost, secrets, progress, hp) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        (
            retry,
            city::Report {
                destroyed,
                lost,
                secrets,
                progress,
                boss_hp: (hp != u32::MAX).then_some(hp),
                frozen: r.bool()?,
                big: [r.u32()?, r.u32()?, r.u32()?],
            },
        )
    } else {
        (false, default())
    };
    for _ in 0..n {
        let (stage, tenths, won, players) = (r.usize()?, r.u32()?, r.bool()?, r.usize()?);
        let mut l = StageLog { stage, tenths, won, kills: vec![], pickups: vec![], big: vec![] };
        for _ in 0..players {
            let v = (0..7).map(|_| r.u32()).collect::<Option<Vec<_>>>()?;
            l.kills.push([v[0], v[1], v[2], v[3]]);
            l.big.push([v[4], v[5], v[6]]);
            l.pickups.push(r.u32()?);
        }
        if !r.bool()? {
            l.big.clear();
        }
        log.push(l);
    }
    Some(SessionData { slots, mode, stage, bonus, log, report, retry_city })
}

fn put_run(w: &mut W, s: &StageRun) {
    w.u8(index(&PHASES, &s.phase)).f32(s.timer).usize(s.roster.len());
    s.roster.iter().for_each(|k| _ = w.u8(index(&EnemyKind::ALL, k)));
    w.usize(s.next_enemy)
        .f32(s.spawn_timer)
        .usize(s.spawn_point)
        .f32(s.freeze)
        .f32(s.frozen[0])
        .f32(s.frozen[1])
        .f32(s.shovel[0])
        .f32(s.shovel[1])
        .f32(s.rescue[0])
        .f32(s.rescue[1])
        .bool(s.base_alive[0])
        .bool(s.base_alive[1])
        .f32(s.clock);
}

fn get_run(r: &mut R) -> Option<StageRun> {
    let (phase, timer) = (r.pick(&PHASES)?, r.f32()?);
    let roster = (0..r.usize()?).map(|_| r.pick(&EnemyKind::ALL)).collect::<Option<Vec<_>>>()?;
    Some(StageRun {
        phase,
        timer,
        roster,
        next_enemy: r.usize()?,
        spawn_timer: r.f32()?,
        spawn_point: r.usize()?,
        freeze: r.f32()?,
        frozen: [r.f32()?, r.f32()?],
        shovel: [r.f32()?, r.f32()?],
        rescue: [r.f32()?, r.f32()?],
        base_alive: [r.bool()?, r.bool()?],
        clock: r.f32()?,
    })
}

fn put_bastion(w: &mut W, b: Option<usize>) {
    w.u32(b.map_or(NONE, |b| b as u32));
}

fn get_bastion(r: &mut R) -> Option<Option<usize>> {
    let b = r.u32()?;
    Some((b != NONE).then_some(b as usize))
}

fn put_city(w: &mut W, c: &CityRun, slot: impl Fn(Entity) -> u32) {
    c.mix.iter().for_each(|&m| _ = w.usize(m));
    w.usize(c.pending.len());
    for s in &c.pending {
        w.u8(index(&RANKS, &s.rank)).u8(index(&EnemyKind::ALL, &s.kind)).vec2(s.pos).bool(s.bonus);
        put_bastion(w, s.bastion);
    }
    w.usize(c.turrets.len());
    for &(e, b, pos) in &c.turrets {
        w.u32(slot(e)).vec2(pos);
        put_bastion(w, b);
    }
    w.usize(c.guards.len());
    c.guards.iter().for_each(|&g| _ = w.usize(g));
    w.usize(c.gates.len());
    for gate in &c.gates {
        w.usize(gate.len());
        gate.iter().for_each(|&(x, y)| _ = w.usize(x).usize(y));
    }
    // A dead boss stays `Some` (it stops reinforcements), so presence and slot are separate.
    match c.boss {
        None => _ = w.bool(false),
        Some(b) => _ = w.bool(true).u32(slot(b)),
    }
    w.bool(c.boss_down).f32(c.reinforce_in).usize(c.secrets.len());
    c.secrets.iter().for_each(|(pos, k)| _ = w.vec2(*pos).u8(index(&PowerKind::ALL, k)));
}

/// The district with placeholder entities, plus the snapshot slots of its turrets and boss for `apply` to map.
fn get_city(r: &mut R) -> Option<(CityRun, Vec<u32>, Option<u32>)> {
    let mix = [r.usize()?, r.usize()?, r.usize()?, r.usize()?];
    let pending = (0..r.usize()?)
        .map(|_| {
            let (rank, kind, pos, bonus) = (r.pick(&RANKS)?, r.pick(&EnemyKind::ALL)?, r.vec2()?, r.bool()?);
            Some(Spawn { rank, kind, pos, bonus, bastion: get_bastion(r)? })
        })
        .collect::<Option<Vec<_>>>()?;
    let turrets = (0..r.usize()?).map(|_| Some((r.u32()?, r.vec2()?, get_bastion(r)?))).collect::<Option<Vec<_>>>()?;
    let guards = (0..r.usize()?).map(|_| r.usize()).collect::<Option<Vec<_>>>()?;
    let gates = (0..r.usize()?)
        .map(|_| (0..r.usize()?).map(|_| Some((r.usize()?, r.usize()?))).collect::<Option<Vec<_>>>())
        .collect::<Option<Vec<_>>>()?;
    let boss = if r.bool()? { Some(r.u32()?) } else { None };
    let (boss_down, reinforce_in) = (r.bool()?, r.f32()?);
    let secrets = (0..r.usize()?).map(|_| Some((r.vec2()?, r.pick(&PowerKind::ALL)?))).collect::<Option<Vec<_>>>()?;
    let city = CityRun {
        mix,
        pending,
        turrets: turrets.iter().map(|&(_, pos, b)| (Entity::PLACEHOLDER, b, pos)).collect(),
        guards,
        gates,
        boss: None,
        boss_down,
        reinforce_in,
        secrets,
    };
    Some((city, turrets.iter().map(|t| t.0).collect(), boss))
}

const BEATS: [boss::Beat; 3] = [boss::Beat::Cooldown, boss::Beat::Charge, boss::Beat::Echo];

fn put_tank(w: &mut W, t: &Tank, g: &Gun, e: Option<&Enemy>) {
    w.u8(team(t.team)).u8(index(&Dir::ALL, &t.dir)).u8(t.want.map_or(255, |d| index(&Dir::ALL, &d)));
    w.f32(t.speed).bool(t.moving).bool(t.blocked).f32(t.slide).f32(t.odometer).f32(t.size);
    w.f32(g.stats.bullet_speed).usize(g.stats.max_bullets).bool(g.stats.power).bool(g.trigger).f32(g.cooldown);
    match e {
        None => _ = w.bool(false),
        Some(e) => {
            w.bool(true).u8(index(&EnemyKind::ALL, &e.kind)).u8(index(&RANKS, &e.rank));
            w.u32(e.hp).u32(e.max_hp).bool(e.bonus).f32(e.turn_in).f32(e.fire_in).u8(e.phase);
            if e.rank == Rank::Boss {
                let a = e.attack;
                w.u8(index(&BEATS, &a.beat)).f32(a.remaining).u8(a.index).f32(a.sentry_in).bool(a.target.is_some());
                if let Some(p) = a.target {
                    w.vec2(p);
                }
                let s = e.special.as_deref().expect("district boss state");
                w.bool(s.queued).u16(s.tick).f32(s.carry).u8(index(&Dir::ALL, &s.dir)).vec2(s.aim).f32(s.distance).bool(s.stopped);
                for part in s.parts {
                    w.vec2(part.pos).u8(part.hp).u16(part.fuse);
                }
                for hp in s.plates {
                    w.u8(hp);
                }
                w.f32(s.turn);
                let t = e.route;
                w.bool(t.goal.is_some()).f32(t.keep).f32(t.stand).f32(t.leg).u32(t.hp).u8(t.picks);
                if let Some((x, y)) = t.goal {
                    w.usize(x).usize(y);
                }
            }
        }
    }
}

fn get_special(r: &mut R) -> Option<Box<boss::special::Special>> {
    use boss::special::{Part, Special};
    let mut s = Special {
        queued: r.bool()?,
        tick: r.u16()?,
        carry: r.f32()?,
        dir: r.pick(&Dir::ALL)?,
        aim: r.vec2()?,
        distance: r.f32()?,
        stopped: r.bool()?,
        ..default()
    };
    for part in &mut s.parts {
        *part = Part { pos: r.vec2()?, hp: r.u8()?, fuse: r.u16()? };
    }
    s.plates = [r.u8()?, r.u8()?, r.u8()?];
    s.turn = r.f32()?;
    Some(Box::new(s))
}

fn get_route(r: &mut R) -> Option<boss::drive::Route> {
    let goal = r.bool()?;
    let (keep, stand, leg, hp, picks) = (r.f32()?, r.f32()?, r.f32()?, r.u32()?, r.u8()?);
    Some(boss::drive::Route { goal: if goal { Some((r.usize()?, r.usize()?)) } else { None }, keep, stand, leg, hp, picks })
}

enum Kind {
    Tank { tank: Tank, gun: Gun, enemy: Option<Enemy>, timers: [Option<f32>; 5] },
    Bullet { owner: u32, team: Team, dir: Dir, speed: f32, power: bool, trees: bool, heavy: bool },
    Power { kind: PowerKind, stash: bool, life: Option<f32> },
    Base(usize),
}

struct Thing {
    kind: Kind,
    pos: Vec2,
}

fn get_thing(r: &mut R) -> Option<Thing> {
    let kind = match r.u8()? {
        0 => {
            let (team, dir, want) = (get_team(r)?, r.pick(&Dir::ALL)?, r.u8()?);
            let want = if want == 255 { None } else { Some(*Dir::ALL.get(want as usize)?) };
            let mut tank = Tank::new(team, dir, r.f32()?);
            tank.want = want;
            (tank.moving, tank.blocked, tank.slide, tank.odometer, tank.size) = (r.bool()?, r.bool()?, r.f32()?, r.f32()?, r.f32()?);
            let stats = GunStats { bullet_speed: r.f32()?, max_bullets: r.usize()?, power: r.bool()? };
            let gun = Gun { stats, trigger: r.bool()?, cooldown: r.f32()? };
            let enemy = if r.bool()? {
                let (kind, rank) = (r.pick(&EnemyKind::ALL)?, r.pick(&RANKS)?);
                Some(Enemy {
                    kind,
                    rank,
                    hp: r.u32()?,
                    max_hp: r.u32()?,
                    bonus: r.bool()?,
                    turn_in: r.f32()?,
                    fire_in: r.f32()?,
                    phase: r.u8()?,
                    attack: if rank == Rank::Boss {
                        boss::Attack {
                            beat: r.pick(&BEATS)?,
                            remaining: r.f32()?,
                            index: r.u8()?,
                            sentry_in: r.f32()?,
                            target: if r.bool()? { Some(r.vec2()?) } else { None },
                        }
                    } else {
                        default()
                    },
                    special: if rank == Rank::Boss { Some(get_special(r)?) } else { None },
                    route: if rank == Rank::Boss { get_route(r)? } else { default() },
                })
            } else {
                None
            };
            Kind::Tank { tank, gun, enemy, timers: [get_opt(r)?, get_opt(r)?, get_opt(r)?, get_opt(r)?, get_opt(r)?] }
        }
        1 => Kind::Bullet {
            owner: r.u32()?,
            team: get_team(r)?,
            dir: r.pick(&Dir::ALL)?,
            speed: r.f32()?,
            power: r.bool()?,
            trees: r.bool()?,
            heavy: r.bool()?,
        },
        2 => Kind::Power { kind: r.pick(&PowerKind::ALL)?, stash: r.bool()?, life: get_opt(r)? },
        n @ 3..=4 => Kind::Base(n as usize - 3),
        _ => return None,
    };
    Some(Thing { kind, pos: r.vec2()? })
}
