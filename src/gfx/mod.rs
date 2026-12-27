//! Rendering: procedural textures, camera, and visuals attached to logic entities.

pub mod art_badges;
mod art_bosses;
mod art_districts;
mod art_emblems;
mod art_general;
mod art_icons;
pub(crate) mod art_map;
mod art_moves;
pub mod art_promo;
mod art_tanks;
pub(crate) mod art_title;
mod art_world;
mod badge_art;
mod badge_city;
mod boss;
mod boss_moves;
pub mod canvas;
pub(crate) mod font;
mod fx;
pub mod icon;
mod world;

use crate::game::drill::Mood;
use crate::rules::{EnemyKind, PowerKind, Rank};
pub use art_title::{Block, block_text};
use bevy::camera::ScalingMode;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

/// Draw order (z). Field units: the camera sees 224 units vertically.
pub mod z {
    pub const GROUND: f32 = 0.0;
    pub const FLOOR: f32 = 1.0;
    pub const WALL: f32 = 2.0;
    pub const TANK: f32 = 4.0;
    pub const BULLET: f32 = 5.0;
    pub const TREES: f32 = 6.0;
    pub const FX: f32 = 7.0;
    pub const POWERUP: f32 = 8.0;
    pub const TEXT: f32 = 9.0;
}

pub const VIEW_HEIGHT: f32 = 224.0;
/// The square on either side of the Citadel gate's centre line, in texture pixels.
pub(crate) const GATE_HALF_PX: f32 = 16. * art_world::PPU;

#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
pub struct Gfx {
    pub players: Vec<[Handle<Image>; 2]>,
    pub enemies: Vec<[Handle<Image>; 2]>,
    pub mini: [Handle<Image>; 2],
    pub bosses: Vec<[Handle<Image>; 2]>,
    pub turret: Handle<Image>,
    /// The gun a boss calls in: a barrel each way.
    pub sentry: Handle<Image>,
    pub moves: art_moves::Moves,
    /// City Run district-map backdrop (pixel art).
    pub city_backdrop: Handle<Image>,
    pub skyline: Handle<Image>,
    /// Title logo: "BATTLE" in brick, "TANKS" in steel.
    pub title_logo: Handle<Image>,
    /// Player card frame on the title (greyscale, tinted per player).
    pub card_frame: Handle<Image>,
    /// Classic stage tiles' mini-maps, stage 1 first.
    pub stage_maps: Vec<Handle<Image>>,
    /// VERSUS map tiles' mini-maps, map 1 first.
    /// VERSUS map tiles by size: NORMAL, LARGE.
    pub versus_maps: [Vec<Handle<Image>>; 2],
    pub brick: Handle<Image>,
    pub steel: Handle<Image>,
    pub trees: Handle<Image>,
    pub ice: Handle<Image>,
    pub water: [Handle<Image>; 3],
    pub ground: Handle<Image>,
    pub portcullis: Handle<Image>,
    pub paving: [Option<Handle<Image>>; crate::rules::CITY_DISTRICTS],
    pub emblems: [Handle<Image>; crate::rules::CITY_DISTRICTS],
    pub base: Handle<Image>,
    pub base_dead: Handle<Image>,
    pub bullet: Handle<Image>,
    pub dot: Handle<Image>,
    pub sparkle: Handle<Image>,
    /// Achievement flyout star.
    pub gold_star: Handle<Image>,
    pub ring: Handle<Image>,
    pub flag: Handle<Image>,
    /// BOOT CAMP: the square to drive onto and the arrow over it.
    pub target: Handle<Image>,
    pub arrow: Handle<Image>,
    /// BOOT CAMP's general, by `drill::Mood` (stern, angry, pleased).
    pub general: [Handle<Image>; 3],
    pub powerups: Vec<Handle<Image>>,
    /// Achievement badges in `achieve::LIST` order, unlocked and locked, the hidden one and the points gem.
    pub badges: Vec<[Handle<Image>; 2]>,
    pub badge_hidden: Handle<Image>,
    pub gem: Handle<Image>,
}

impl Gfx {
    pub fn powerup(&self, k: PowerKind) -> Handle<Image> {
        self.powerups[PowerKind::ALL.iter().position(|&p| p == k).unwrap_or(0)].clone()
    }
}

pub fn player_color(slot: usize) -> Color {
    if slot == 0 { Color::srgb(1.0, 0.80, 0.32) } else { Color::srgb(0.42, 0.92, 0.52) }
}

/// VERSUS NPCs: a darker shade of their player's colour.
pub fn npc_color(side: usize) -> Color {
    player_color(side).mix(&Color::BLACK, 0.35)
}

pub fn enemy_color(kind: EnemyKind, hp: u32) -> Color {
    match (kind, hp) {
        (EnemyKind::Basic, _) => Color::srgb(0.78, 0.80, 0.84),
        (EnemyKind::Fast, _) => Color::srgb(0.60, 0.80, 0.98),
        (EnemyKind::Power, _) => Color::srgb(0.86, 0.68, 0.98),
        // Never gold/green: those are the players' colours.
        (EnemyKind::Armor, 4) => Color::srgb(0.98, 0.45, 0.72),
        (EnemyKind::Armor, 3) => Color::srgb(0.92, 0.60, 0.80),
        (EnemyKind::Armor, 2) => Color::srgb(0.86, 0.74, 0.84),
        (EnemyKind::Armor, _) => Color::srgb(0.80, 0.80, 0.82),
    }
}

