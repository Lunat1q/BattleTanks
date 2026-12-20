//! In-stage HUD: side panels left and right of the field (lives, score, star level, enemy reserve or City Run
//! district track, stage).

use super::*;
use crate::game::{Mode, Screen, Session, StageRun, Tank, Team, View};
use crate::gfx::{Gfx, VIEW_HEIGHT, player_color};
use crate::terrain::Terrain;

#[derive(Component, Clone, Copy, PartialEq)]
enum Hud {
    Lives(usize),
    Score(usize),
    Level(usize),
    Stage,
    Hi,
    Steel,
    Boss,
}

#[derive(Component)]
struct EnemyIcon(usize);

/// City Run district track: the part of the district seen so far, and each player's tank on it.
#[derive(Component)]
struct TrackFill;
#[derive(Component)]
struct TrackDot(usize);

/// Track height; the boss sits at its top.
const TRACK_VH: f32 = 44.0;

/// Field width as % of screen height (the camera shows `VIEW_HEIGHT` units vertically).
const FIELD_VH: f32 = crate::geom::FIELD / VIEW_HEIGHT * 100.0;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Screen::Stage), spawn)
        .add_systems(Update, (refresh, refresh_track, refresh_borrow).run_if(in_state(Screen::Stage)));
}

fn player_block(p: &mut ChildSpawnerCommands, i: usize, gfx: &Gfx, session: &Session) {
    if session.slots[i].is_none() {
        return;
    }
    let color = player_color(i);
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: vh(0.8), align_items: AlignItems::Center, ..default() }).with_children(
        |b| {
            let cpu = session.is_cpu(i);
            b.spawn(text(if cpu { t("CPU").into() } else { format!("{}P", i + 1) }, 6.0, color));
            b.spawn(Node { align_items: AlignItems::Center, column_gap: vh(1), ..default() }).with_children(|row| {
                row.spawn((
                    ImageNode::new(gfx.players[0][0].clone()).with_color(color),
                    Node { width: vh(4.5), height: vh(4.5), ..default() },
                ));
                row.spawn((text("", 4.5, INK), Hud::Lives(i)));
            });
            b.spawn((text("", 3.6, INK), Hud::Score(i)));
            b.spawn((text("", 2.8, DIM), Hud::Level(i)));
            // Space kept even when hidden, so the panel doesn't jump as it comes and goes.
            b.spawn((Node { width: vh(16), height: vh(0.9), ..default() }, BackgroundColor(Color::NONE), BorrowBar(i))).with_children(
                |bar| {
                    bar.spawn((Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(Color::NONE), BorrowFill(i)));
                },
            );
        },
    );
}

/// The wait for a partner's spare tank: a bar under the out player's line, filling in their colour, gold when ready.
#[derive(Component)]
struct BorrowBar(usize);
#[derive(Component)]
struct BorrowFill(usize);

/// An out player's line (classic / City Run) and the borrow bar's fill 0..=1; no bar when the partner has no spare.
fn borrow_status(wait: f32, partner_spare: bool) -> (String, Option<f32>) {
    match (partner_spare, wait > 0.0) {
        (false, _) => (t("OUT").into(), None),
        (true, true) => (tf("BORROW IN {}", &[&wait.ceil()]), Some(1.0 - wait / crate::rules::BORROW_WAIT)),
        (true, false) => (t("A: BORROW A TANK").into(), Some(1.0)),
    }
}

/// The partner has a spare tank `p` could borrow (once the wait is over).
fn partner_spare(session: &Session, p: usize) -> bool {
    session.mode != Mode::Versus && session.slots[1 - p].as_ref().is_some_and(|s| s.lives > 0)
}

/// Ready lines blink gold / white so the moment to press A is hard to miss.
fn blink_on(t: f32) -> bool {
    (t * 2.5).fract() < 0.5
}

fn refresh_borrow(
    session: Res<Session>,
    time: Res<Time<Real>>,
    mut bars: Query<(&mut BackgroundColor, &BorrowBar), Without<BorrowFill>>,
    mut fills: Query<(&mut Node, &mut BackgroundColor, &BorrowFill), Without<BorrowBar>>,
) {
    let fill_of =
        |p: usize| session.slots[p].as_ref().filter(|s| s.out).and_then(|s| borrow_status(s.out_wait, partner_spare(&session, p)).1);
    for (mut bg, bar) in &mut bars {
        bg.set_if_neq(BackgroundColor(if fill_of(bar.0).is_some() { DIM.with_alpha(0.35) } else { Color::NONE }));
    }
    for (mut n, mut bg, fill) in &mut fills {
        let f = fill_of(fill.0).unwrap_or(0.0);
        n.width = percent(f * 100.0);
        let color = if f < 1.0 {
            player_color(fill.0)
        } else if blink_on(time.elapsed_secs()) {
            GOLD
        } else {
            INK
        };
        bg.set_if_neq(BackgroundColor(color));
    }
}

