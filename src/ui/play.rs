//! PLAY from the title: one card per mode (CLASSIC, CITY RUN, VERSUS) with a picture, left/right picks, A goes on to
//! the mode's own picker (stage tiles, district map, VERSUS SETUP), B back to the title. Until BOOT CAMP is finished
//! (`Progress::drilled`) its card comes first and is the only one open (owner); after that it leaves the cards and a
//! RERUN BOOT CAMP line under them (down) starts it again. BOOT CAMP is offline only: over LAN the cards are open.

use super::*;
use crate::game::progress::Progress;
use crate::game::{Mode, Screen, Session, Sfx};
use crate::geom::Dir;
use crate::gfx::Gfx;
use crate::input::DeviceIntents;
use crate::rules::CITY_DISTRICTS;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pick {
    Drill,
    Classic,
    City,
    Versus,
}

/// The cards: BOOT CAMP first while it is still ahead of the players (and not over LAN), else the three modes.
fn picks(drilled: bool, linked: bool) -> &'static [Pick] {
    if drilled || linked { &[Pick::Classic, Pick::City, Pick::Versus] } else { &[Pick::Drill, Pick::Classic, Pick::City, Pick::Versus] }
}

/// The RERUN BOOT CAMP line under the cards: once it is finished, offline.
fn rerun(drilled: bool, linked: bool) -> bool {
    drilled && !linked
}

impl Pick {
    fn name(self) -> &'static str {
        match self {
            Pick::Drill => t("BOOT CAMP"),
            Pick::Classic => t("CLASSIC"),
            Pick::City => t("CITY RUN"),
            Pick::Versus => t("VERSUS"),
        }
    }
    fn about(self) -> &'static str {
        match self {
            Pick::Drill => t("the general's drill"),
            Pick::Classic => t("30 stages - defend your base"),
            Pick::City => t("10 districts - beat the boss"),
            Pick::Versus => t("1 on 1 - destroy the other base"),
        }
    }
    /// Can it be started with `players` joined? The modes wait for BOOT CAMP (`drilled`; not over LAN, `linked`);
    /// VERSUS also needs both players (on one couch or over LAN).
    fn ready(self, players: usize, linked: bool, drilled: bool) -> bool {
        match self {
            Pick::Drill => !linked,
            Pick::Versus => players == 2 && (drilled || linked),
            _ => drilled || linked,
        }
    }
}

/// Card under the cursor, and whether the cursor is on the RERUN line instead; kept between visits.
#[derive(Resource, Default)]
struct Sel {
    card: usize,
    line: bool,
}

pub(super) fn reset(world: &mut World) {
    world.insert_resource(Sel::default());
}

#[derive(Component)]
struct ModeCard(usize);
#[derive(Component)]
struct CardNote(usize);
#[derive(Component)]
struct RerunLine;

/// Input and refresh use the layout that was actually drawn, even if a cloud restore lands between systems.
#[derive(Component, PartialEq)]
struct PlayLayout {
    drilled: bool,
    linked: bool,
    stage: usize,
}

const LOCKED: Color = Color::srgb(0.20, 0.22, 0.27);

pub fn plugin(app: &mut App) {
    app.init_resource::<Sel>().add_systems(Update, (sync_layout, input, refresh).chain().run_if(in_state(Screen::Play)));
}

/// The cursor after a press: left/right over `cards` cards, down to the RERUN line (if there is one), up back.
fn step(card: usize, line: bool, dir: Dir, cards: usize, has_line: bool) -> (usize, bool) {
    match (dir, line) {
        (Dir::Left, false) => (card.saturating_sub(1), false),
        (Dir::Right, false) => ((card + 1).min(cards - 1), false),
        (Dir::Down, _) => (card, has_line),
        (Dir::Up, _) => (card, false),
        _ => (card, line),
    }
}

/// Fira Mono advances 0.6 em per glyph. Reserve both borders and the card's horizontal padding.
fn title_size(name: &str, width: f32) -> f32 {
    let em: f32 = name.chars().map(|c| if c as u32 >= 0x1100 { 1.0 } else { 0.6 }).sum();
    ((width - 5.0) / em.max(1.0)).min(4.4)
}