/// City Run turrets and bosses: own reds (never the players' gold/green), fading to grey as they take damage.
pub fn rank_color(rank: Rank, kind: EnemyKind, hp: u32, max_hp: u32) -> Color {
    let full = match rank {
        Rank::Normal => return enemy_color(kind, hp),
        Rank::Turret => Color::srgb(0.88, 0.56, 0.50),
        Rank::Mini => Color::srgb(0.56, 0.48, 1.0),
        Rank::Boss => Color::srgb(0.92, 0.24, 0.32),
        Rank::Sentry => Color::srgb(1.0, 0.16, 0.12),
    };
    full.mix(&Color::srgb(0.78, 0.78, 0.80), 0.6 * (1.0 - hp as f32 / max_hp.max(1) as f32))
}

pub fn plugin(app: &mut App) {
    // Built right here (not in a startup system) so `Gfx` exists before the first `OnEnter`.
    let gfx = build_textures(&mut app.world_mut().resource_mut::<Assets<Image>>());
    app.insert_resource(gfx).insert_resource(ClearColor(Color::srgb(0.035, 0.04, 0.055))).add_systems(Startup, spawn_camera).add_plugins((
        world::plugin,
        boss::plugin,
        fx::plugin,
        icon::plugin,
    ));
}

fn build_textures(images: &mut Assets<Image>) -> Gfx {
    let mut add = |img: Image| images.add(img);
    let pairs = |v: Vec<[Image; 2]>, add: &mut dyn FnMut(Image) -> Handle<Image>| -> Vec<[Handle<Image>; 2]> {
        v.into_iter().map(|[a, b]| [add(a), add(b)]).collect()
    };
    let players = pairs(art_tanks::players(), &mut add);
    let enemies = pairs(art_tanks::enemies(), &mut add);
    Gfx {
        players,
        enemies,
        mini: art_tanks::mini().map(&mut add),
        bosses: pairs(art_bosses::bosses(), &mut add),
        turret: add(art_tanks::turret()),
        sentry: add(art_moves::sentry().into_image()),
        moves: art_moves::Moves::new(&mut add),
        city_backdrop: add(art_map::city_backdrop()),
        skyline: add(art_map::skyline()),
        title_logo: add(art_title::block_text(&art_title::LOGO, 4.0)),
        card_frame: add(art_title::card_frame()),
        stage_maps: (1..=crate::levels::stage_count()).map(|n| add(art_map::stage_map(&crate::levels::load(n).terrain))).collect(),
        versus_maps: [false, true].map(|large| {
            (1..=crate::versus_map::count(large)).map(|n| add(art_map::stage_map(&crate::versus_map::load(n, large)))).collect()
        }),
        brick: add(art_world::brick()),
        steel: add(art_world::steel()),
        trees: add(art_world::trees()),
        ice: add(art_world::ice()),
        water: [0, 1, 2].map(|f| add(art_world::water(f))),
        ground: add(art_world::ground()),
        portcullis: add(art_districts::portcullis()),
        paving: std::array::from_fn(|i| (i + 1 != art_districts::CITADEL_GATE).then(|| add(art_districts::paving(i + 1)))),
        emblems: std::array::from_fn(|i| add(art_emblems::emblem(i + 1))),
        base: add(art_world::base(false)),
        base_dead: add(art_world::base(true)),
        bullet: add(art_icons::bullet()),
        dot: add(art_icons::dot()),
        sparkle: add(art_icons::sparkle()),
        gold_star: add(art_icons::gold_star()),
        ring: add(art_icons::ring()),
        flag: add(art_icons::flag()),
        target: add(art_icons::target()),
        arrow: add(art_icons::arrow()),
        general: [Mood::Stern, Mood::Angry, Mood::Pleased].map(|m| add(art_general::general(m))),
        powerups: PowerKind::ALL.iter().map(|&k| add(art_icons::powerup(k))).collect(),
        badges: (0..crate::achieve::LIST.len()).map(|i| [add(art_badges::badge(i, false)), add(art_badges::badge(i, true))]).collect(),
        badge_hidden: add(art_badges::hidden()),
        gem: add(art_badges::gem()),
    }
}

#[derive(Component)]
pub struct MainCamera;

fn spawn_camera(mut commands: Commands, platform: Res<crate::Platform>) {
    let camera = commands
        .spawn((
            Camera2d,
            MainCamera,
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_HEIGHT },
                ..OrthographicProjection::default_2d()
            }),
            Transform::from_xyz(104.0, 104.0, 0.0),
            // Sprites are quads with painter-anti-aliased textures, so MSAA adds nothing visible, yet on a TV-class
            // GPU Bevy's default 4x halved the frame rate.
            Msaa::Off,
        ))
        .id();
    // Bloom is the host's call (`Platform::bloom`): on a TV-class GPU it halves the frame rate.
    if platform.bloom {
        commands.entity(camera).insert(Bloom { intensity: 0.12, ..Bloom::NATURAL });
    }
}
