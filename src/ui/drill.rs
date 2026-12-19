//! BOOT CAMP's panels in place of the HUD (`game::drill`): the general's portrait and his words typed out on the
//! left (red and shaking when angry), the drill step, the objective and his temper on the right; on the field the
//! glowing target with its arrow, and an arrow up the road while the recruits drive on to the next station.

use super::*;
use crate::game::drill::{Drill, Goal, Mark, Mood, STEPS};
use crate::game::{Mode, Phase, Screen, Session, StageRun, View};
use crate::gfx::{Gfx, VIEW_HEIGHT, z};

#[derive(Component)]
struct Portrait;
#[derive(Component)]
struct Speech;
#[derive(Component)]
struct StepLine;
#[derive(Component)]
struct Task;
#[derive(Component)]
struct Hint;
#[derive(Component)]
struct Temper;
/// The arrow bobbing over the target (one target at a time).
#[derive(Component)]
struct TargetArrow;
/// Covers the strip of road the camera shows under the view (224 tall, the field 208): it can't be driven back to,
/// and under HQ it looked like a gap (owner). `.0` = the field-edge line, else the dark margin.
#[derive(Component)]
struct Curtain(bool);
/// The arrow at the top of the view while the recruits drive on to the next station.
#[derive(Component)]
struct RoadArrow;

/// The line being typed out and how long it has been typing.
#[derive(Resource, Default)]
struct Typing {
    line: &'static str,
    t: f32,
}

/// Letters per second the general's words type out at.
const TYPE_RATE: f32 = 45.0;
/// Times he can get angry before the temper bar is full.
const TEMPER_MAX: u32 = 10;
const FIELD_VH: f32 = crate::geom::FIELD / VIEW_HEIGHT * 100.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Typing>()
        .add_systems(OnEnter(Screen::Stage), spawn)
        .add_systems(Update, (refresh, targets).after(crate::game::Sim).run_if(in_state(Screen::Stage)).run_if(resource_exists::<Drill>));
}

/// How much of `line` shows after `t` seconds of typing.
fn typed(line: &str, t: f32) -> &str {
    let n = (t * TYPE_RATE) as usize;
    line.char_indices().nth(n).map_or(line, |(i, _)| &line[..i])
}

fn spawn(mut commands: Commands, session: Res<Session>, gfx: Res<Gfx>, mut heads: Headings, mut typing: ResMut<Typing>) {
    if session.mode != Mode::Drill {
        return;
    }
    *typing = Typing::default();
    let arrow = || Sprite { image: gfx.arrow.clone(), color: GLOW, custom_size: Some(Vec2::splat(12.0)), ..default() };
    commands.spawn((arrow(), Transform::default(), Visibility::Hidden, TargetArrow, DespawnOnExit(Screen::Stage)));
    commands.spawn((
        arrow(),
        Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::PI)),
        Visibility::Hidden,
        RoadArrow,
        DespawnOnExit(Screen::Stage),
    ));
    for (edge, color) in [(false, Color::srgb(0.035, 0.04, 0.055)), (true, Color::srgb(0.22, 0.25, 0.30))] {
        let h = if edge { 2.0 } else { 10.0 };
        let sprite = Sprite { color, custom_size: Some(Vec2::new(crate::geom::FIELD + 4.0, h)), ..default() };
        commands.spawn((sprite, Transform::default(), Curtain(edge), DespawnOnExit(Screen::Stage)));
    }
    let panel = || Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        // Content never widens a panel (a long translated heading shrinks instead).
        min_width: px(0),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: vh(1.6),
        padding: UiRect::axes(vh(2.5), vh(5)),
        ..default()
    };
    commands.spawn((Node { width: percent(100), height: percent(100), ..default() }, DespawnOnExit(Screen::Stage))).with_children(|root| {
        root.spawn(panel()).with_children(|left| {
            left.spawn((ImageNode::new(gfx.general[0].clone()), Node { width: vh(26), height: vh(26), ..default() }, Portrait));
            left.spawn(text(t("GENERAL BOOMSWORTH"), 2.8, GOLD));
            left.spawn((
                Node {
                    width: percent(100),
                    min_height: vh(22),
                    padding: UiRect::all(vh(1.6)),
                    border: UiRect::all(vh(0.5)),
                    border_radius: BorderRadius::all(vh(1.2)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.92)),
                BorderColor::all(Color::srgb(0.66, 0.70, 0.78)),
            ))
            .with_child((text("", 2.7, INK), Speech));
        });
        root.spawn(Node { width: vh(FIELD_VH + 2.0), height: percent(100), ..default() });
        root.spawn(panel()).with_children(|right| {
            // The panel is ~36 vh wide on a 16:9 screen, minus its padding.
            right.spawn(heads.node_in(t("BOOT CAMP"), Block::Brick, 4.2, 30.0));
            right.spawn((text("", 2.6, DIM), StepLine));
            right.spawn(Node { height: vh(2), ..default() });
            right.spawn(text(t("OBJECTIVE"), 2.4, DIM));
            right.spawn((text("", 3.2, GOLD), Task, TextLayout::justify(Justify::Center)));
            right.spawn((text("", 2.6, INK), Hint));
            right.spawn(Node { height: vh(4), ..default() });
            right.spawn(text(t("GENERAL'S TEMPER"), 2.4, DIM));
            right.spawn((Node { width: vh(26), height: vh(1.6), ..default() }, BackgroundColor(DIM.with_alpha(0.3)))).with_child((
                Node { width: percent(0), height: percent(100), ..default() },
                BackgroundColor(RED),
                Temper,
            ));
        });
    });
}