fn sync_layout(
    mut commands: Commands,
    previous: Query<(Entity, &PlayLayout)>,
    gfx: Res<Gfx>,
    progress: Res<Progress>,
    net: Res<crate::net::Net>,
    settings: Res<crate::settings::Settings>,
    mut sel: ResMut<Sel>,
    mut heads: Headings,
) {
    let stage = progress.open(Mode::Classic, settings.easy_mode).min(crate::levels::stage_count());
    let (drilled, linked) = (progress.drilled(), net.linked());
    let layout = PlayLayout { drilled, linked, stage };
    let (cards, has_line) = (picks(drilled, linked), rerun(drilled, linked));
    if let Ok((root, old)) = previous.single() {
        if *old == layout {
            return;
        }
        let selected = picks(old.drilled, old.linked)[sel.card];
        sel.card = cards.iter().position(|&p| p == selected).unwrap_or(0);
        commands.entity(root).despawn();
    }
    sel.card = sel.card.min(cards.len() - 1);
    sel.line &= has_line;
    // Four cards need narrower ones to fit a 16:9 screen; picture box 3:2.
    let (width, pic) = if cards.len() > 3 { (38.0, (30.0, 20.0)) } else { (50.0, (36.0, 24.0)) };
    commands.spawn((screen_root(), layout, DespawnOnExit(Screen::Play))).with_children(|root| {
        root.spawn(heads.node(t("PLAY"), Block::Brick, 7.5));
        root.spawn(Node { height: vh(2), ..default() });
        root.spawn(Node { column_gap: vh(3), ..default() }).with_children(|row| {
            for (i, &pick) in cards.iter().enumerate() {
                row.spawn((
                    Node {
                        // Fixed, so the cards match whatever their text.
                        width: vh(width),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: vh(1.4),
                        padding: UiRect::all(vh(2)),
                        border: UiRect::all(vh(0.5)),
                        border_radius: BorderRadius::all(vh(1.6)),
                        ..default()
                    },
                    BorderColor::all(LOCKED),
                    BackgroundColor(Color::srgb(0.06, 0.065, 0.08)),
                    Outline::new(vh(0.5), vh(0.6), Color::NONE),
                    ModeCard(i),
                ))
                .with_children(|card| {
                    card.spawn((
                        Node {
                            width: vh(pic.0),
                            height: vh(pic.1),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            column_gap: vh(3),
                            border_radius: BorderRadius::all(vh(1)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.03, 0.03, 0.04)),
                    ))
                    .with_children(|p| picture(p, pick, &gfx, stage, pic.1));
                    let name = pick.name();
                    card.spawn(text(name, title_size(name, width), INK));
                    let centred = TextLayout::justify(Justify::Center);
                    card.spawn((text(pick.about(), 2.4, DIM), centred));
                    card.spawn((text("", 2.6, GOLD), CardNote(i), centred));
                });
            }
        });
        root.spawn(Node { height: vh(2), ..default() });
        if has_line {
            root.spawn((text("", 3.4, DIM), RerunLine));
        }
        root.spawn(text(
            if has_line {
                t("left/right choose   down rerun boot camp   A play   B back")
            } else {
                t("left/right choose   A play   B back")
            },
            2.4,
            DIM,
        ));
    });
}

/// What each card shows (`h` = the picture box's height): the general, the highest open classic stage's map, a slice
/// of the City Run backdrop, two tanks face to face.
fn picture(pic: &mut ChildSpawnerCommands, pick: Pick, gfx: &Gfx, stage: usize, h: f32) {
    match pick {
        Pick::Drill => {
            pic.spawn((ImageNode::new(gfx.general[0].clone()), Node { width: vh(h), height: vh(h), ..default() }));
        }
        Pick::Classic => {
            pic.spawn((ImageNode::new(gfx.stage_maps[stage - 1].clone()), Node { width: vh(h), height: vh(h), ..default() }));
        }
        Pick::City => {
            // The backdrop is 232 x 100; its middle 150 x 100 fills a 3:2 box.
            let (w, bh) = (crate::gfx::art_map::W, crate::gfx::art_map::H);
            let x = (w - bh * 1.5) / 2.0;
            pic.spawn((
                ImageNode { rect: Some(Rect::new(x, 0.0, w - x, bh)), ..ImageNode::new(gfx.city_backdrop.clone()) },
                Node { width: percent(100), height: percent(100), ..default() },
            ));
        }
        Pick::Versus => {
            for (slot, color, angle) in [(0, GOLD, -90.0), (1, GREEN, 90.0)] {
                if slot == 1 {
                    pic.spawn(text("VS", h / 6.0, RED));
                }
                pic.spawn((
                    ImageNode::new(gfx.players[2][0].clone()).with_color(color),
                    Node { width: vh(h * 0.42), height: vh(h * 0.42), ..default() },
                    UiTransform::from_rotation(Rot2::degrees(angle)),
                ));
            }
        }
    }
}

