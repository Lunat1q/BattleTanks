//! Languages (plan M31). Every string a player reads goes through `t` / `tf`, keyed by its English text; a
//! constant that is looked up later is marked `en("...")` so the table test finds it. One table per language in
//! `lang/<code>.txt` (pairs of lines: English, then the translation), baked in. A missing entry shows English.
//! The language is the player's choice in SETTINGS, else the device's (`sys_locale`).
//! Fonts: Fira Mono (Latin, Cyrillic) for everything, Noto Sans subsets for CJK and Arabic (`tools/fonts.py`);
//! parley picks the font per character from `families` and lays out right-to-left text.

use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Lang {
    En,
    De,
    Fr,
    Es,
    Pt,
    It,
    Pl,
    Tr,
    Ru,
    Ar,
    Zh,
    Ja,
    Ko,
}

pub const ALL: [Lang; 13] =
    [Lang::En, Lang::De, Lang::Fr, Lang::Es, Lang::Pt, Lang::It, Lang::Pl, Lang::Tr, Lang::Ru, Lang::Ar, Lang::Zh, Lang::Ja, Lang::Ko];

/// The tables, in `ALL` order after English (which needs none).
const TABLES: [&str; 12] = [
    include_str!("../../lang/de.txt"),
    include_str!("../../lang/fr.txt"),
    include_str!("../../lang/es.txt"),
    include_str!("../../lang/pt.txt"),
    include_str!("../../lang/it.txt"),
    include_str!("../../lang/pl.txt"),
    include_str!("../../lang/tr.txt"),
    include_str!("../../lang/ru.txt"),
    include_str!("../../lang/ar.txt"),
    include_str!("../../lang/zh.txt"),
    include_str!("../../lang/ja.txt"),
    include_str!("../../lang/ko.txt"),
];

impl Lang {
    fn index(self) -> usize {
        ALL.iter().position(|&l| l == self).unwrap_or(0)
    }

    /// Settings-file code (ISO 639-1; `pt` is Brazilian Portuguese, `zh` Simplified Chinese).
    pub fn code(self) -> &'static str {
        ["en", "de", "fr", "es", "pt", "it", "pl", "tr", "ru", "ar", "zh", "ja", "ko"][self.index()]
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        ALL.into_iter().find(|l| l.code() == code)
    }

    /// The language's own name, so a player finds it whatever language the screen is in.
    pub fn name(self) -> &'static str {
        [
            "ENGLISH",
            "DEUTSCH",
            "FRANÇAIS",
            "ESPAÑOL",
            "PORTUGUÊS",
            "ITALIANO",
            "POLSKI",
            "TÜRKÇE",
            "РУССКИЙ",
            "العربية",
            "简体中文",
            "日本語",
            "한국어",
        ][self.index()]
    }

    /// A device locale (`de-DE`, `pt_BR`, `zh-Hans-CN`, `ja`) to the nearest language we have; English otherwise.
    pub fn from_locale(tag: &str) -> Lang {
        let primary = tag.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
        Lang::from_code(&primary).unwrap_or(Lang::En)
    }

    /// Font families, first match per character. Every list holds every font, so a language's own name always
    /// shows on the LANGUAGE row; the order only settles which CJK font draws a shared Han character.
    pub fn families(self) -> &'static str {
        match self {
            Lang::Zh => "Fira Mono, Noto Sans SC, Noto Sans JP, Noto Sans KR, Noto Sans Arabic",
            Lang::Ko => "Fira Mono, Noto Sans KR, Noto Sans JP, Noto Sans SC, Noto Sans Arabic",
            _ => "Fira Mono, Noto Sans JP, Noto Sans SC, Noto Sans KR, Noto Sans Arabic",
        }
    }

    /// Block-built headings need the 5x7 font's letters; the other scripts use plain text headings.
    pub fn block_headings(self) -> bool {
        !matches!(self, Lang::Ar | Lang::Zh | Lang::Ja | Lang::Ko)
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Lang) {
    CURRENT.store(l.index() as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// The language in use: the saved choice, else the device's. Smoke runs pick one with `BT_LANG=<code>`.
pub fn chosen(saved: Option<Lang>) -> Lang {
    std::env::var("BT_LANG").ok().and_then(|c| Lang::from_code(&c)).or(saved).unwrap_or_else(device)
}

pub fn device() -> Lang {
    sys_locale::get_locale().map_or(Lang::En, |t| Lang::from_locale(&t))
}

/// Marks a constant as a table key: it is looked up with `t` where it is shown.
pub const fn en(s: &'static str) -> &'static str {
    s
}

/// `en` in the current language.
pub fn t(en: &'static str) -> &'static str {
    lookup(current(), en)
}

/// `t` with each `{}` replaced by the next argument; a translation may say `{1}`, `{2}` ... to reorder them.
pub fn tf(en: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    fill(t(en), args)
}

fn fill(s: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut s = s.to_string();
    for (i, a) in args.iter().enumerate() {
        let a = a.to_string();
        let numbered = format!("{{{}}}", i + 1);
        s = if s.contains(&numbered) { s.replace(&numbered, &a) } else { s.replacen("{}", &a, 1) };
    }
    s
}

pub fn lookup(l: Lang, en: &'static str) -> &'static str {
    if l == Lang::En {
        return en;
    }
    static MAPS: [OnceLock<HashMap<String, String>>; 12] = [const { OnceLock::new() }; 12];
    let i = l.index() - 1;
    MAPS[i].get_or_init(|| parse(TABLES[i]).into_iter().collect()).get(en).map_or(en, String::as_str)
}

/// Entries of a table file: blocks of two lines (English, translation) apart by blank lines; `#` lines are
/// comments; `\n` is a line break.
fn parse(text: &str) -> Vec<(String, String)> {
    let unescape = |s: &str| s.replace("\\n", "\n");
    let mut out = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    for line in text.lines().chain([""]) {
        let line = line.trim_end_matches('\r');
        if line.starts_with('#') {
            continue;
        }
        if line.trim().is_empty() {
            if let [a, b] = block[..] {
                out.push((unescape(a), unescape(b)));
            }
            block.clear();
        } else {
            block.push(line);
        }
    }
    out
}

const FIRA: &[u8] = include_bytes!("../../assets/fonts/FiraMono-Regular.ttf");
const NOTO: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/NotoSansJP-subset.ttf"),
    include_bytes!("../../assets/fonts/NotoSansSC-subset.ttf"),
    include_bytes!("../../assets/fonts/NotoSansKR-subset.ttf"),
    include_bytes!("../../assets/fonts/NotoSansArabic-subset.ttf"),
];

/// Strong handles keeping the Noto fonts loaded.
#[derive(Resource)]
struct Fonts(#[allow(dead_code)] Vec<Handle<Font>>);

pub fn plugin(app: &mut App) {
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    // Full Fira Mono in place of Bevy's ASCII subset, so even default-font text has accents and Cyrillic.
    fonts.insert(AssetId::default(), Font::from_bytes(FIRA.to_vec())).expect("default font slot");
    let noto = NOTO.iter().map(|b| fonts.add(Font::from_bytes(b.to_vec()))).collect();
    app.insert_resource(Fonts(noto)).add_systems(PreUpdate, follow_settings.run_if(resource_changed::<crate::settings::Settings>));
}

fn follow_settings(settings: Res<crate::settings::Settings>) {
    set(chosen(settings.lang));
}

#[cfg(test)]
mod tests;
