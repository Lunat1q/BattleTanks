# Domain: how the game plays

All numbers live in `src/rules.rs` unless noted.

## Field

- 13×13 tiles of 16 units (208×208). Terrain resolves to 4×4 sub-cells; maps are written in 8×8 cells.
- **Brick** blocks tanks and bullets; a bullet removes a 16-wide × 4-deep strip (8 deep at star level 3).
- **Steel** blocks everything; only star-level-3 bullets break it.
- **Water** blocks tanks (except a star-level-4 player), bullets fly over. **Trees** hide tanks (drawn above them),
  block nothing. A star-level-3+ shell cuts one map cell of trees (16 wide, 8 deep) where it first flies into them,
  then flies on through any further trees untouched.
  **Ice**: releasing the stick keeps a tank sliding for 0.35 s.
- **Base** (bottom centre) inside a brick ring. Any bullet on it — including a player's — loses the game.

## Tanks

- Movement is 4-way. Turning onto the other axis snaps the old axis to the 8-unit grid (only if that spot is
  free), so 16-wide tanks fit 16-wide gaps — the classic feel. Tanks stop flush against obstacles (bisection).
- Tanks block each other, except pairs already overlapping (e.g. after a spawn) may drive apart.
- Spawning takes 1 s (sparkle); spawning tanks block others but can't be hit or move. Players' tanks at a stage's
  start skip it: they are there under the banner, with the 3 s respawn shield, and move the moment it lifts.

### Players
- 2 spare tanks (3 total); +1 every 20 000 points; tank power-up +1.
- **Borrowing** (both modes): a player who has been out 5 s of play (`rules::BORROW_WAIT`) presses A (fire/confirm)
  to take one of the partner's spare tanks and respawn at once. While the partner has a spare, the out player's HUD
  line counts down (`BORROW IN n`) over a bar filling in their colour (owner: the plain `OUT` hid the wait); then
  `A: BORROW A TANK` with the bar full, both blinking gold / white. No spare to give: just `OUT`, no bar.
- Star levels: 0 slow bullet · 1 fast bullet · 2 two bullets · 3 breaks steel / digs deeper / cuts the first trees ·
  4 same gun, drives over water, and is armour. Losing a tank resets to 0 (in EASY MODE: one star less).
