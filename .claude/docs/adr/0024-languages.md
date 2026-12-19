# 0024 — Languages: English-keyed string tables, bundled font subsets, block headings where the font has the letters

Status: accepted (2026-12-19, owner: "start implementing language support", plan M31 / Android plan AD).

## Context
The game shipped in English only. The owner wants the UN six (English, Arabic, Chinese (Simplified), French,
Russian, Spanish) plus German, Japanese, Portuguese (Brazil), Korean, Italian, Polish and Turkish, for the Play
rollout. The ~400 strings were literals spread over the UI, the achievement list and BOOT CAMP's script. Bevy's
default font is a Latin-only Fira Mono subset; the 5x7 block font had A-Z and digits only.

## Decision
- **Keys are the English text** (gettext style). `t("PLAY")` returns the current language's line, `tf("STAGE {}",
  &[&n])` fills holes (`{}` in order, or `{1}` `{2}` when a language reorders), `en("...")` marks a constant looked up
  later (achievement texts, settings rows, BOOT CAMP steps). English needs no table; a missing line falls back to
  English. One table per language, `lang/<code>.txt`, blocks of two lines (English, translation), `\n` = line break,
  baked in with `include_str!`. A native speaker reviewing a file sees the English right above each line.
- **The tables can't drift**: a test scans `src/` for `t(` / `tf(` / `en(` literals; every table must hold exactly
  those keys, with the same holes and line breaks. Another checks that the fonts draw every character of every table,
  and that translated achievement descriptions fit their row (86 letters, a CJK character counting two).
- **Fonts**: the full Fira Mono Regular (Latin incl. Polish / Turkish, Cyrillic) replaces Bevy's default font; Noto
  Sans JP / SC / KR / Arabic come as subsets cut to the characters their tables use (`tools/fonts.py`, fontTools,
  ~600 KB together). Text uses a CSS-style family list per language (Fira first, then the Noto faces, Han order by
  language); parley shapes Arabic, runs it right to left and falls back per character.
- **Language choice**: SETTINGS > LANGUAGE (first row): AUTO (the device's language via `sys-locale`, which also
  works on Android, so no new `Platform` knob) or any of the 13 by its native name. `lang=` in `settings.txt`;
  `BT_LANG=<code>` overrides it for smoke runs. Changing it rebuilds the settings screen at once.
- **Block headings**: the 5x7 font got the Cyrillic letters, Ł, an apostrophe and 37 accented capitals (marks drawn
  in two rows above or below; the picture grows, the capitals keep their height). A heading is built from blocks when
  its language has block headings (not Arabic, Chinese, Japanese, Korean) and the font has every letter; otherwise it
  is plain text in the block's colour with a shadow. A heading has a max width (`Heading.wide`) and shrinks to it.

## Consequences
- Every new UI string goes through `t` / `tf` / `en` and into all 12 tables in the same change (the test fails
  otherwise); a CJK / Arabic edit needs `python tools/fonts.py` after it.
- The first tables are machine drafts (marked in their header): a native speaker reviews each before it ships.
- Left out: mirrored layouts for Arabic (only text runs right to left), translated CHANGELOG / OST names / sound test
  names / the bunker's BOSSES rows, non-Latin letters in the world board's name entry, katakana in the block font,
  column alignment in monospace tables for CJK widths. Play listing, achievements in Play Console and trailer cards
  per language are Android-repo work (its plan AD).