fn input(
    devices: Res<DeviceIntents>,
    layout: Single<&PlayLayout>,
    mut session: ResMut<Session>,
    mut sel: ResMut<Sel>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (drilled, linked) = (layout.drilled, layout.linked);
    let cards = picks(drilled, linked);
    let nav = devices.menu();
    if let Some(dir) = nav.nav {
        let to = step(sel.card, sel.line, dir, cards.len(), rerun(drilled, linked));
        if to != (sel.card, sel.line) {
            (sel.card, sel.line) = to;
            sfx.write(Sfx::MenuMove);
        }
    }
    let pick = if sel.line { Pick::Drill } else { cards[sel.card] };
    if nav.back {
        next.set(Screen::Title);
    } else if (nav.confirm || nav.start) && session.players() > 0 && pick.ready(session.players(), linked, drilled) {
        let (mode, screen) = match pick {
            Pick::Drill => (Mode::Drill, Screen::Stage),
            Pick::Classic => (Mode::Classic, Screen::StageSelect),
            Pick::City => (Mode::City, Screen::CityMap),
            Pick::Versus => (Mode::Versus, Screen::VersusSetup),
        };
        session.mode = mode;
        // BOOT CAMP is practice: nothing it does counts (`Session::practice`, off again on the title).
        session.practice = mode == Mode::Drill;
        sfx.write(Sfx::MenuPick);
        next.set(screen);
    }
}

fn refresh(
    time: Res<Time>,
    sel: Res<Sel>,
    layout: Single<&PlayLayout>,
    session: Res<Session>,
    progress: Res<Progress>,
    settings: Res<crate::settings::Settings>,
    mut cards: Query<(&ModeCard, &mut BorderColor, &mut Outline)>,
    mut notes: Query<(&CardNote, &mut Text, &mut TextColor), Without<RerunLine>>,
    mut line: Query<(&mut Text, &mut TextColor), With<RerunLine>>,
) {
    let (drilled, linked) = (layout.drilled, layout.linked);
    let picks = picks(drilled, linked);
    let pulse = 0.75 + 0.25 * (time.elapsed_secs() * 5.0).sin();
    for (card, mut border, mut outline) in &mut cards {
        let pick = picks[card.0];
        *border = BorderColor::all(if pick.ready(session.players(), linked, drilled) { INK } else { LOCKED });
        outline.color = if card.0 == sel.card && !sel.line { Color::WHITE.with_alpha(pulse) } else { Color::NONE };
    }
    for (note, mut txt, mut color) in &mut notes {
        let (s, c) = match picks[note.0] {
            Pick::Drill => (t("NEW RECRUITS START HERE").into(), GOLD),
            _ if !drilled && !linked => (t("AFTER BOOT CAMP").into(), DIM),
            Pick::Classic => (opened(false, progress.open(Mode::Classic, settings.easy_mode), crate::levels::stage_count()), GOLD),
            Pick::City => (opened(true, progress.open(Mode::City, settings.easy_mode), CITY_DISTRICTS), GOLD),
            Pick::Versus if session.players() < 2 => (t("NEEDS 2 PLAYERS").into(), DIM),
            Pick::Versus => (tf("{} MAPS", &[&(crate::versus_map::count(false) + crate::versus_map::count(true))]), GOLD),
        };
        set_text(&mut txt, s);
        color.0 = c;
    }
    if let Ok((mut txt, mut color)) = line.single_mut() {
        set_text(&mut txt, menu_label(sel.line, t("RERUN BOOT CAMP")));
        color.0 = if sel.line { GOLD } else { DIM };
    }
}