- **Armour (level 4)**: an enemy hit doesn't destroy the tank. It blinks for 3 s, untouchable (also by the partner's
  shells), then loses its stars as if the tank were lost (to 0, or to 3 in EASY MODE). Still on water when the
  blinking ends (level 3 can't swim): it sinks and counts as a lost tank.
- The tank's look grows with the level: level 0 has a short barrel, level 1 a long one, 2 twin barrels, 3 a heavy hull
  with side plates, 4 adds floats on the treads; from level 1 bright dots on the hull's back count the stars. Picking up
  a star flashes the tank white for 0.25 s.
- A human tank's spawn shield shows 1P / 2P in the player's colour over it for 1.25 s after it appears (not in
  BOOT CAMP, not on the CPU; a helmet doesn't bring it back).
- Hit feedback: a shell stopped by steel or the field edge throws blue chips back towards the shooter; a hit that armour
  survives (an enemy with HP left: HEAVY, turret, mini-boss, boss; level-4 armour holding) flashes amber at the tank's four corners; a kill
  explodes.
- Respawn shield 3 s; helmet 10 s. Hit by the other player → paralyzed 3 s (no move/fire), no damage — only with FRIENDLY FIRE on.
- Fire on press, auto-repeat every 0.25 s while held, capped by bullets in flight.

### Enemies (20 per stage, roster per stage file, shuffled deterministically per stage number; the first 3 spawns are the roster's weakest, or as many as the file's `opening N` line says: stage 7 opens with 6 LIGHTs, owner: too hard early on)
| Type (results label) | Speed | Bullet | HP | Points |
|---|---|---|---|---|
| Basic (LIGHT) | 30 | slow | 1 | 100 |
| Fast (SCOUT) | 54 | slow | 1 | 200 |
| Power (GUNNER) | 40 | fast | 1 | 300 |
| Armor (HEAVY) | 32 | medium | 3 | 400 |

- Spawn points top-left/centre/right in turn; skip an occupied one. Interval 3.2 s − 0.06·stage − 0.4 in 2P (≥ 1 s).
- At most 4 on the field (1P) / 6 (2P). Enemies #4, #11, #18 flash red and drop a power-up when destroyed (a
  HEAVY after its third hit, not the first; owner).
- AI: on a timer (0.8–3 s; scouts 1.4–4 s so they don't jitter) or when blocked, 45 % head for a target (base 65 %, nearest player 35 %) along the longer
  axis, else weighted wander (down 40 %, left/right 20 % each, up 20 %); never re-picks a blocked heading.
  Running into something it stops 0.25–0.6 s (`rules::BLOCK_WAIT`), half the time shooting what's in front, then
  turns (owner: a boxed-in enemy spun and fired every frame). The turn looks one sub-cell each way (`unstick`): the
  usual pick if it's open, else another open way, else it keeps facing the brick ahead and shoots it until it breaks
  out (buried in brick it digs), else turns to brick; steel, water and walls never count as a way out.
  Fires every 0.4–1.6 s, but never within 0.6 s of a turn (`rules::AIM_TIME`, owner: they swung round and shot in
  the same instant). Enemy bullets pass through enemies.

## Bullets
- Sub-stepped ≤ 2 units. Order per step: tank hit → base → terrain/edge.
- Player and enemy bullets cancel each other (swept rectangles). Two players' bullets don't.

## Power-ups (+500 points; a new drop doesn't replace an earlier one (owner))
A dropped power-up (carrier or mini-boss kill, VERSUS middle drop) vanishes after 20 s if nobody takes it
(`rules::POWERUP_LIFE`, owner); its blink turns fast and deep for the last 5 s (`POWERUP_WARN`). Stashes, secrets and
BOOT CAMP's station items stay until taken. The NES classic had no timer, but its next carrier's spawn replaced the
drop, about 7 spawns (~20 s on early stages) later; here drops pile up instead, so the clock does that job.
Classic drops land on open ground (no brick, steel or water) that a tank can reach from player 1's spawn without
crossing steel or water (tested). Helmet (shield 10 s) · Clock (enemies freeze 10 s, tinted icy) · Shovel (steel base ring 20 s, blinks back to
brick in the last 3 s) · Star (+1 level) · Grenade (destroys all enemies on the field, no points) · Tank (+1 life).
Their icons are 48 px pixel art in the badges' style (navy plate, gold rim, outlined emblem; owner: 32 px too coarse).

## Screen headings (`gfx/art_title.rs` `block_text`, `ui::Headings`)
Every screen heading is built from terrain blocks like the logo, one 5x7 glyph pixel per 8-unit cell: CLASSIC brick,
CITY RUN and HI SCORES steel, LAN CO-OP and WORLD BOARD water, ACHIEVEMENTS and NEW ACHIEVEMENTS gold, SETTINGS
forest, PAUSED ice, GAME OVER brick. The stage banner (STAGE n / STAGE CLEAR) and the results heading are brick in
classic and steel in City Run (DISTRICT n with the district's name under it); in a stage they (and GAME OVER) sit on a dark
plate with a steel rim, so they read over a busy field. Water and trees are lifted brighter
than on the field so they read on black; the banner darkens the field more (85 % at the start, 55 % at the end) so a
brick heading reads over bricks.

## Title (`ui/title.rs`, ADR 0018)
- Menu: PLAY, LAN CO-OP (hosts with `Platform::lan`), HI SCORES, ACHIEVEMENTS (hosts with `Platform::achieve`),
  SETTINGS, EXIT. PLAY is dimmed until someone has joined.
- **PLAY** (`ui/play.rs`) shows a card per mode, left to right: CLASSIC (the highest open stage's mini-map), CITY RUN
  (a slice of the district map's city), VERSUS (two tanks face to face; one player alone offline gets "VS CPU" and
  plays the CPU opponent; over LAN it needs both players, "NEEDS 2 PLAYERS" otherwise). Until BOOT CAMP is finished
  (`Progress::drilled`: `drill=1` in `city.txt` and the cloud copy, or any stage / district already cleared, so players
  from before it aren't sent back) a BOOT CAMP card (the general's portrait) comes first, "NEW RECRUITS START HERE",
  but every mode is open beside it (roadmap 2.6: optional onboarding; skipping it grants neither graduation nor its
  achievements). Once drilled it leaves the cards, and a line sits under them (down to reach it, up back): RERUN BOOT
  CAMP after graduating, BOOT CAMP for players who only cleared a stage. Over LAN there is no BOOT CAMP.
  Each card has its name, a one-line description and how far the players have got ("UP TO STAGE n" / "ALL CLEARED").
  Left/right picks (the cursor is kept between visits), A goes on to the stage tiles or the district map, B back to
  the title; B there comes back to PLAY.
- The logo is built from terrain: "BATTLE" in brick, "TANKS" in steel. When a player joins, their tank drives in
  from their side of the screen (1.8 s, slowing as it parks) and parks beside the logo; it backs out when they leave.
- A **card per player** (pixel-art frame in the player's colour): PLAYER 1 left of the menu, PLAYER 2 right. Joining: A (Space / Enter) from any device that hasn't
  joined takes the first free card; B leaves it.
  - Empty card: a dim tank and a blinking "PRESS A TO JOIN" ("or Space / Enter" on hosts with a keyboard). When a pad
    is on but in no slot, the card says "CONTROLLER FOUND".
    Phone touch controls show as "TOUCH"; with them on and no keyboard, the other card says "CONTROLLER" (a second
    player needs a pad). The selected menu item is gold; the menu keeps room for both arrows, and every label is sized
    to fit its line in all languages (tested).
  - Joined card: the device ("CONTROLLER", "TOUCH", "KEYS WASD", or the machine's name over LAN) and "READY   B leave".
- **Secret bunker** (offline only): on the title press left, right, left, up, up, A ("look left, right, left again,
  cross twice, honk": D-pad + A only, so a TV remote and the touch controls can do it; no B, which leaves a slot or
  quits a TV app from here). Any devices' presses count, in order; the A that finishes it neither joins nor picks a
  menu item. It opens the BUNKER (steel heading), three tabs, left/right to switch, B back:
  CHANGELOG (`CHANGELOG.md`, up/down scrolls), OST (all 24 tracks with a name and where they play; A plays one, then
  the next down the list when it ends; A on the playing track pauses it (PAUSED), A again resumes from there; leaving gives the screen its own music back; follows the MUSIC volume, at 0 it
  says so) and SOUND TEST (every sound effect, A plays). Getting in unlocks Look Both Ways (FUN), whose description
  is the combo's riddle, so the achievement list is the hint.
- **Boss test** (hosts with `Platform::boss_test`: the Android build, not the exe; owner: hidden from players): in the
  bunker press left, right, left, right, up, down, left, right, A, B, B, A (a B that carries the combo on doesn't
  leave). A fourth tab, BOSSES, appears until the game closes: a row per district with its boss's HP and tricks. A
  from a device that hasn't joined takes a free player slot, A from a joined one starts that district's boss fight:
  the view where the camera locks for the boss (`city_map::arena`), only the placed enemies on that screen (gates
  below open), 3 spare tanks each, star level 0; the boss calls in its sentries as usual. A practice run: no world
  board, unlocks, achievements or hi score; won or lost, back to the bunker.
- Under the menu: the local hi score and the controls. The pad line is always shown; the keys line only with
  `Platform::keyboard`.

## BOOT CAMP (`game/drill/`, `ui/drill.rs`, `levels/drill.txt`)
PLAY -> BOOT CAMP (first card until finished, then the RERUN BOOT CAMP line; offline only), one or two players. General Boomsworth (pixel
portrait, left panel) drills the recruits up a road of eight screens to HQ; his words type out in a box under him, the right panel
shows DRILL n / 24, the OBJECTIVE and his TEMPER bar (full after 10 outbursts). No HUD, no lives: tanks never run out.
- **The road** (owner: one reused screen felt thin): each screen is a station. The view follows the recruits up (lead tank 40 units
  above its bottom, City Run's trailing rule, never back down) but stops at the current step's station; the step begins once the
  view is there. Meanwhile the objective says DRIVE ON and a gold arrow bobs at the top of the view.
- The strip of road the camera shows under the view (it is 224 units tall, the field 208) is covered by a dark margin and
  the field's edge line: nobody can drive back down there, and under HQ it looked like a gap (owner).
- **Targets** (owner: the red flag looked sloppy): a glowing gold square (drawn over trees) with a gold arrow bobbing over it;
  any recruit's tank centred on it (within 6 units) meets the goal.
- Stations and steps (any player can do each): 1 start: two talks (A: CONTINUE), drive to a target, shoot through a full-width
  brick wall to one; 2 go round a steel bar, cross the water at its one gap; 3 hide in the trees, stop on a target on the ice;
  4 pick up a helmet, then run a corridor under three wall guns (turrets, gone after the step) while it lasts; 5 pick up three
  stars, then break into a steel vault; 6 pick up a fourth star, swim to an island; 7 the enemy range: stars taken back, then
  one enemy each (LIGHT, SCOUT, GUNNER, HEAVY), three LIGHTs and a grenade, two SCOUTs + a LIGHT and a clock (enemies enter
  at the screen's top corners, then its top middle, away from the recruits; with a grenade / clock all three come at once
  and it appears as they stop twinkling, so they're still there to use it on: owner); 8 HQ's screen (HQ appears with it, ringed at its bottom middle; before that enemies hunt the recruits): a
  shovel, an extra tank, the final exam: six tanks from the top corners, the third flashes and its drop lands on the screen.
  Power-ups appear one at a time on the station's spots. Each goal met: a short grudging praise, then the next. Last: a
  graduation line by how often he got angry, A: DISMISSED (gold banner) and back to the title.
- **Stars**: the vault step keeps every recruit at 3 stars or more, the island step at 4 (a lost tank, or the partner who didn't
  pick them up, gets them back; nobody is left behind). The enemy range takes them back to 0 when its first step begins; by
  then every tank is on that screen, past the vault and the island (tested).
- He gets angry (red face, shouting, steam, shaking; his line in red; temper +1) when a tank is lost, a player
  stuns the partner, or HQ falls; HQ falling (enemy or a recruit's own shell) rebuilds HQ and starts the step over.
  After 40 s on one step he grumbles once (no temper).
- A practice run (`Session::practice`): no hi score, stage log, world board or unlocks, and the tracker counts nothing.
  Finishing it sets `Progress::drill` (saved, synced), which moves it to the line under the PLAY cards, and (hosts with achievements, not in
  EASY MODE) unlocks Basic Training, plus Teacher's Pet with the temper bar empty (owner).
- Map rule (tested, `game/drill/tests.rs`): every target, power-up and enemy spot lies on its station's screen on open ground;
  plain targets are reachable with bricks shot through, the vault only by breaking steel and the island only by swimming
  (neither without); the brick target can't be reached without shooting. The loader rings HQ and floods nothing.

## Classic stage select (`ui/stages.rs`, `game/progress.rs`, ADR 0018)
PLAY → CLASSIC → a 6 × 5 grid of stage tiles, each showing its map in miniature with the stage number. Cleared tiles have a
gold frame, the next unbeaten one a white frame; the rest are dark with a padlock. Stage 1 is open from the start.
Clearing the highest open stage opens the next; replays and clears past it open nothing. The cursor moves only over
open tiles and starts on the highest: left/right step through the stages in order, up/down jump a row, A starts,
B goes back. Saved as `classic=N` in `city.txt` and the cloud copy (see City Run). EASY MODE keeps its own frontier
(see Settings).

## Flow
Title → join (A / Space / Enter) → PLAY → CLASSIC → pick a stage tile → stage banner 1.2 s (world frozen) → play →
all 20 destroyed → 3 s → results tally → next stage. Base lost or every player out → 3 s → game over → title.
30 stages, rosters ramping from mostly LIGHT (1) to mostly HEAVY (30). After stage 30 the maps loop; each lap converts
4 weaker enemies into stronger ones.

## Scoring and the world board (`rules.rs`, `scores.rs`, `ui/board.rs`, ADR 0009)
- Points: kills (100–400 by type), power-ups 500, and a **time bonus** per cleared classic stage, to each player:
  fastest possible clear = 19 × spawn interval + 1 s (the 20th enemy can't arrive sooner); par = fastest + 120 s;
  20 points per second under par, rounded down to tens (max 2400). The clock runs only in play (no banner, no pause)
  until the last kill. City Run has no time bonus; its clear time is what its world boards rank.
- **Results tally** counts up like the classics: row by row, one blip per kill (0.07 s each, 0.35 s between rows), then
  the stage time with the bonus, then the score. A skips the count; then A (after 1 s) or 10 s moves on.
- **Hi score** is kept in `%APPDATA%\BattleTanks\scores.txt` (`hi=`; `normal1=` / `normal2=` and `easy1=` / `easy2=`: fastest clear per district in tenths per difficulty and
  1P / 2P, 0 = none; `city1=` / `city2=` are the older times without a difficulty, kept in the file but no longer shown
  or compared; plus `name1=` / `name2=`: the name last
  entered per slot, prefilled next time), saved on results, game over and the title.
- **World board** (builds with a game key, host with `post_score`): its own screen after the game over screen (A).
  Each player sets a name of up to 7 letters with their own controller, prefilled with their last one (up/down letter,
  A-Z then blank; left/right move; A sends, in 2P once both pressed A; B skips to the title, nothing sent).
  The run's stage log goes to `scores.maxpodolski.com` (game `battletanks`), which recomputes and checks it and keeps
  the top 100 per board (1P, 2P co-op team total). The screen then shows the world rank, the top 3, the two rows above
  ours and the one below, or "offline - score not sent"; A moves on. Runs quit from the pause menu are not sent.
- **City Run boards** (ADR 0010): the district results screen (it shows `TIME m:ss.t`) is followed by the same board
  screen (B skips on to what the results picked: the district map, or the district again), which sends the clear: play time (to the boss kill) and kills per player, ordinary tanks by type plus turrets,
  mini-bosses and the boss. One board per district and player count, fastest first. The server refuses a time below
  the straight drive from the start to the boss at full speed, a clear that does not kill the boss, every turret
  and every mini-boss, or more kills than the district plus its reinforcements hold in that time. The district numbers
  live on both sides (`scores.rs` `CITY_FACTS`, server `CityRules.Facts`); the test
  `city_facts_match_the_maps_and_the_server` fails on a map change until both are updated.

- **HI SCORES** (title menu, between PLAY and SETTINGS; any pad, remote or keyboard): the world
  board's top 10 for one category at a time. Selectors: MODE (CLASSIC / CITY RUN), PLAYERS (1 / 2), and in City Run
  DISTRICT (1-10 with its name). Up/down picks a selector, left/right (or A) changes it, B goes back; the last board
  looked at is kept until the game closes. Columns: rank, names, score + stages cleared (City Run: clear time + kills).
  Ranks 1-3 are gold, silver and bronze; rows with a name this machine last entered are green. Each board is read once
  per visit (`GET ...scores?format=text&take=10&board=<id>`, no key needed): "loading...", "no runs yet - be the
  first!", or "can't reach the world board - A to retry". Classic boards also show this machine's local best. A host
  without `Platform::fetch_board` shows "not available in this build".

**Map rule (tested):** from every enemy and player spawn, a 16×16 tank must be able to reach the base treating
bricks as open and steel/water as walls (`levels::tests::every_spawn_can_reach_the_base`). Watch for: a water gap
that exits straight into steel, and 1-cell (8-unit) open bands between obstacle rows — a tank needs 2 cells.
**Centre lane (tested):** every column over the base ring (map cols 11–14) has steel between the top spawns and the
ring, usually a 4-cell bar a few rows above it, so no enemy can shoot the base straight down the centre; the base is
open only from the sides (`levels::tests::centre_spawn_has_no_free_shot_at_the_base`). Leave 2 open cells between the
bar and any steel/water row above it (tank height).
**Side lanes (tested):** without shooting a brick, every way from a top spawn down to the bottom rows (a tank at cell
row 2 or lower) is at least 30 cells long, straight down being 22, so a scout can't race down an open side lane
(`no_quick_run_from_a_top_spawn_to_the_backline`); most stages put a brick row across the lower half for this.
**No sealed centre (tested):** with map cols 11–14 walled in the lower half, both corner spawns still get round to a
player spawn, so a player parked over the base can't hold every enemy off (`a_tank_in_the_centre_lane_cannot_seal_the_field`).
**No land out of reach (all maps, City Run too):** land where a tank fits but a star-0 tank can never drive to from
 player 1's start (sealed by steel, water or fortress wall; bricks count as open) turns to water when the map loads
 (`levels::flood_pockets`; owner: a drop landed in such a spot in district 7). Tested on every stage and district;
 8-unit specks no tank fits on stay as drawn.
**No pockets (tested):** walking out of any dead end (bricks open, spawns exempt) reaches a junction within 4 cells,
so enemies don't dither in a long blind lane (`no_dead_end_pockets`).

## Controls
| | Controller | Keyboard P1 | Keyboard P2 |
|---|---|---|---|
| Move | D-pad / left stick | WASD | Arrows |
| Fire / confirm | A (also X, RB, RT fire) | Space / F | Enter / Right Ctrl / Num 0 |
| Back / leave slot | B | Backspace | Backspace |
| Pause | Start | Esc | Esc |
| Fullscreen | Settings | F11 / Alt+Enter | |

A host that feeds its own gamepads can tag one as a **TV remote** (`TvRemote`): it has no Start, so Back also toggles
pause in a stage. With `Platform::back_exits_title`, Back on the title with nobody joined quits.

**Rebinding** (`controls.rs`, SETTINGS → CONTROLS, saved in `controls.txt`): a tab per device: CONTROLLER (FIRE,
PAUSE: one set for every pad) and, with `Platform::keyboard`, KEYS 1 / KEYS 2 (UP, DOWN, LEFT, RIGHT, FIRE, PAUSE).
A card shows each action's bindings as key caps (face buttons in their colours), up to 4, then a "+" cap. A on a cap
waits 5 s for the new button or key (Backspace, or a pad's B for keys, cancels; D-pad buttons, Backspace and keys
outside a fixed list are ignored), A on "+" adds one, X / Delete removes one (never the last). An input another action
of the same device has (one keyboard for both layouts) moves over: replacing gives that action the replaced binding,
adding just takes it, and a change that would leave an action with nothing is refused with a red note. RESET puts
the tab back to defaults. The CONTROLLER tab also has **STICK DEAD ZONE** (15-90 % of full tilt in steps of 5, default
50 %, `dz=` in `controls.txt`; left/right or A changes it, RESET CONTROLLER restores it): how far the left stick must
tilt before it moves the tank (owner: a worn stick turned the tank by itself). Remotes and touch keep 50 %. Menus always confirm with A and go back with B (Backspace on keys), whatever is bound;
keyboard menus confirm with the layout's FIRE. TV remotes and touch controls keep the default buttons (a remap could
strand them without fire).

**Touch help** (owner; a host tags its on-screen controls `TouchControls`, `Intent::assist`, carried over LAN):
- Corner slide: a tank stopped by a wall edge with an opening up to 8 units (one cell) to one side slides towards it,
  nearer side first (`tank::corner_slide`, `rules::CORNER_SLIDE`).
- Shell rescue: firing while a hostile shell flies at the tank (its line through the tank's body, within 80 units),
  but facing away or more than 2 units off its line, turns the tank to face it and lines it up if there is room, so
  the shot cancels it; then 15 s before it helps again (`tank::rescue`, `rules::RESCUE_GAP`, `StageRun.rescue`).
- Runs with touch help stay ranked (it makes touch about as good as a pad, not easier than one).

## Settings
The title shows the build version (`Cargo.toml` `version`) bottom-right.

Title → SETTINGS (any controller or keyboard; left/right or A changes, B back). Saved on every change to
`%APPDATA%\BattleTanks\settings.txt` as `key=value` lines; bad or missing values fall back to defaults.
| Setting | Values | Default | Notes |
|---|---|---|---|
| LANGUAGE | AUTO / ENGLISH, DEUTSCH, FRANÇAIS, ESPAÑOL, PORTUGUÊS, ITALIANO, POLSKI, TÜRKÇE, РУССКИЙ, العربية, 简体中文, 日本語, 한국어 | AUTO | first row; AUTO follows the device's language (`sys-locale`; shows which, e.g. `AUTO (DEUTSCH)`), English when it has no table; names in their own script; the screen redraws at once (see Languages) |
| FPS LIMIT | 30/60/90/120/144/165/240/OFF | 60 | own limiter (sleep, spin last 1.5 ms) — works even when VSync is ignored |
| VSYNC | ON/OFF | ON | `AutoVsync` / `AutoNoVsync` |
| FULLSCREEN | ON/OFF | ON | borderless; F11 / Alt+Enter flips and saves it; `--windowed` forces OFF (saved if you then change a setting) |
| SOUND FX | 0–100 % in 10s | 80 % | sound effects (`volume=` in the file); 0 skips playback entirely |
| MUSIC | 0–100 % in 10s | 60 % | music track volume, changes live; 0 stops the music |
| SCREEN SHAKE | ON/OFF | ON | comfort on a big TV |
| SHOW FPS | ON/OFF | OFF | average FPS, top-right, every screen; the number changes twice a second (`FPS_REFRESH`) |
| FRIENDLY FIRE | ON/OFF | ON | ON = classic (players paralyze each other); OFF = player bullets pass through the other player. Two-player runs with it OFF are easier, so they skip the world board (`Settings::ranked`; achievements still count); the row shows `OFF - 2P NOT RANKED` |
| EASY MODE | ON/OFF | OFF | ON = losing a tank (or spending level-4 armour) costs one star, not all of them (City Run districts still start at 0); 2 more spare tanks at the start of a classic run or district try; a 6 s respawn shield instead of 3 s. Stages and districts cleared in easy mode open only for easy mode (`easy_classic=` / `easy_unlocked=` in `city.txt` and the cloud copy; an easy run may start anything either frontier opened). Such runs skip the world board and earn no achievements (the local hi score counts); the row shows `ON - NOT RANKED`. Turning it on opens a popup that explains this: A turns it on, B keeps it off. Saved as `easy_mode` (older files' `keep_power` is read as it) |
| P2 MENUS | ON/OFF | OFF | OFF (`OFF - 1P ONLY`): with both players joined on this machine, menus answer only to player 1's device (owner: player 2 kept changing them): title, PLAY, stage tiles, district map, settings, pause menu, results / game over, VERSUS setup and the rest. Player 2 can still leave their card with B, pause / resume a stage with Start, pick their own draft and board name. A lone player 2, or LAN, is never muted (`input::menu_muted`) |
| VIBRATION | ON/OFF | ON | rumble on the slot's own pad: own tank destroyed (a sad, falling three-pulse), enemy hit (short), kill (medium), mini-boss / boss kill (strong), paralyzed (medium), base lost (everyone, long), power-up (tick) |

A host that owns the window (`Platform::host_window`) hides VSYNC and FULLSCREEN.

Leaving the game (Home, another app, TV off) pauses a live stage, holds the music and cuts sound effects still ringing; on return the pause menu waits.

Controller disconnect → game pauses with a note; any unassigned controller pressing A takes over the slot.

## City Run (`game/city.rs`, `city_map.rs`, `levels/city/NN.txt`)
Title → PLAY → CITY RUN → district map (10 dots on a pixel-art city, dotted roads). Cleared = gold, next = white,
later = locked. Left/right picks among unlocked, A starts, B back. Under the map: the district's name and this
machine's fastest clear for the joined player count (`BEST m:ss.t`), else CLEARED. Unlocks saved to
`%APPDATA%\BattleTanks\city.txt` (`unlocked=N`, classic stages `classic=N`). A district opens only by clearing the one
before it (no gaps; same rule as classic stages). A host with a cloud copy (`Platform::cloud_load` / `cloud_save`,
none on the exe) syncs it at start and after each new unlock: the higher count wins on both sides, and a cloud that
can't be read is never written.

- A district is 15 screens tall (district 1) up to ~20 (district 6); owner's heights for the last four (0.7.20):
  district 7 (Harbour) 460 rows, 8 480, 9 500, 10 520, bastions / mini-bosses / placed enemies scaled with height. Only one field-sized slice is visible: the
  `View`. It follows the lead player (kept at 55 % height) but keeps the trailing tank in view with 16 units (one
  tank) of room below it, so a tank in a notch can still back out, and never scrolls back down. Tanks can't leave the view
  (one the view left half outside may still move along or back in); bullets pop at its edges. The view rises at most
  96 units/s (`VIEW_CATCH_UP`, twice a tank), so after a mini-boss or boss lets go it glides up instead of jumping.
- **District track** (HUD right panel, in place of the enemy reserve): a bar from the start to the boss icon on top,
  gold up to the top of the view (how much of the district you've seen), a 1P dot left of it and a 2P dot right of it
  at each tank's height.
- Every district starts fresh: 3 spare tanks each (one more than classic), star level 0 (upgrades don't carry
  over). Score starts from 0 on every try (per district, like the clear time).
- **Stashes**: brick boxes holding a power-up from the start (`SS` star, `LL` extra tank in the map file; the
  half-row mirroring makes a pair, one per side). Shoot in to collect. Every district has a star pair low down
  and a tank pair further up; a new enemy drop never replaces a stash (tested: `city_map::tests`).
  No stash of any kind on a district's first screen (tested).
- **Secret stashes** (`??` in the map file, 3 per district): a power-up (star, tank, helmet, grenade or clock, fixed
  per district) buried in the core of a solid 4x4 brick block that looks like any other. The core is `Tile::Secret`:
  it blocks like brick, but enemy shells only pop on it (they still chip the bricks around it), so only a player can
  open a secret. Breaking into the core makes the power-up pop out (sound + debris); it then stays put like a stash.
  Each district also has 9 plain look-alike 4x4 brick blocks (3 per secret), so a lone brick block is no tell.
- **End of a try** (`game/city.rs` `report`, `ui/city_results.rs`, roadmap 2.1-2.2): the team's report (enemies
  destroyed incl. sentries and grenade kills, tanks lost, secrets found, how far up the district, boss HP left) is
  counted in `Sim` and frozen the tick the try is won or lost, so the end animation can't change it; it rides in the
  LAN snapshot. All players out: **MISSION FAILED** (DISTRICT n and its name, DISTRICT PROGRESS as a % or BOSS
  REACHED, ENEMIES DESTROYED, BOSS HEALTH LEFT once the boss was there) and General Boomsworth by rank: SOLDIER in
  districts 1-3, SERGEANT 4-6, COMMANDER 7-9, GENERAL 10 ("SO CLOSE" with the boss at 10 % or less). TRY AGAIN is the
  default; DISTRICT MAP the other choice (left/right or up/down, B = map, a 1 s guard against held fire). Boss killed:
  **DISTRICT n CLEAR**, the TIME and, when there is one, the comparison with this machine's best for the same
  difficulty and player count (`BEST m:ss.t   -0:11.3`, green when faster), turrets, mini-bosses, boss, SECRETS n/3,
  TANKS LOST; DISTRICT MAP is the default, TRY AGAIN replays it. Either choice goes on through NEW ACHIEVEMENTS and
  the world board (clears only) first. TRY AGAIN restarts the same district from the bottom: fresh lives, star 0,
  score and log cleared, the same players and difficulty.
- **Campaign ending**. On a non-practice City Run win in The Citadel, **CITY LIBERATED** replaces the
  district clear heading. The gate opens in 1.45 seconds and the last emblem lights at 2.32 seconds.
  The battlefield freezes at three seconds and the report appears at 5.5 seconds. The victory music
  continues into the report. Times and statistics belong to District 10 alone.
  The ending also plays on repeat wins, on Easy and with a late-joining
  partner. A simultaneous team wipe still loses. Bunker practice still returns to the bunker.
- **Medals** (`Progress::medals`, `medals=` in `city.txt` and the cloud copy, merged as a union; roadmap 2.3): three
  per district, each earned on its own run. CONQUEROR: the boss killed. EXPLORER: all 3 secrets found (counts on a
  lost try too). COMMANDER: cleared strictly under the district's target (`progress::TARGET`: 3:00, 3:15, 3:30,
  4:15, 4:45, 5:30, 5:00, 5:30, 6:00, 6:30; provisional, tune from full runs). Any difficulty and player count;
  practice runs earn none; over LAN each machine earns its own player's. Gems under each district dot, and the
  picked district's three medals under the map (`[+]` gold when earned).
- No base. Enemies hunt the nearest player. Placed enemies wake (sparkle) once fully in view, but one wholly above a
  fortress wall whose gate is still shut waits until it opens (owner); every 5th placed
  enemy carries a power-up. Reinforcements drop in at the top every 7 s − 0.35·district − 1 s in 2P (≥ 2.5 s),
  capped like classic (4 / 6 on screen), until the boss appears. None drop while a fortress wall with a shut gate
  is in view (owner: they swamped the turret fight); the fortress's placed guards still wake.
  A drop spot must be free of tanks and of placed enemies not yet awake, and one a tank can drive to from the start
  (gates open; sealed pockets in the street art are skipped, tested).
- **Bastions**: a full-width fortress wall (`=`, unbreakable even at star 3) with turrets and an orange gate (`G`).
  When every turret of a bastion is destroyed the gate opens; a dead turret's spot becomes wall. A live turret stops
  enemy shells (they pass through other enemies), so nothing behind the wall shoots through its notch.
- **Turrets** never move, aim up or down at the nearest player (never sideways into their own wall),
  HP 2 + d/3, 500 pts. **Mini-bosses** 24×24, HP 8 + d, 2 bullets,
  1000 pts, drop a power-up; **boss** 32×32 at the map top, HP 28 + 4d against one player, half as much again against two (32 / 48 in district 1,
  88 / 132 in 10, where Overlord has 30 % on top; owner: they died too fast), 3 bullets, 5000 pts. While a mini-boss or
  the boss is alive the camera holds still. Killing the boss clears the district.
- **HP bars**: the boss and each mini-boss carry a red bar under them (over trees) that shrinks with their HP; they
  also fade to grey as they take damage.
- **Boss attacks** (`game/boss/attack.rs`). The first warning starts 4 s after spawn protection ends.
  For 1.2 s the boss stops, holds its gun and lights the lanes for one attack. Each direction gets three
  shells across a 24-unit band at 0.75 × gun speed. The cooldown after the final volley lasts 8 − 0.35d s.
  Red bands fire both ways from the boss. From District 3 they **echo** once on the same lanes after 0.5 s.
  Amber chevrons point along incoming artillery from the field edges. This attack fires once at the position
  of the nearest active player when the warning began. Spawn order breaks ties. With no eligible player the
  boss signals and fires a red cross instead. Goliath rests longer before its artillery, so its strikes come 30 % further
  apart (every 16.4 s instead of 12.6 s; owner; `BossKit::artillery_rest`). LAN protocol 7 saves the target, cycle index, attack state and timer.
- **Attack cycles** (`rules::boss_kit`). Anvil fires a cross. Jackal alternates the axis closest to its target
  with a cross. Manta opens with a row and Ram with a column, then each fires a cross. Twin Fang doubles
  every cross. Dredger cycles through row, column and cross. Lancer uses the top edge and Viper alternates
  left and top, with a red cross between strikes. Goliath fires from top and left together, then a red cross.
  Overlord opens with a red cross and alternates bottom/right and top/left artillery between red crosses.
- **Signature moves** (`game/boss/special.rs`, roadmap 3.3). After each finished barrage the boss uses its regular gun
  through the cooldown, then its signature move. Boss gun and sentries hold fire for the whole move, recovery
  included; then 4 s (or the barrage gap, if shorter) to the next warning. Timed in 60 Hz steps. Anvil: a ground slam
  expanding from its tracks, breaking brick. Jackal: two shootable hunters chase players and blow up (their blast
  can hit Jackal, credited to the nearest player). Manta: two mortar rounds on separate marked squares 1.3 s apart,
  over cover. Ram: two three-hull charges, each with a fresh 1.2 s rev; brick breaks, steel stops it. Twin Fang: a
  three-shot burst and a heavy round that pierces brick (12 wide); three hits disable a gun for the move. Dredger:
  ploughs forward laying ice, then launches a blade that breaks after two hits. Lancer: the barrel tracks for 0.9 s,
  locks for 0.65 s, then a rail shot through brick until steel. Viper: a turning trail of six venom patches with
  shootable cores. Goliath has no move: armour plates (front 5 hits, sides 2 each, open rear) rotate every 3 s, all
  fight. Overlord: two towers firing artillery, then Ram's charge, Lancer's rail, Twin Fang's guns and a double
  cross; its reactor lies open at the end and takes double damage. Every part has its own model (`gfx/art_moves.rs`,
  owner: they were bare coloured squares), amber lamps show the hits left on it, and a boss whose charge hits a wall
  sees stars. LAN protocol 8 carries the move's state and heavy
  rounds. The bunker's BOSSES rows name each move.
- **Boss driving** (`game/boss/drive.rs`, `rules::boss_style`; owner: bosses kept getting stuck). Between attacks a boss
  picks a spot it can shoot a player from and takes the quickest way there for its whole hull, round steel, water,
  sentries and players. It drives through brick, crushing it at 75 % speed, but prefers open ground. On the way it stops
  to shoot whoever comes into its sights, about 1 s per spot, then moves on; it follows a player who leaves the line.
  Tastes: Anvil and Goliath close in (Goliath slowly, longest stands), Ram closest and through brick, Jackal goes for
  spots nobody aims at, Manta keeps far and strafes, Twin Fang takes the players in turn, Dredger holds the middle,
  Lancer wants long lanes, Viper picks at random, Overlord goes from pursuing to flanking to strafing. Jackal, Manta,
  Lancer, Viper and two of Overlord's three tempers leave the players' lines for 1.5 s after 5 hits on one spot. It
  never moves during a warning. LAN protocol 9 carries the route.
- **HP phases** act once each with a short sting. At 2/3 HP the boss begins replenishing **sentries** after
  the last shot of each red barrage, up to 1 + d/5. Goliath (owner) keeps up only one, called on its own clock every
  18.9 s (`rules::sentry_wait`, half as long again as before; 13.1 s in a rage; LAN protocol 10). They appear with a red square and twinkle on reachable
  ground at least 24 units from every tank, never where they would cut the boss off from over a quarter of its room. They fire four ways between warnings, turn a quarter turn per
  volley, show a barrel each way, have 2 + d/4 HP and give 200 pts but no board kill. Grenades destroy them. They fall with the boss.
  From District 7, at half HP a breakable brick ring rises one cell from the boss, 8 units thick, skipping
  occupied cells. This phase waits through an active warning. From District 5, **rage** at 1/3 HP multiplies
  speed by 1.5 and caps the remaining and future cooldowns at 60% of normal (2.7 s in District 10).
- **Boss identity and warnings** (roadmap 2.4): each district's boss has its own model (`art_bosses`, roadmap 3.2: own hull,
  tracks, turret and barrels; same footprint, hitbox and gun origin; silhouettes differ by more than 5 %, tested) and callsign (ANVIL, JACKAL, MANTA, RAM, TWIN FANG, DREDGER, LANCER, VIPER, GOLIATH,
  OVERLORD; names, not translated). The HUD's district track shows that boss's portrait: grey until it appears, large
  and red while it twinkles in, then red with its callsign. The boss's firing lanes use solid red bands. While
  an echo is due they pulse twice.
- **Respawns**: a lost (or borrowed) tank comes back at the bottom of the view near its start column, on the
  nearest open spot from which it can drive on to the top without going below the view (`city_map::climbable`,
  tested on every view of every district).
- Power-ups: no shovel; grenade only destroys ordinary tanks and sentries. Drops land on open ground in view that a
  star-0 tank can drive to from the start (gates open; `city::Reach`, owner: one landed between steel and water).
- Difficulty per district: enemy mix (`mix` line; district 7 has 4 / 3 / 3 / 2, owner: two HEAVYs at its start were too much), more bastions (3→8) and turrets per wall (2→6), more minis
  (2→5), faster turret/boss fire.
- Map rule (tested): from the start, every mini-boss and the boss is reachable with gates open, and closing any one
  gate cuts the boss off (`city_map::tests`).
- Map validator (`city_gen::sound`, tested on the committed files, and the generator redraws any band that fails it):
  no reachable spot whose only way up means backing down more than 2 cells (the view's room), and every turret has
  no steel or wall in the 6 rows in front of it across its columns and one either side (bricks and water are fine)
  plus a reachable straight shot from below within one screen. No free shots either (`city_gen::free_shot`, owner): a
  spot up to 22 rows below that can hit a turret must lie in that turret's lane, or a neighbour's, with no steel
  between; where the drawn street has steel there, the generator makes it brick, which the turret shoots away.
  District 9's last wall is drawn by hand (`LAST_WALL`): turrets in pairs, brick cover, three guards in front.
- **Looks follow the name.** Maps are drawn by `city_gen` (test-only, `cargo test write_city_districts -- --ignored`)
  from per-theme brushes: Outskirts fields, hedgerows, farms and ponds; Market Row stalls, arcades and fountain squares;
  Canal Ward canals with bridges, terraces and locks; Old Town crooked house blocks, squares, a church and the old wall;
  Ironworks halls, pipe runs, scrap yards and cooling ponds; Frost Park ice fields, frozen ponds and groves; Harbour
  basins with piers, containers and cranes; Rail Yards tracks with wagons, platforms and engine sheds; Citadel Gate
  trenches, bunkers and tank traps; The Citadel steel courtyards, brick mazes, the moat and pillar halls. Each district
  keeps its height, turrets, minis and placed enemies (the world board's district table depends on them). No 8-row
  stretch of street appears twice anywhere in City Run (tested).
- **District landmarks** (roadmap 3.2): each district paints its ground (`art_districts::paving`: Outskirts worn road
  with grass verges, market bays, canal drains, cobbles, plate seams, frost drifts, timber quay, rail beds, Citadel
  parade inlays), kept darker than steel and shells. Citadel Gate keeps the plain floor. The HUD replaces the flag
  with a 24×24 pixel landmark. Outskirts shows a road into the skyline. Its achievement keeps the scarecrow. Citadel
  Gate's bastion gates are iron portcullises with Overlord's star, gone when the gate opens.

## VERSUS (`game/versus.rs`, `versus_map.rs`, `ui/versus.rs`, ADR 0019-0023; plan M18, M27, M28)
Built so far: the duel (V1), NPC armies (V2), setup, draft and rounds (V3), maps from the stages (V4).
- Title → PLAY → VERSUS with both players joined (on one couch or over LAN) opens **VERSUS SETUP** (steel heading; either
  pad): SIZE (LARGE / NORMAL, default LARGE), MAP (tiles in rows of 9 for that size: RANDOM "?" and each map's
  mini-map; a new size starts on RANDOM), NPC ARMY (OFF / 10 / 20 / 30 points, default 20), ROUNDS (1, best of 3,
  best of 5; default 3). Up/down picks a row, left/right changes it, A starts, B back to PLAY.
  The choices are kept until the game closes. RANDOM picks a map of the chosen size by the gameplay dice each round.
- **LARGE** (ADR 0023, owner: on the classic field the first rush decided the round): 52 x 52 cells, twice as wide
  and tall, seen whole: the camera zooms out so the field fills the same part of the screen (tanks look half as
  big; the HUD is unchanged). The bases sit in the middle of each back row, player 1 two tiles left of theirs.
- With armies on, the **DRAFT** comes next: a card per player, each worked with that player's own pad. Rows LIGHT,
  SCOUT, GUNNER, HEAVY (icon in the side's NPC colour, cost, count) and AUTO MIX; up/down picks, left/right takes one
  off or adds one if the points left allow, A on AUTO MIX fills the mixed army, A elsewhere is READY (B takes it
  back). Cards open on AUTO (a new match) or the last armies (a rematch); points need not all be spent, an empty
  army is allowed. Both READY starts round 1; B on a card that isn't ready goes back to setup.
- A match is best of the ROUNDS: it ends once a player has won more than half, or every round is played (most wins;
  equal = a drawn match). Drawn rounds count as played. Player 1 defends the classic
  base at the bottom and starts beside it; player 2 defends the same base turned round at the top and starts at
  the mirrored spot (x 136), facing down. Both bases have the brick ring.
- Maps (ADR 0021): a bottom half of 13 rows, the top half being it turned 180 degrees, so both sides get the same
  field. First the 3 hand-drawn `levels/versus/NN.txt`, then the bottom half of every classic stage that passes the
  map rules (`versus_map::sound`, checked at startup): player 1's spawn and the NPC corners reach the top base (bricks
  open), steel over each ring in the centre lane, no dead-end pockets (as classic). 23 of 30 stages pass (not 6, 8,
  13, 30: centre lane open; not 17, 23, 27: walled off), so 26 maps. LARGE maps: two whole classic stages side by
  side (stage n left of n + 1) as the bottom half, turned for the top; an open court round each base (2 cells round
  the ring, 3 over it) with a 4-cell steel bar on top; the same rules; all 30 pairs pass, so 30 LARGE maps.
- Sides: the players' shells always hit each other, whatever FRIENDLY FIRE says, and destroy the tank (level-4
  armour holds once, as against enemies). Shells of the two sides cancel each other. A base takes damage only from
  the other side: your own shell pops on it harmlessly, and your side's shells (yours and your NPCs') never
  take a brick off your own ring, not even a near miss's strip (owner; `Terrain::bullet_hit_sparing`). For the first 30 s of play both base rings are steel (ADR
  0022, 0023, owner: rushing the other base decided every round; `rules::VERSUS_BASE_GRACE`), flashing back to brick
  for 0.12 s, at first every 2 s, at the end four times a second (`GRACE_FLASH_RATE`), so both players see the grace
  run out. Every steel phase rebuilds the ring; a flash is too short to shoot through, but a star-3 shell breaks
  steel. Then the rings are fresh brick. A shovel during the grace keeps its own 20 s.
- Unlimited tanks (ADR 0020, owner), but each loss in a round waits longer to come back beside the own base:
  1, 3, 5, 7, 10, 15 s, then 5 s more each time, at most 30 s (the spawn twinkle included; `rules::versus_respawn`).
  The HUD shows `LOST n` and, while waiting, `BACK IN n`. Star level 0 each round, a shield on each respawn, no
  borrowing; EASY MODE changes nothing in VERSUS.
- The round ends only when a base falls: the banner shows PLAYER n WINS (gold blocks), or DRAW when both fall on one
  tick. Then VERSUS results: the round's winner ("takes round n (best of N)"), or once the match is decided its
  winner ("takes the match 2 - 1" / "match drawn"); round wins per player, tanks and NPCs destroyed this round. A
  plays the next round (same map, or a new one for RANDOM), or after a decided match a rematch with the same setup
  (through the draft again when armies are on); B goes to the title.
- **NPC armies** (ADR 0019): each player's drafted army (LIGHT 1, SCOUT 2, GUNNER 3, HEAVY 5 points). The AUTO
  mix is one of each kind cheapest first, round after round while the points last (20 = LIGHT, SCOUT, GUNNER, HEAVY,
  LIGHT, SCOUT, GUNNER, LIGHT, SCOUT). The same army comes back every round of a match, shuffled by the gameplay
  dice. One NPC per side every 4 s, at most 4 of a side alive, entering at the two corners of their side's back row
  in turn (a taken corner waits). Every 4th NPC of a side flashes red and drops a power-up when destroyed.
- NPCs are the enemy models in a darker shade of their player's colour, with the enemies' speeds, HP and fire timing.
  They head 60 % for the other base, 40 % for the nearest hostile tank (the other player or their NPCs); their
  wander drifts towards the other side. Same-side rules as the players: own NPCs' shells pass through you and yours
  through them, they can't hurt their own base and hold their fire when the shot would fly into their own base or
  its brick ring (owner); NPCs of the two sides fight each other. Whatever a side destroys counts for its player (owner): NPCs in
  the results' "NPCs destroyed", the other player's tank in "tanks destroyed", whether the player or their army shot.
- **Power-ups** (+500, picked up by players only): dropped by flashing NPCs anywhere a player can drive; with armies
  OFF one appears in the middle band (cell rows 10-15; on LARGE the six rows round the halfway line) every 20 s. In VERSUS:
  helmet and star as usual; the **clock** freezes the other side, player and NPCs, for 5 s (tinted icy); the
  **grenade** destroys the other side's NPCs on the field; the **shovel** turns your own base's ring to steel for 20 s;
  the **tank** makes your next respawn wait one step shorter.
- No world board, no achievements, the local hi score untouched. HUD (roadmap 2.5): match wins (`2 - 1`) where the
  stage number goes, ROUND n in place of the HI line, and on the right `STEEL` with the seconds left of the base
  grace. A human player's respawn shield is a bigger ring in their own colour, so they find their tank among the
  NPCs. Music: its own pool, the fast stage tracks and the mini-boss fights shuffled.
- **CPU opponent** (`game/bot.rs`, roadmap 2.5): offline, one player alone picks VERSUS ("VS CPU" on the card, VS CPU
  heading on the setup); A on the setup seats the CPU (`Device::Bot`) in the free slot for the match and its
  rematches. Its draft card is ready with the AUTO army and shows CPU; the banner and results say CPU / CPU WINS.
  The setup screen and the title release the seat, and menus never take the bot's input. `BT_BOT=1` seats it in smoke
  runs (`BT_VERSUS`, `versussetup`, `draft`, `versus`). In a round it shoots a hostile tank (or the other base once the bases are
  open) that lines up with no steel between, after 0.25 s; otherwise it drives a tank-sized path (bricks shot away)
  to the other player when they come near its base or near it, else to the other base; while the rings are steel it
  waits two thirds of the way there. Never shoots into its own base or ring. Never seated in another mode or over
  LAN.
- **Over LAN** (V5): same flow, each player on their own machine; the setup takes either player's pad, each draft
  card its own player's. Every menu runs in the lockstep, so both machines pick the same RANDOM map and armies; the
  snapshot carries the match and both armies. Menu cursors kept between visits start fresh in each LAN session.

## Languages (`lang/`, `lang/<code>.txt`, ADR 0024)
13 languages: English, German, French, Spanish, Portuguese (Brazil), Italian, Polish, Turkish, Russian, Arabic,
Chinese (Simplified), Japanese, Korean. Picked in SETTINGS > LANGUAGE (saved as `lang=<code>` or `auto`); `BT_LANG=<code>`
overrides it for a run. Every player-facing line comes from the language's table, keyed by the English text; a line
a table lacks shows in English. The tables are drafts until a native speaker has reviewed them (their header says so).
- Fonts: Fira Mono for Latin and Cyrillic, Noto Sans JP / SC / KR / Arabic subsets for the rest (each language's
  own CJK face first, so a Chinese player gets Chinese glyph shapes). Arabic text runs right to left.
- Headings: block letters in the Latin and Cyrillic languages (accents are drawn above or below the letter); plain
  text in the heading's colour in Arabic, Chinese, Japanese and Korean. A heading too wide for its place (the stage
  banner, BOOT CAMP's side panel) is drawn smaller.
- Terms (all languages keep the button names A, B, Start, Backspace, Esc and the 1P / 2P idea): STAGE is the
  language's "level" word (Level, NIVEAU, NIVEL, FASE, ...), CITY RUN a "city assault", BOOT CAMP the army's basic
  training (GRUNDAUSBILDUNG, ENTRAÎNEMENT, УЧЕБКА, 新兵訓練, ...), HQ its usual abbreviation.

## Music (`music.rs`, ADR 0007)
All tracks are normalised to −16 LUFS (linear gain from the MP3 master, see Operational lessons for the
command). One track at a time, chosen by screen: title + settings `menu_music`, City Run map `menu_music_alternative`,
results `victory`, game over `loss` (2). In a stage the screen picks a **pool**: the stage number picks the opening
track (consecutive stages start differently), after that the pool **shuffles**: when a track ends any other track
of the pool starts (never the same twice in a row unless the pool has one; music's own dice, so LAN peers may hear
different tracks). Classic stages 1–10 slow (slow 1–5 + upbeat 1–2), 11–20 medium (5), 21–30 fast (6), by map so
laps restart slow; City Run districts 1–3 slow + medium 1–2 + upbeat, 4–7 medium + fast 1–2, 8–10 fast. A live
mini-boss switches to the `hardfight` pool (5), the boss to the `bossfight` pool (5), each opening on a random
track; when the fight ends the stage pool shuffles on from the track it interrupted (not back to its opener). The pause menu pauses the music. Jingles (stage start, game over)
play over it.

## Achievements (`achieve/`, `ui/achievements.rs`, ADR 0017; list and rules in `achievements.md`)
Only on hosts with `Platform::achieve` (Android: Play Games); the exe has none (no tracking, no menu).
- 58 entries in six groups. Counters (kills, HEAVY kills, bosses, turrets, cancelled shells) show `n / target`;
  hidden ones show `???` until unlocked. Only this device's players count: on a couch both slots, over LAN only
  this machine's. A streak (kills since the last lost tank) and "in one run" counts end with the run: a classic run
  from the title, or one district try. "Without losing a tank" needs the player still in at the clear.
  Secret stashes count for the device whoever broke in.
- Kept in `achievements.txt` (`done=<keys>`, `<counter>=<steps>`) and in the cloud copy after `unlocked=N` (union
  of unlocks, max of counters). Saved and told to the host off the stage (results, game over, title), so a stage's
  unlocks show up there, not mid-fight; the host also hears everything once at start.
- **Badges**: every entry has its own 32x32 pixel badge (painted at startup, no files): a plate in its group's
  colour (classic olive, duo teal, City Run slate, City Run extras violet, combat crimson, fun amber) with a gold rim,
  an emblem that tells the story (stage flags, a scarecrow for the Outskirts, the burning Citadel, popcorn for the
  Backseat Driver...) and a number tag where it has one (10, 1K, 100K). Locked badges are grey; hidden ones a "?".
- **In a stage**, each unlock sends a pixel-art gold star in from the screen's side onto the dark margin beside the
  field (right first, then left; more pairs a little lower, then higher); it swells, then bursts into gold pixel cubes
  with a chime. The run summary still comes after the stage.
- Title → ACHIEVEMENTS: points earned (of 970) and `N / 58`; a tab per group with its count (CLASSIC, DUO, CITY,
  CITY+, COMBAT, FUN); 7 rows per page, each with the badge, name, description and points (gold gem). Unlocked rows
  are gold with a gold edge; counters still running show `n / target` and a progress bar; hidden ones `???`.
  Left/right tab, up/down scroll (scrollbar on the right), B back.
- **NEW ACHIEVEMENTS** (its own screen, before the world board): after a classic game over, or a City Run district's
  results or game over, when that run unlocked something. The rows arrive one by one (slide in, gold flash, badge
  pop, chime), the points total counts up under a twinkling title; A shows all at once, then moves on. Not shown in
  LAN sessions (both machines must change screens on the same tick); the list has them.

## LAN co-op (`net/`, `ui/lan.rs`, ADR 0014)
Title → LAN CO-OP (hosts whose `Platform::lan` is set). One player picks HOST GAME (the screen says "HOSTING AS
<name>"), the other sees that name in the list (JOIN <NAME>) and picks it. Both machines must run the same version
(the list says which version a host runs). Once linked both go to the title with nobody joined; each player joins
with A on their own device and is shown by machine name. Then it is the normal game for two: classic, City Run or VERSUS,
same rules, each machine draws it and plays its own sound and rumble.
- Linked title: PLAY, LEAVE LAN (no HI SCORES / SETTINGS / EXIT). Pause menu: EXIT GAME becomes
  LEAVE LAN. Leaving ends it for both. The host's FRIENDLY FIRE, EASY MODE, open stages and districts apply; the
  joiner's own come back afterwards.
- Unlocks over LAN (ADR 0018): the host's move as always. A stage or district cleared together also counts for the
  joiner, but only from their own frontier: own open stage 3, clear 5 with the host → nothing opens for them (3 and 4
  stay locked); own 5, clear 5, 6, 7 in a row → own 8. Each side saves and syncs only its own progress.
- LAN runs don't go to the world board (the local hi score still counts).
- One machine going to the background pauses the stage on both. A slow or silent partner freezes both screens with
  "waiting for <name>..."; after 45 s the session ends and the remaining player goes on alone (the partner's slot is
  a lost controller: pause, any local pad takes it over). A mismatch found off a stage ends it with "lost sync".
- Input delay picked per machine from the measured round trip (ADR 0015): starts at 3 ticks (50 ms), usually settles
  at 2 (33 ms) on home Wi-Fi, up to 5 on a bad link; the linked title shows the round trip and the delay.

## Known gaps / deliberate omissions
- Languages (ADR 0024): Arabic screens keep the left-to-right layout (only text runs right to left); the CHANGELOG,
  OST names, sound test names and the bunker's BOSSES rows stay English; the world board's names are A-Z only; the
  results / board / HI SCORES columns are padded with spaces, so CJK rows don't line up exactly; no katakana in the
  block font.
- VERSUS: no army count on the HUD (the classic reserve icons stay hidden).
- VERSUS: the CPU opponent has one difficulty and ignores power-ups.
- LAN: two players only, same network, same version; a phone acting as a hotspot host may not be found (the beacon
  guesses a /24 broadcast); no reconnect after a drop.
- The world board can't stop a careful cheat who extracts the key and fakes a plausible stage log (open source).
- HI SCORES shows the top 10 only; the website shows the top 100 of every board.
- City Run best times are local only (`scores.txt`), not in the cloud copy. Times from before the Easy / Normal split
  stay in the file unshown, so a returning player's comparisons start fresh.
- City Run medals don't depend on difficulty: COMMANDER on EASY MODE counts the same as on Normal.- Grenade-killed spawning enemies leave their sparkle to finish (cosmetic).
- Keyboard layouts share Esc and Backspace; both act for whoever is joined on the keyboard.
- Pad bindings are one set for every pad, not per player; the title's hints still name the default keys.
- Variable timestep (dt clamped 0.05 s) rather than fixed; fine at 60 fps vsync, revisit if behaviour drifts
  at very low frame rates.
- No online play, no AI teammate, no level editor (maps are plain text). Network use: the world board (sending runs,
  HI SCORES) and LAN co-op on the local network.
- City Run: the view never scrolls back down.

## Operational lessons
| Symptom | Cause | Guard |
|---|---|---|
| `bevy_a11y = "^0.20.1"` not found | stale local crates.io index cache | delete `Cargo.lock`, `cargo generate-lockfile` |
| Startup panic "Resource does not exist" | `OnEnter(Title)` runs before `PreStartup` commands apply | build `Gfx` in the plugin fn, not a startup system |
| One Esc press joined both keyboard slots | Esc is "start" on both layouts | join only on confirm, never on start |
| Armor enemy looked like player 2 | green tint shared with 2P | enemy palette never uses gold/green |
| ~1000 fps on the owner's PC despite `AutoVsync` | VSync not honoured (driver override / streaming setup) | own FPS limiter in Settings, default 60 |
| New stages walled spawns off from the base | bridge exits into steel; 1-cell open bands between blob rows | reachability test over all stages |
| Co-op stuck: P2 in a pocket beside a pond (only exit under it), the view pinned to P2, P1 couldn't go on | view stopped exactly at the trailing tank's bottom, so backing down was impossible | view keeps 16 units below the trailing tank; `city_gen::sound` rejects pockets needing a longer back-down |
| A turret no shell could reach (steel straight under it, district 4) | street steel landed in the turret's column below the wall | `city_gen::sound`: steel-free rows in front of every turret + a clear shot |
| City map had a river nobody could cross | two stacked bridges not overlapping (tank needs a 2-cell column through both) | `city_map` reachability test |
| Map markers doubled (two bosses) | half rows are mirrored | draw single markers centred on cols 11–14 or as full 26-char rows |
| Enemy killed the base from the centre spawn in 3 shots (stage 1 + 13 more) | open centre column, ring only 2 rows thick | centre-lane cover test over all stages |
| Base needed a full-time guard: most stages had only 2 brick cells between the centre lane and the ring (owner) | brick roof falls in a few shots | steel bar over the ring on every stage, tested |
| A SCOUT rushed in as stage 1's first enemy | roster shuffle can put any kind first | opening wave = 3 weakest, tested |
| A power-up dropped inside steel, another in water (owner) | the classic drop spot ignored terrain | `powerup::classic_spot`: open ground reachable from player 1's spawn, tested on every stage |
| STAGE CLEAR / GAME OVER hard to read in a stage (owner) | brick block letters straight over a dimmed, busy field | banner on a dark plate with a steel rim |
| Stage 6: enemies stuck in the side lanes (owner) | the lanes ran from the top spawns into a corner between steel and water, 17 cells deep | ponds moved inward; `no_dead_end_pockets` |
| Stage 17: a player in the centre lane over the base held off every enemy (owner) | steel pickets with 1-cell gaps; the only way down was the 2-cell gap over the base | wider gaps; `a_tank_in_the_centre_lane_cannot_seal_the_field` |
| 1P: scouts raced down open side lanes to the base (owner; stages 1, 4, 5, 7, 10, 12, 16, 20-22, 24) | straight or 2-4-sidestep brick-free ways from the top spawns to the bottom | brick rows across the lower half; `no_quick_run_from_a_top_spawn_to_the_backline` |
| Smoke runs blasted sound in the room | audio always on | audio plugin skips when `BT_SHOT` / `BT_MUTE` is set |
| 10 fps on a TV-class GPU (Mali-G57), CPU idle | Bevy's default 4x MSAA + bloom passes at 1080p, each ~halving fps | `Msaa::Off` everywhere (sprites are pre-anti-aliased); bloom is `Platform::bloom`, off on such hosts: 56 fps |
| New tracks came as AAC `.m4a` (48 kHz, cover art, ~−27 LUFS) | Bevy decodes only our Vorbis, and `every_track_decodes` wants 44.1 kHz | same ffmpeg line as the MP3s (`-map 0:a -vn` drops the cover); `.m4a` masters gitignored |
| Looping music would hold ~55 MB per song | rodio `repeat_infinite` buffers every decoded sample | play once (DESPAWN), respawn when it ends |
| New track failed `every_track_decodes` (`UnrecognizedFormat`) | MP3 cover art became a Theora video stream in the .ogg | encode with `ffmpeg -i x.mp3 -map 0:a -vn -map_metadata -1 -af volume=<-16 − measured LUFS>dB -ar 44100 -c:a libvorbis -q:a 1 x.ogg` (measure with `-af loudnorm=print_format=json -f null -`) |
| Stage music restarted from its pool's opener after a mini-boss died (owner) | a pool change started fresh, forgetting the track the fight cut in on | `music::handover` keeps it in `Music.before`, the stage pool goes on after it |
| City Run enemy spun in place at the bottom of the view until culled | the scrolling view left it half outside, and the edge test blocked every move | the edges only stop a move further out (`tank::leaves_view`) |
| City Run reinforcement stuck in a bastion wall, spinning | dropped into a turret's notch (open ground until the turret wakes), then the turret woke on top of it | drop spots skip pending spawns |
| Turrets easy in co-op: one player beside the turret, the other shooting it from below | turret aimed along the longer axis at the nearest player, i.e. sideways into its own wall | `enemy::turret_dir`: up or down only |
| City Run reinforcement stuck for good at district 5's left edge above a bastion (owner) | dropped into a pocket sealed by steel and the wall (open ground, so the drop check passed) | drops only on cells reachable from the start (`city::Reach`); placed enemies too (tested) |
| Screen jumped when a City Run boss died | the camera lock let go and the view snapped to its target in one frame | `rules::VIEW_CATCH_UP` caps how fast the view rises |
| HUD jumped sideways when a player went out and "A: BORROW A TANK" showed (owner) | side panels grew from their content width (`flex_basis: auto`), so the longer line widened one side | panels `flex_basis: 0`: equal split whatever the text |
| City Run: a player kept respawning in a pocket, unable to get out or even die (owner, district 7) | respawn took the first open spot at the bottom of the view; that one's only way out ran down through brick, under the view | respawns only on `city_map::climbable` cells (no going down to get up) |
| A flashing HEAVY dropped its power-up on the first hit; a second bonus kill took away the first drop (owner) | classic rule: drop on first hit, one power-up on the field | drop on the kill, drops pile up (`combat::tests`) |
| LAN: a few resyncs a minute in every mode, no player at fault; dumps showed one machine starting play a tick later | `advance_phase` (Intro → Play) and the pause menu were unordered against `Sim`, whose run condition reads the phase and the pause | `StageFlow` set, ordered before `Sim`; LAN smoke now 360 hash checks, no resync |
| City Run: enemies appeared behind a shut fortress wall and shot players through a turret's notch (owner) | placed enemies woke on being in view, reinforcements dropped at the view top past the wall, enemy shells passed through enemies | `CityRun::shut_wall`: placed enemies above it wait, no drops while it is in view; turrets stop enemy shells (`combat::shields`) |
| City Run drop landed between steel and water, out of reach without star 3 (owner, district 7) | City Run drops checked only for open ground; districts 3, 5, 7, 10 and stage 13 had sealed land | `levels::flood_pockets` at load + City Run drops on `Reach` cells; `no_land_out_of_reach` tests |
| BOOT CAMP's right panel jumped up and down nonstop on the talk steps (owner) | the blinking `A: CONTINUE` switched between text and an empty string; an empty line has no height, so the centred column re-laid out on every blink | the line keeps its text, hidden by alpha, no blink |
| BOOT CAMP's arrow drew under steel and water as a child of the target, though its z was above them | (not chased) the child sprite sorted by a z its parent's didn't reach | one free arrow entity that follows the target |
| BOOT CAMP crashed silently as the view reached the gun corridor (0.8.1, owner) | the helmet step is a `Clear` step; it looked up an enemy spot on a station with none (index out of bounds) | `foe_spot` returns `None` there; test over every `Clear` step |
| BOOT CAMP's road arrow flickered at the top middle between steps (owner) | it showed while the step hadn't begun, and `begun` drops for a frame on every step change | `Drill::on_the_road`: read off the view's position, not `begun` |
| BOOT CAMP's new bottom edge line flickered (owner) | the line and the dark margin under it were two sprites at the same z: their draw order swapped per frame | the line a little in front (`z::TREES + 0.75`) |
| Teacher's Pet's description ran off its ACHIEVEMENTS row, cut mid-line (0.8.2, owner) | 102 letters wrap past a row's one line | shortened; `descriptions_fit_one_row` caps them at 86 |
| VERSUS NPCs still broke their own base's ring though they hold fire into it (owner) | a shell finds brick on its 4-wide line but clears a 16-wide strip, so a shot skimming past the ring (or into brick just over it) took ring bricks | a side's shells never clear its own ring (`bullet_hit_sparing`), tested |
| A test's `run_system_once` failed "Resource does not exist" after `world.clear_entities()` | Bevy 0.20 keeps resources as entities, so clearing entities drops them too | despawn the test's own entities instead |
| The owner's fullscreen game minimised whenever a trailer recording started (`BT_REC`) | the debug exe is a console program: started on its own it opened a console window that took the focus; the game window also opened focused on the main monitor | the recorder's window opens hidden and unfocused, then shows on a second monitor (`rec::place`); start it with `Start-Process -NoNewWindow`, ffmpeg with `CREATE_NO_WINDOW` |
| Trailer pilot tanks spun on the spot (owner) | the goal and the shot line flipped as a boss drifted along the 6-unit slack; dodges stepped out of a shell lane and steering pulled straight back in | slack by target size + hysteresis on the facing way, goals kept 0.6 s, no steering into a shell's lane, about-turns held 0.6 s; `BT_PILOT_LOG` counts turns |
| Trailer boss fights: boss hiding in a corner body-blocked by the pilots, pilots hugging it, then a pilot shuttling up and down under it (owner) | the boss was told to stop near a pilot; pilots went for its face; player 2 slid into the boss's row from right under it and the back-off drove it straight back | `BT_BOSS_MID` boss patrols the middle, pilots duel from `STANDOFF` on whichever line is nearer, back off with hysteresis (`CLOSE` / `CLEAR`) |
| A translation table test reported the EASY MODE popup's text as "not in the code" | `cargo fmt` moved the long literal onto the line after `en(`, and the key scanner wanted `en("` | the scanner skips whitespace after the parenthesis |
| City Run bosses got stuck, up to 35 % of their driving time (owner) | they drove like ordinary enemies: random turns, a 4-unit look ahead that saw no tanks or sentries, and shells that dig a lane half as wide as the hull | `boss/drive.rs`; `net::tests::boss_drive` simulates every boss: under 5 % stopped, never over 1.5 s |
| District 9's last fortress fell without any risk (owner; 56 of 208 turrets in all) | steel just past the 6 checked rows stopped the turret's shell, while a tank half a step aside still hit the turret | `city_gen::free_shot` over all districts |
| Boss sentries fired four ways from one barrel; Jackal's hunters, Overlord's towers and the stun looked like missing textures (owner) | sentries borrowed the bastion turret's sprite; the moves' parts were drawn as plain rectangles | `gfx/art_moves.rs` has a model for each; a test checks the sentry's four barrels |
| Overlord lost the second volley when hit from 17 to 16 HP | Rage reset the timer used to infer a pending echo | Track the echo explicitly and apply the shorter cooldown after it fires |
| BOOT CAMP's GRUNDAUSBILDUNG / ENTRAÎNEMENT heading ran off the screen's right edge | a block heading is as wide as its text; the side panel grew with it (a flex item's minimum width is its content) | `Heading.wide` caps the width and the heading scales down; panels `min_width: 0` |
| `adb pull /sdcard/...` "no such file" from Git Bash | MSYS rewrites the remote path to `C:/Program Files/Git/sdcard/...` | prefix `MSYS_NO_PATHCONV=1` |
