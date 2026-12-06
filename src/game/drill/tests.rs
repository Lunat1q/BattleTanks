use super::steps::{GUNS, Station};
use super::*;
use crate::geom::{CELLS, FIELD};
use crate::levels::{self, hard_wall};

fn cell(p: Vec2) -> usize {
    ((p.y - 8.0) / 8.0) as usize * CELLS + ((p.x - 8.0) / 8.0) as usize
}

#[test]
fn the_road_is_whole_screens_with_hq_ringed_on_the_top_one() {
    let ter = levels::drill();
    assert_eq!(ter.height(), STATIONS.len() as f32 * FIELD);
    assert!(STATIONS.windows(2).all(|w| w[0].bottom < w[1].bottom));
    assert_eq!(STATIONS.last().unwrap().bottom, ter.height() - FIELD);
    assert!(STEPS.windows(2).all(|w| w[0].at <= w[1].at), "the road only goes up");
    assert_eq!(STEPS.last().unwrap().at, STATIONS.len() - 1);
    assert_eq!(ter.base_pos(), Vec2::new(104.0, ter.height() - FIELD + 8.0));
    assert!(Terrain::base_ring().all(|(x, y)| ter.get(x, y + ter.base_y) == Tile::Brick));
    assert!(Terrain::base_ring().all(|(x, y)| ter.get(x, y) == Tile::Empty), "no ring left on the first screen");
}

#[test]
fn every_target_and_spot_is_on_its_screen_and_needs_just_what_the_step_teaches() {
    let ter = levels::drill();
    let start = (8, 0);
    let walk = levels::steps(&ter, start, hard_wall); // bricks shot through, steel and water walls
    let break_steel = levels::steps(&ter, start, |_, _, t| t == Tile::Water);
    let swim = levels::steps(&ter, start, |_, _, t| t == Tile::Steel);
    let inside = |p: Vec2, s: &Station| p.y - 8.0 >= s.bottom && p.y + 8.0 <= s.bottom + FIELD;
    for (i, step) in STEPS.iter().enumerate() {
        let s = &STATIONS[step.at];
        let spots: Vec<Vec2> = match step.goal {
            Goal::Talk => Vec::new(),
            Goal::Reach(p) | Goal::Run(p, _) => vec![p],
            Goal::Clear(powers, list) => {
                assert!(powers.is_empty() || !s.items.is_empty(), "step {i}: no item spot");
                assert!(list.is_empty() || !s.foes.is_empty(), "step {i}: no enemy spot");
                s.items.iter().chain(s.foes).copied().collect()
            }
        };
        for p in spots {
            assert!(inside(p, s), "step {i}: {p} is off its screen");
            assert!(!ter.blocks_tank(rect_at(p, 16.0)), "step {i}: {p} is blocked");
            let need = match step.stars {
                Stars::AtLeast(3) => &break_steel,
                Stars::AtLeast(_) => &swim,
                _ => &walk,
            };
            assert!(need[cell(p)].is_some(), "step {i}: {p} can't be reached");
            if matches!(step.stars, Stars::AtLeast(_)) {
                assert!(walk[cell(p)].is_none(), "step {i}: {p} must need the stars");
            }
        }
    }
    for p in GUNS {
        assert!(!ter.blocks_tank(rect_at(p, 16.0)) && walk[cell(p)].is_some(), "gun at {p}: a notch open onto the corridor");
    }
}

#[test]
fn the_brick_target_takes_a_shot() {
    let ter = levels::drill();
    let (Goal::Reach(first), Goal::Reach(brick)) = (STEPS[2].goal, STEPS[3].goal) else { panic!("steps 2 and 3 are targets") };
    let no_brick = levels::steps(&ter, (8, 0), |x, y, t| t == Tile::Brick || hard_wall(x, y, t));
    assert!(no_brick[cell(first)].is_some() && no_brick[cell(brick)].is_none());
}

#[test]
fn stars_go_only_once_everyone_is_past_the_steel_and_water() {
    // Taking stars away with a recruit still in the vault or on the island would strand them; the view reaches a
    // station only with every tank on it, so those must lie on lower screens.
    let off = STEPS.iter().find(|s| s.stars == Stars::Off).expect("the enemy range takes the stars");
    for s in STEPS.iter().filter(|s| matches!(s.stars, Stars::AtLeast(_))) {
        let Goal::Reach(p) = s.goal else { panic!("star steps are targets") };
        assert!(p.y + 8.0 <= STATIONS[off.at].bottom, "{p}");
    }
}

#[test]
fn finishing_earns_basic_training_and_a_calm_general_teachers_pet() {
    assert_eq!(medals(0), ["boot_camp", "boot_camp_flawless"]);
    assert_eq!(medals(1), ["boot_camp"]);
    assert!(medals(0).iter().all(|k| crate::achieve::list::find(k).is_some()));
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
    assert!(on_target(Vec2::new(24.0, 48.0), Vec2::new(24.0, 52.0)) && !on_target(Vec2::new(24.0, 48.0), Vec2::new(24.0, 56.0)));
}

#[test]
fn power_up_only_stations_have_no_enemy_spot_and_dont_crash() {
    // 0.8.1 crashed on the helmet step: station 3 has no enemy spots and `run` indexed them anyway.
    for (i, step) in STEPS.iter().enumerate() {
        let s = &STATIONS[step.at];
        if let Goal::Clear(_, list) = step.goal {
            for sent in 0..=list.len() {
                assert_eq!(foe_spot(s, sent).is_some(), !s.foes.is_empty(), "step {i}");
            }
        }
    }
}

#[test]
fn a_new_step_on_the_same_station_is_not_on_the_road() {
    // `begun` drops for a frame between steps; the road arrow / DRIVE ON flashed with it.
    let mut d = Drill { step: 2, ..default() };
    let here = STATIONS[STEPS[2].at].bottom;
    assert!(!d.on_the_road(here));
    d.restart(3);
    assert_eq!(STEPS[3].at, STEPS[2].at);
    assert!(!d.on_the_road(here));
    d.restart(4);
    assert!(d.on_the_road(here), "station 1 is a screen up");
}

#[test]
fn power_up_enemies_come_together_from_the_top_and_the_power_up_waits_for_them() {
    // Owner: enemies at mid-height were shot as they appeared, and the grenade / clock came after they were dead.
    for (i, step) in STEPS.iter().enumerate() {
        let Goal::Clear(powers, list) = step.goal else { continue };
        let s = &STATIONS[step.at];
        assert!(s.foes.iter().all(|p| p.y + 8.0 >= s.bottom + FIELD - 8.0), "step {i}: enemies enter at the top");
        if !powers.is_empty() && !list.is_empty() {
            assert!(list.len() <= s.foes.len(), "step {i}: a spot each, so they all come at once");
        }
    }
    assert_eq!(foe_gap(false, false), 0.0);
    assert_eq!(foe_gap(false, true), rules::SPAWN_TIME);
    assert_eq!(foe_gap(true, true), FOE_GAP);
}
