# 0022 — VERSUS: bases can't be hurt for the first 30 s of a round

Status: accepted (2026-12-08, owner)

## Context
Owner after couch play: a round was won by whoever rushed the other base first; once the first tank fell its base
was gone before it could come back. Two fixes were on the table: a map 4 times bigger, or immune bases at the start.

## Decision
- Both bases shrug off every shell for the first `rules::VERSUS_BASE_GRACE` = 30 s of play (`StageRun.clock`, so
  pauses and the banner don't count, and LAN needs no new state). The shell pops on the base with the armour clink.
- The bases wear the tanks' shield bubble while it lasts; it vanishing is the signal that they're open.
- No bigger map: one TV shows both players, so a 52 x 52 cell field would need split screen or a zoomed-out view,
  and the maps, map rules, HUD and camera all assume the 26 x 26 classic field.

## Consequences
- Rushing wins nothing: the first fight happens away from the bases, and a tank lost there comes back beside its
  base (1 s) long before the winner can drive over.
- Tune the 30 s in `rules.rs` after couch play. If camping the other base after the grace still decides rounds, the
  next step is a bubble while the base's owner waits to respawn.
