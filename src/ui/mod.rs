//! Screens and HUD (Bevy UI). Sizes use viewport-height units so text reads well on a TV.

mod achievements;
mod badge_rows;
mod board;
mod bunker;
mod city_map;
pub(crate) mod city_results;
mod controls;
mod draft;
mod drill;
mod finale;
mod hiscores;
mod hud;
mod lan;
mod play;
mod screens;
mod settings;
mod stages;
mod tally;
pub mod title;
mod unlocks;
mod versus;

pub use crate::gfx::Block;
pub use crate::lang::{en, t, tf};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::text::FontSize;
use std::collections::HashMap;

pub const GOLD: Color = Color::srgb(1.0, 0.80, 0.32);
pub const GREEN: Color = Color::srgb(0.42, 0.92, 0.52);
pub const INK: Color = Color::srgb(0.92, 0.93, 0.96);
pub const DIM: Color = Color::srgb(0.55, 0.58, 0.66);
pub const RED: Color = Color::srgb(1.0, 0.36, 0.30);

pub fn plugin(app: &mut App) {
    app.init_resource::<HeadingCache>()
        .add_systems(PostUpdate, show_headings.before(bevy::ui::UiSystems::Prepare))
        .add_plugins((controls::plugin, drill::plugin, city_results::plugin))
        .add_plugins((
            title::plugin,
            hud::plugin,
            screens::plugin,
            settings::plugin,
            city_map::plugin,
            board::plugin,
            hiscores::plugin,
            lan::plugin,
            achievements::plugin,
            unlocks::plugin,
            stages::plugin,
            bunker::plugin,
            play::plugin,
            versus::plugin,
            draft::plugin,
        ));
}

/// Menu cursors kept between visits go back to their defaults, so two LAN machines start a session alike.
pub fn reset_menus(world: &mut World) {
    play::reset(world);
    versus::reset(world);
}

/// Text bundle sized in % of screen height.
pub fn text(s: impl Into<String>, vh: f32, color: Color) -> impl Bundle {
    (Text::new(s), font(vh), TextColor(color))
}

/// The current language's fonts at `vh` % of screen height.
pub fn font(vh: f32) -> TextFont {
    TextFont { font: FontSource::families(crate::lang::current().families()), font_size: FontSize::Vh(vh), ..default() }
}

/// Fira Mono advances 0.6 em per glyph. Reserve a full em for CJK fallback glyphs.
fn fitted_size(label: &str, width: f32, preferred: f32) -> f32 {
    let em: f32 = label.chars().map(|c| if c as u32 >= 0x1100 { 1.0 } else { 0.6 }).sum();
    preferred.min(width / em.max(1.0))
}

/// Full-screen centred column.
pub fn screen_root() -> Node {
    Node {
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: vh(1.6),
        ..default()
    }
}

pub fn menu_label(selected: bool, label: &str) -> String {
    if selected { format!("> {label} <") } else { label.to_string() }
}

/// Text of a menu line, rewritten when the selection changes.
#[derive(Component)]
pub struct MenuLine(pub usize);

pub fn set_text(t: &mut Text, s: String) {
    if t.0 != s {
        t.0 = s;
    }
}

/// Block-built headings (game plan M12), painted on first use and kept for the session.
#[derive(Resource, Default)]
pub struct HeadingCache(HashMap<(String, Block), Handle<Image>>);

/// Pixels per unit of a heading: a 7 vh heading at 1080p shows ~1.3 px per unit, so this stays sharp up to 4K.
const HEADING_K: f32 = 2.5;

#[derive(SystemParam)]
pub struct Headings<'w> {
    images: ResMut<'w, Assets<Image>>,
    cache: ResMut<'w, HeadingCache>,
}

impl Headings<'_> {
    pub fn image(&mut self, s: &str, m: Block) -> Handle<Image> {
        let images = &mut self.images;
        self.cache.0.entry((s.to_string(), m)).or_insert_with(|| images.add(crate::gfx::block_text(&[(s, m)], HEADING_K))).clone()
    }

    /// Paints `s` ahead of time, so showing it later doesn't stall a frame.
    pub fn preload(&mut self, s: &str, m: Block) {
        if blocks(s) {
            self.image(s, m);
        }
    }

    /// `s` built from `m`, `h` vh tall for capitals (the width follows); see `Heading`.
    pub fn node(&mut self, s: &str, m: Block, h: f32) -> impl Bundle + use<> {
        self.node_in(s, m, h, SCREEN_WIDE)
    }

    /// `node` in a narrower place: at most `wide` vh wide (a long translation shrinks to fit).
    pub fn node_in(&mut self, s: &str, m: Block, h: f32, wide: f32) -> impl Bundle + use<> {
        self.preload(s, m);
        (Node::default(), Heading { text: s.to_string(), block: m, vh: h, wide })
    }
}

/// A screen heading: built from blocks when the language has block headings and the font has every letter (the
/// picture grows for accents, the capitals stay `vh` tall), else plain text in the block's colour (CJK, Arabic).
/// Change `text` to change it (the stage banner). No wider than `wide` vh: a long one is drawn smaller.
#[derive(Component, Clone, PartialEq)]
pub struct Heading {
    pub text: String,
    pub block: Block,
    pub vh: f32,
    pub wide: f32,
}

/// A 16:9 screen is 178 vh wide; headings keep a margin.
pub const SCREEN_WIDE: f32 = 165.0;

fn blocks(s: &str) -> bool {
    crate::lang::current().block_headings() && crate::gfx::font::supports(s)
}

fn show_headings(mut commands: Commands, mut heads: Headings, mut q: Query<(Entity, &Heading, &mut Node), Changed<Heading>>) {
    for (e, h, mut node) in &mut q {
        let mut e = commands.entity(e);
        if blocks(&h.text) && !h.text.is_empty() {
            let size = |s: &str| crate::gfx::art_title::block_size(&[(s, h.block)]);
            let (full, cap) = (size(&h.text), size("A").y);
            let k = (h.wide / (h.vh * full.x / cap)).min(1.0);
            node.height = vh(h.vh * k * full.y / cap);
            node.max_width = Val::Auto;
            e.remove::<(Text, TextFont, TextColor, TextShadow)>().insert(ImageNode::new(heads.image(&h.text, h.block)));
        } else {
            node.height = Val::Auto;
            node.max_width = vh(h.wide);
            let shadow = TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK.with_alpha(0.8) };
            e.remove::<ImageNode>().insert((Text::new(h.text.clone()), font(h.vh * 0.8), TextColor(h.block.color()), shadow));
        }
    }
}