fn spawn(mut commands: Commands, gfx: Res<Gfx>, session: Res<Session>) {
    if session.mode == Mode::Drill {
        return; // BOOT CAMP has the general's panels (`drill`)
    }
    let panel = |justify| Node {
        // Basis 0: both panels split the room equally whatever their text, so a long line (A: BORROW A TANK)
        // can't widen one side and shift the field gap.
        flex_grow: 1.0,
        flex_basis: px(0),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: justify,
        padding: UiRect::vertical(vh(6)),
        ..default()
    };
    commands.spawn((Node { width: percent(100), height: percent(100), ..default() }, DespawnOnExit(Screen::Stage))).with_children(|root| {
        root.spawn(panel(JustifyContent::SpaceBetween)).with_children(|left| {
            player_block(left, 0, &gfx, &session);
            left.spawn((text("", 2.6, DIM), Hud::Hi));
            left.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|s| {
                let (icon, size) = if session.mode == Mode::City { (&gfx.emblems[session.stage - 1], 10.) } else { (&gfx.flag, 7.) };
                s.spawn((ImageNode::new(icon.clone()), Node { width: vh(size), height: vh(size), ..default() }));
                s.spawn((text("", 5.0, INK), Hud::Stage));
            });
        });
        root.spawn(Node { width: vh(FIELD_VH + 2.0), height: percent(100), ..default() });
        root.spawn(panel(JustifyContent::SpaceBetween)).with_children(|right| {
            if session.mode == Mode::City {
                district_track(right, &gfx, session.stage);
            } else if session.mode == Mode::Versus {
                right.spawn((text("", 3.6, GOLD), TextLayout::justify(Justify::Center), Hud::Steel));
            } else {
                right
                    .spawn(Node { width: vh(8.4), flex_wrap: FlexWrap::Wrap, row_gap: vh(0.6), column_gap: vh(0.6), ..default() })
                    .with_children(|grid| {
                        for i in 0..crate::rules::ENEMIES_PER_STAGE {
                            grid.spawn((
                                ImageNode::new(gfx.enemies[0][0].clone()).with_color(Color::srgb(0.62, 0.65, 0.72)),
                                Node { width: vh(3.6), height: vh(3.6), ..default() },
                                EnemyIcon(i),
                            ));
                        }
                    });
            }
            player_block(right, 1, &gfx, &session);
        });
    });
}

/// Boss icon over a thin bar: gold up to the top of the view, a dot per player tank at its height.
#[derive(Component)]
struct BossIcon;

const CALLSIGNS: [&str; crate::rules::CITY_DISTRICTS] =
    ["ANVIL", "JACKAL", "MANTA", "RAM", "TWIN FANG", "DREDGER", "LANCER", "VIPER", "GOLIATH", "OVERLORD"];

fn district_track(p: &mut ChildSpawnerCommands, gfx: &Gfx, stage: usize) {
    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: vh(1), ..default() }).with_children(
        |c| {
            c.spawn((ImageNode::new(gfx.bosses[stage - 1][0].clone()), BossIcon, Node { width: vh(5), height: vh(5), ..default() }));
            c.spawn((text("", 3.2, GOLD), Hud::Boss));
            c.spawn((Node { width: vh(1), height: vh(TRACK_VH), ..default() }, BackgroundColor(DIM.with_alpha(0.35)))).with_children(
                |bar| {
                    bar.spawn((
                        Node { position_type: PositionType::Absolute, bottom: px(0), width: percent(100), height: percent(0), ..default() },
                        BackgroundColor(GOLD.with_alpha(0.7)),
                        TrackFill,
                    ));
                    for i in 0..2 {
                        bar.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                // 1P left of the bar, 2P right, so a pair side by side stays readable.
                                left: vh(if i == 0 { -2.0 } else { 1.0 }),
                                width: vh(2),
                                height: vh(1.4),
                                margin: UiRect::bottom(vh(-0.7)),
                                ..default()
                            },
                            BackgroundColor(player_color(i)),
                            Visibility::Hidden,
                            TrackDot(i),
                        ));
                    }
                },
            );
        },
    );
}

/// Height `y` on a district `height` tall, in % of the track (0 = start, 100 = top).
fn track_pct(y: f32, height: f32) -> f32 {
    if height <= 0.0 { 0.0 } else { (y / height * 100.0).clamp(0.0, 100.0) }
}