fn refresh(
    time: Res<Time<Real>>,
    drill: Res<Drill>,
    run: Res<StageRun>,
    view: Res<View>,
    gfx: Res<Gfx>,
    mut typing: ResMut<Typing>,
    mut portrait: Query<(&mut ImageNode, &mut UiTransform), With<Portrait>>,
    mut texts: Query<(&mut Text, &mut TextColor, Has<Speech>, Has<StepLine>, Has<Task>, Has<Hint>)>,
    mut temper: Query<&mut Node, With<Temper>>,
) {
    let (line, mood) = drill.line();
    let line = crate::lang::t(line);
    if typing.line != line {
        *typing = Typing { line, t: 0.0 };
    }
    typing.t += time.delta_secs();
    let t = time.elapsed_secs();
    if let Ok((mut img, mut tf)) = portrait.single_mut() {
        let face = gfx.general[mood as usize].clone();
        if img.image != face {
            img.image = face;
        }
        // Shaking with rage; otherwise a little bob while he talks.
        let talking = typed(line, typing.t).len() < line.len();
        let (dx, dy) = match mood {
            Mood::Angry => ((t * 70.0).sin() * 0.6, (t * 53.0).cos() * 0.4),
            _ if talking => (0.0, (t * 18.0).sin().abs() * -0.5),
            _ => (0.0, 0.0),
        };
        tf.translation = Val2::new(vh(dx), vh(dy));
    }
    let step = &STEPS[drill.step];
    let driving = drill.on_the_road(view.bottom) && run.phase == Phase::Play;
    for (mut s, mut color, speech, step_line, task, hint) in &mut texts {
        if speech {
            set_text(&mut s, typed(line, typing.t).to_string());
            color.0 = if mood == Mood::Angry { RED } else { INK };
        } else if step_line {
            set_text(&mut s, crate::lang::tf("DRILL {} / {}", &[&(drill.step + 1), &STEPS.len()]));
        } else if task {
            set_text(&mut s, crate::lang::t(if driving { crate::lang::en("DRIVE ON") } else { step.task }).to_string());
        } else if hint {
            // Always there, shown or not by its alpha: an empty line has no height, so the centred panel jumped
            // up and down with every blink (owner).
            set_text(&mut s, crate::lang::t("A: CONTINUE").into());
            let show = step.goal == Goal::Talk && typed(line, typing.t).len() == line.len();
            color.0 = INK.with_alpha(if show { 0.75 + 0.25 * (t * 4.0).sin() } else { 0.0 });
        }
    }
    if let Ok(mut n) = temper.single_mut() {
        n.width = percent(drill.anger.min(TEMPER_MAX) as f32 / TEMPER_MAX as f32 * 100.0);
    }
}

/// Gold, past 1.0 so it blooms where the host has bloom.
const GLOW: Color = Color::srgb(1.6, 1.25, 0.35);

/// The target: a glowing square (over trees too, so the tree step's shows) with an arrow bobbing over it; the road
/// arrow at the top of the view while the step waits for its station.
fn targets(
    mut commands: Commands,
    gfx: Res<Gfx>,
    time: Res<Time>,
    drill: Res<Drill>,
    run: Res<StageRun>,
    view: Res<View>,
    added: Query<Entity, Added<Mark>>,
    mut marks: Query<(&mut Transform, &mut Sprite), (With<Mark>, Without<TargetArrow>, Without<RoadArrow>)>,
    mut arrow: Query<(&mut Transform, &mut Visibility), (With<TargetArrow>, Without<RoadArrow>)>,
    mut road: Query<(&mut Transform, &mut Visibility), (With<RoadArrow>, Without<Curtain>)>,
    mut curtains: Query<(&mut Transform, &Curtain), (Without<Mark>, Without<TargetArrow>, Without<RoadArrow>)>,
) {
    for (mut tf, c) in &mut curtains {
        // The margin from 10 under the view's bottom, the edge line just under it (as the floor's border) and in front:
        // at one z the two swapped order every frame and the line flickered.
        let (y, z) = if c.0 { (1.0, 0.75) } else { (5.0, 0.7) };
        tf.translation = Vec3::new(crate::geom::FIELD / 2.0, view.bottom - y, z::TREES + z);
    }
    for e in &added {
        commands.entity(e).insert(Sprite { image: gfx.target.clone(), color: GLOW, custom_size: Some(Vec2::splat(16.0)), ..default() });
    }
    let t = time.elapsed_secs();
    let k = 0.5 + 0.5 * (t * 5.0).sin();
    let glow = Color::srgb(1.0 + 0.9 * k, 0.75 + 0.7 * k, 0.15 + 0.3 * k);
    let bob = (t * 6.0).sin().abs() * 3.0;
    let mut over = None;
    for (mut tf, mut sprite) in &mut marks {
        tf.translation.z = z::TREES + 0.5;
        sprite.color = glow;
        over = Some(tf.translation + Vec3::new(0.0, 15.0 + bob, 0.1));
    }
    if let Ok((mut tf, mut vis)) = arrow.single_mut() {
        *vis = if over.is_some() { Visibility::Visible } else { Visibility::Hidden };
        tf.translation = over.unwrap_or(tf.translation);
    }

    if let Ok((mut tf, mut vis)) = road.single_mut() {
        let driving = drill.on_the_road(view.bottom) && run.phase == Phase::Play;
        *vis = if driving { Visibility::Visible } else { Visibility::Hidden };
        tf.translation = Vec3::new(crate::geom::FIELD / 2.0, view.top() - 10.0 - bob, z::TREES + 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_type_out_letter_by_letter() {
        assert_eq!(typed("HELLO", 0.0), "");
        assert_eq!(typed("HELLO", 2.0 / TYPE_RATE + 0.001), "HE");
        assert_eq!(typed("HELLO", 10.0), "HELLO");
    }
}
