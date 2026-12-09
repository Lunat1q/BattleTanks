# 0023 — VERSUS: a LARGE field, seen whole and zoomed out; a CPU opponent for testing

Status: accepted (2026-12-08, owner). Supersedes ADR 0022's "no bigger map" and its untouchable bases (the 30 s
grace stays, as steel rings).

## Context
On the classic 26 x 26 cell field a duel was a race: whoever reached the other base first won, and after the first
death the base couldn't be held. ADR 0022 added a 30 s grace on the bases. The owner preferred the bigger fix: a map
four times bigger, which ADR 0022 had ruled out because one TV shows both players. A zoomed-out view answers that.

## Decision
- **Size** is a VERSUS SETUP row above MAP: LARGE (default) or NORMAL. LARGE is 52 x 52 cells (416 x 416 units,
  twice as wide and tall); each size has its own map list, and a new size starts on RANDOM.
- **LARGE maps** are made, not drawn: two whole classic stages side by side (stage n left of stage n + 1, the last
  wrapping to stage 1) are the bottom half, turned 180 degrees for the top, like ADR 0021's maps. The stages' edges
  meet under the base, so the loader clears a court round it (2 cells round the ring, 3 over it) and puts a 4-cell
  steel bar on top. The same `versus_map::sound` rules apply (reach, centre-lane steel, no pockets); all 30 pairs
  pass.
- **Field geometry follows the terrain**: `Terrain` has a width (`cols`; `SUBS` everywhere but LARGE), the base
  ring, `base_pos`, `levels::steps` / `fits` and the VERSUS spots (`versus::bases` / `spawns` / `npc_spawns`, now
  functions of the field width) read it. Player 1 still starts two tiles left of the base, NPCs in the back corners.
- **View**: `View.size` is the visible square's side (`FIELD`, or the whole LARGE field). The camera centres on it
  and widens its `FixedVertical` height by the same factor, so the field fills the same part of the screen and the
  HUD panels keep their size; everything on the field is drawn at half size. Off a stage the camera is back to 1x.
- **Base grace as steel** (owner: instead of untouchable bases with a shield bubble): for the first 30 s of play
  both base rings are steel, flashing brick for 0.12 s at a rate rising from one every 2 s to four a second, so
  the end is plain to see (`versus::grace_ring`, numbers in `rules.rs`). Each steel phase rebuilds the ring like the
  shovel; a flash is too short to shoot through. The ring is steel under the round's banner already and fresh brick
  when the grace ends. A shovel's steel keeps its own clock. The bases themselves can be hit again: a star-3 shell
  breaks steel, so a fully powered tank can still crack a ring early (it is earned).
- **CPU opponent** (`game::bot`, `BT_BOT=1`): a test aid so the owner can try VERSUS alone. Player 2's slot becomes
  `Device::Bot` once player 1 joins; the bot makes that device's input from the field (path on the cell grid, bricks
  shot away, aims when a tank or the open base lines up, reaction 0.25 s), readies at once in the draft and does
  nothing in other modes. Offline only, not in any menu.

## Consequences
- Tanks are half as big on screen on LARGE: fine on a PC monitor; check readability on the TV.
- A LARGE round takes longer (a straight crossing is ~9 s instead of ~4 s); the 30 s grace, its flash rates and the
  respawn waits may want tuning (`rules.rs`).
- The LAN snapshot carries the terrain width and `Match.large`.
- A real "VS CPU" choice would need a menu entry, a fair difficulty and a card on PLAY for one player; not built.
