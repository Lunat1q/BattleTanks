use super::*;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn parse_reads_pairs_and_skips_comments() {
    let t = parse("# head\nPAUSED\nPAUSE\n\nA\\nB\nC\\nD\n\nlonely line\n\nX\nY");
    assert_eq!(t, [("PAUSED".into(), "PAUSE".into()), ("A\nB".into(), "C\nD".into()), ("X".into(), "Y".into())]);
}

#[test]
fn fill_goes_in_order_or_by_number() {
    assert_eq!(fill("STAGE {} CLEAR", &[&5]), "STAGE 5 CLEAR");
    assert_eq!(fill("{2} von {1}", &[&"a", &"b"]), "b von a");
}

#[test]
fn locales_map_to_languages() {
    assert_eq!(Lang::from_locale("de-DE"), Lang::De);
    assert_eq!(Lang::from_locale("pt_BR.UTF-8"), Lang::Pt);
    assert_eq!(Lang::from_locale("zh-Hans-CN"), Lang::Zh);
    assert_eq!(Lang::from_locale("JA"), Lang::Ja);
    assert_eq!(Lang::from_locale("nl-NL"), Lang::En);
    assert_eq!(Lang::from_locale(""), Lang::En);
    assert!(ALL.iter().all(|&l| Lang::from_code(l.code()) == Some(l)));
}

/// Every `t("...")`, `tf("...", ...)` and `en("...")` literal under `src/`.
fn source_keys() -> BTreeSet<String> {
    fn walk(dir: &Path, keys: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() && !p.ends_with("lang") {
                walk(&p, keys);
            } else if p.extension().is_some_and(|x| x == "rs") {
                scan(&std::fs::read_to_string(&p).unwrap(), keys);
            }
        }
    }
    let mut keys = BTreeSet::new();
    walk(Path::new("src"), &mut keys);
    keys
}

fn scan(src: &str, keys: &mut BTreeSet<String>) {
    let b = src.as_bytes();
    for marker in ["t(", "tf(", "en("] {
        for (at, _) in src.match_indices(marker) {
            if at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_') {
                continue;
            }
            // rustfmt may put a long literal on the next line.
            let Some(rest) = src[at + marker.len()..].trim_start().strip_prefix('"') else { continue };
            let mut s = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => s.push('\n'),
                        Some(c) => s.push(c),
                        None => break,
                    },
                    c => s.push(c),
                }
            }
            keys.insert(s);
        }
    }
}

fn holes(s: &str) -> usize {
    s.matches("{}").count() + (1..=4).filter(|i| s.contains(&format!("{{{i}}}"))).count()
}

#[test]
fn every_table_translates_every_key_and_nothing_else() {
    let keys = source_keys();
    assert!(keys.len() > 300, "the scan finds the keys ({})", keys.len());
    for (l, text) in ALL[1..].iter().zip(TABLES) {
        let table = parse(text);
        let have: BTreeSet<String> = table.iter().map(|(k, _)| k.clone()).collect();
        let missing: Vec<_> = keys.difference(&have).collect();
        let stale: Vec<_> = have.difference(&keys).collect();
        assert!(missing.is_empty(), "{}: missing {missing:#?}", l.code());
        assert!(stale.is_empty(), "{}: not in the code {stale:#?}", l.code());
        assert_eq!(have.len(), table.len(), "{}: a key twice", l.code());
        for (k, v) in &table {
            assert!(!v.trim().is_empty(), "{}: empty for {k:?}", l.code());
            assert_eq!(holes(k), holes(v), "{}: placeholders of {k:?} -> {v:?}", l.code());
            assert_eq!(k.matches('\n').count(), v.matches('\n').count(), "{}: line breaks of {k:?}", l.code());
        }
    }
}

#[test]
fn fonts_cover_every_table() {
    let faces: Vec<(&str, ttf_parser::Face)> = [
        ("Fira Mono", FIRA),
        ("Noto Sans JP", NOTO[0]),
        ("Noto Sans SC", NOTO[1]),
        ("Noto Sans KR", NOTO[2]),
        ("Noto Sans Arabic", NOTO[3]),
    ]
    .into_iter()
    .map(|(n, b)| (n, ttf_parser::Face::parse(b, 0).unwrap()))
    .collect();
    let covered =
        |l: Lang, c: char| l.families().split(", ").any(|f| faces.iter().any(|(n, face)| *n == f && face.glyph_index(c).is_some()));
    for (l, text) in ALL[1..].iter().zip(TABLES) {
        let gaps: BTreeSet<char> = parse(text).iter().flat_map(|(_, v)| v.chars()).filter(|&c| c != '\n' && !covered(*l, c)).collect();
        assert!(gaps.is_empty(), "{}: no font has {gaps:?} (run tools/fonts.py)", l.code());
    }
    for l in ALL {
        assert!(ALL.iter().all(|o| o.name().chars().all(|c| covered(l, c))), "{}: a language name doesn't show", l.code());
    }
}

/// An ACHIEVEMENTS row holds one line of about 86 Latin letters; a CJK character takes two letters' room.
#[test]
fn translated_descriptions_fit_one_row() {
    let width = |s: &str| s.chars().map(|c| if c as u32 >= 0x1100 { 2 } else { 1 }).sum::<usize>();
    for &l in &ALL[1..] {
        for a in crate::achieve::LIST.iter() {
            let d = lookup(l, a.desc);
            assert!(width(d) <= 86, "{} {}: {} wide: {d}", l.code(), a.key, width(d));
        }
    }
}