/// How far the players have got: the highest open one, or all cleared.
fn opened(city: bool, open: usize, count: usize) -> String {
    match (open > count, city) {
        (true, _) => t("ALL CLEARED").into(),
        (false, true) => tf("UP TO DISTRICT {}", &[&open]),
        (false, false) => tf("UP TO STAGE {}", &[&open]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_titles_fit_the_narrow_cards() {
        let name = crate::lang::lookup(crate::lang::Lang::De, "BOOT CAMP");
        assert!(title_size(name, 38.0) * 0.6 * name.chars().count() as f32 <= 33.01);
        assert_eq!(title_size("CLASSIC", 38.0), 4.4);
        assert_eq!(title_size(name, 50.0), 4.4);
    }

    #[test]
    fn restored_progress_rebuilds_cards_and_keeps_the_selected_mode() {
        use crate::game::Slot;
        use crate::input::{Device, Intent};
        for (card, expected) in [(0, Pick::Classic), (1, Pick::Classic), (2, Pick::City), (3, Pick::Versus)] {
            let mut app = App::new();
            app.init_resource::<Time>()
                .init_resource::<Assets<Image>>()
                .init_resource::<HeadingCache>()
                .insert_resource(Gfx { players: vec![default(); 3], stage_maps: vec![default(); 2], ..default() })
                .insert_resource(Sel { card, line: false })
                .init_resource::<crate::net::Net>()
                .init_resource::<Progress>()
                .init_resource::<crate::settings::Settings>()
                .init_resource::<DeviceIntents>()
                .init_resource::<NextState<Screen>>()
                .init_resource::<Session>()
                .add_message::<Sfx>()
                .add_systems(Update, (sync_layout, input, refresh).chain());
            app.world_mut().resource_mut::<Session>().slots = [Some(Slot::new(Device::KeysLeft)), Some(Slot::new(Device::KeysRight))];
            app.update();
            let w = app.world_mut();
            assert_eq!(w.query::<&ModeCard>().iter(w).count(), 4);
            w.resource_mut::<Progress>().merge(Progress { drill: true, classic: 2, ..default() });
            app.update();
            let w = app.world_mut();
            assert_eq!(w.query::<&ModeCard>().iter(w).count(), 3);
            assert_eq!(w.query::<&CardNote>().iter(w).count(), 3);
            assert_eq!(w.query::<&RerunLine>().iter(w).count(), 1);
            assert_eq!(w.query::<&PlayLayout>().single(w).unwrap().stage, 2);
            assert_eq!(picks(true, false)[w.resource::<Sel>().card], expected);
            w.resource_mut::<DeviceIntents>().0.push((Device::KeysLeft, Intent { confirm: true, ..default() }));
            app.update();
            let mode = match expected {
                Pick::Classic => Mode::Classic,
                Pick::City => Mode::City,
                Pick::Versus => Mode::Versus,
                Pick::Drill => unreachable!(),
            };
            assert_eq!(app.world().resource::<Session>().mode, mode);
        }
    }

    #[test]
    fn cursor_stays_on_the_cards_and_notes_read_right() {
        assert_eq!(step(0, false, Dir::Left, 3, true), (0, false));
        assert_eq!(step(0, false, Dir::Right, 3, true), (1, false));
        assert_eq!(step(2, false, Dir::Right, 3, true), (2, false));
        assert_eq!(step(1, false, Dir::Down, 3, true), (1, true), "down to the RERUN line");
        assert_eq!(step(1, true, Dir::Left, 3, true), (1, true), "left/right do nothing on it");
        assert_eq!(step(1, true, Dir::Up, 3, true), (1, false), "up back to the card it left");
        assert_eq!(step(1, false, Dir::Down, 4, false), (1, false), "no line before BOOT CAMP is done");
        assert_eq!(opened(false, 1, 30), "UP TO STAGE 1");
        assert_eq!(opened(true, 11, 10), "ALL CLEARED");
    }

    #[test]
    fn boot_camp_comes_first_and_alone_until_it_is_done() {
        assert_eq!(picks(false, false), [Pick::Drill, Pick::Classic, Pick::City, Pick::Versus]);
        assert!(!rerun(false, false));
        assert!(Pick::Drill.ready(1, false, false));
        assert!(!Pick::Classic.ready(1, false, false) && !Pick::Versus.ready(2, false, false), "the rest wait for it");
        assert_eq!(picks(true, false), [Pick::Classic, Pick::City, Pick::Versus], "done: it leaves the cards");
        assert!(rerun(true, false), "... for the RERUN line");
        assert!(Pick::Classic.ready(1, false, true) && Pick::City.ready(1, false, true));
        assert!(Pick::Versus.ready(2, false, true) && !Pick::Versus.ready(1, false, true));
        assert_eq!(picks(false, true).len(), 3, "over LAN: no BOOT CAMP, the modes open");
        assert!(!rerun(true, true) && Pick::City.ready(1, true, false) && !Pick::Drill.ready(1, true, true));
    }
}