fn refresh_track(
    view: Res<View>,
    terrain: Option<Res<Terrain>>,
    tanks: Query<(&Tank, &Transform)>,
    mut fill: Query<&mut Node, (With<TrackFill>, Without<TrackDot>)>,
    mut dots: Query<(&mut Node, &mut Visibility, &TrackDot)>,
) {
    let Some(terrain) = terrain else { return };
    let h = terrain.height();
    for mut n in &mut fill {
        n.height = percent(track_pct(view.top(), h));
    }
    for (mut n, mut vis, dot) in &mut dots {
        let y = tanks.iter().find(|(t, _)| t.team == Team::Player(dot.0)).map(|(_, tf)| tf.translation.y);
        vis.set_if_neq(if y.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(y) = y {
            n.bottom = percent(track_pct(y, h));
        }
    }
}

fn refresh(
    session: Res<Session>,
    run: Option<Res<StageRun>>,
    time: Res<Time<Real>>,
    duel: Res<crate::game::versus::Match>,
    enemies: Query<(&crate::game::Enemy, Has<crate::game::Spawning>)>,
    mut portrait: Query<(&mut Node, &mut ImageNode), With<BossIcon>>,
    mut texts: Query<(&mut Text, &mut TextColor, &Hud)>,
    mut icons: Query<(&mut Visibility, &EnemyIcon)>,
) {
    let Some(run) = run else { return };
    let versus = session.mode == Mode::Versus;
    let blink = blink_on(time.elapsed_secs());
    let boss = enemies.iter().find(|(e, _)| e.rank == crate::rules::Rank::Boss);
    if let Ok((mut node, mut image)) = portrait.single_mut() {
        let size = match boss {
            Some((_, true)) => 13.,
            Some(_) => 8.,
            None => 5.,
        };
        node.width = vh(size);
        node.height = vh(size);
        image.color = if boss.is_some() { RED } else { DIM };
    }
    for (mut t, mut color, hud) in &mut texts {
        let s = match *hud {
            // VERSUS: unlimited tanks, so the count is of those lost.
            Hud::Lives(i) if versus => session.slots[i].as_ref().map(|s| tf("LOST {}", &[&s.deaths])),
            Hud::Lives(i) => session.slots[i].as_ref().map(|s| format!("x {}", s.lives)),
            Hud::Score(i) => session.slots[i].as_ref().map(|s| format!("{:>7}", s.score)),
            Hud::Level(i) => session.slots[i].as_ref().map(|s| {
                let (line, c) = match s.out {
                    true if versus => (tf("BACK IN {}", &[&(s.out_wait + crate::rules::SPAWN_TIME).ceil().max(1.0)]), INK),
                    true => match borrow_status(s.out_wait, partner_spare(&session, i)) {
                        (line, Some(f)) if f >= 1.0 => (line, if blink { GOLD } else { INK }),
                        (line, Some(_)) => (line, INK),
                        (line, None) => (line, DIM),
                    },
                    false => (tf("POWER {}", &[&s.level]), DIM),
                };
                color.set_if_neq(TextColor(c));
                line
            }),
            Hud::Stage if versus => Some(format!("{} - {}", duel.wins[0], duel.wins[1])),
            Hud::Stage => Some(session.stage.to_string()),
            Hud::Hi if versus => Some(tf("ROUND {}", &[&duel.round])),
            Hud::Hi => Some(tf("HI {}", &[&session.hi_score])),
            Hud::Steel => {
                let remaining = (crate::rules::VERSUS_BASE_GRACE - run.clock).ceil() as i32;
                (remaining > 0).then(|| format!("{}\n{remaining}", super::t("STEEL")))
            }
            Hud::Boss => boss.map(|_| CALLSIGNS[session.stage - 1].to_string()),
        };
        set_text(&mut t, s.unwrap_or_default());
    }
    let reserve = run.roster.len().saturating_sub(run.next_enemy);
    for (mut vis, icon) in &mut icons {
        vis.set_if_neq(if icon.0 < reserve { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_runs_from_the_start_to_the_boss() {
        assert_eq!(track_pct(0.0, 400.0), 0.0);
        assert_eq!(track_pct(100.0, 400.0), 25.0);
        assert_eq!(track_pct(900.0, 400.0), 100.0, "clamped at the top");
        assert_eq!(track_pct(10.0, 0.0), 0.0);
    }

    #[test]
    fn borrow_wait_counts_down_then_says_press_a() {
        let full = crate::rules::BORROW_WAIT;
        assert_eq!(borrow_status(full, true), ("BORROW IN 5".into(), Some(0.0)));
        assert_eq!(borrow_status(full / 2.0, true), ("BORROW IN 3".into(), Some(0.5)));
        assert_eq!(borrow_status(0.0, true), ("A: BORROW A TANK".into(), Some(1.0)));
        assert_eq!(borrow_status(-3.0, true), ("A: BORROW A TANK".into(), Some(1.0)));
        assert_eq!(borrow_status(2.0, false), ("OUT".into(), None), "no spare to give: no countdown");
    }
}
