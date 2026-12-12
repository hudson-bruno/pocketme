# CAMBER

Hover-ship racing on real 3D tracks made of polygons: hills and dips,
banked turns, a jump, tunnels, open edges you can fall off. Eight ships,
three laps, three tracks. It is the console's 3D showpiece. An original
game: its name, ships, entrants, tracks, looks and screens are made
for this console and copy no other racing game.

(The name is the owner's choice. The picture shows `NAME` from
`src/lib.rs`; the name is also spelled in `LOG`, in `Cargo.toml` and
`Cargo.lock`, in the tests' `use camber::`, in `art.txt`'s header, in
`INFO.TXT` and here.)

## How to play

You fly a hover ship a hand's width above the road. It has no wheels:
the nose turns, but the ship keeps sliding the way it was going, and a
turn the road takes under you carries you to the outside unless you
steer into it. B is the brake (both **air brakes**). L and R are the
**carve**: hold one through a corner and the ship swings its nose into
the turn and keeps its speed; the turn heats the vanes, and letting go
pays the heat back as a **sling**, a short push above top speed. In
the air, L and R together are the **dive**: the ship drops to the road
much faster, and letting go just before it lands pays a sling too.

### The rules

- A race is **three laps** against seven rivals; you start at the back
  of the grid. Every ship is its own entrant with its own colours:
  yours is magenta with yellow edges (YOU), the rivals are TIDEWAY
  (blue), CINDER (red), SAFFRON (yellow), VERDANT (green), CHALK
  (white), BASALT (dark grey) and MARIGOLD (orange); no rival has
  yellow edges. A count of 3, 2, 1, GO starts it. The results show every
  ship's place and time; the others go on racing behind the panel
  until they are over the line.
- **TIME TRIAL** is the same track alone; the results show the total
  and the best lap. The title shows the best lap of this session for
  the chosen track and class.
- **Walls** cost speed, and a hard hit (more than 4 m/s across the
  road) also takes one level off your sling chain; your carve goes on
  (see "Lost" below). There is no shield, no limp and no recharge lane any more
  (removed on 2026-12-12, so that speed is the only thing a race is
  about).
- **Boost pads** (two arrows on the road) push you to 145 % of your top
  speed for a moment and speed you up faster.
- **Falling**: open edges and the jump's gap have no walls. A ship that
  leaves the road falls and is put back on the road after a moment,
  slowly and passing through the others for a moment ("ghost"). A wall
  further on holds a ship only from the road's side: one more than
  1.5 m past its line (`WALL_REACH`), out over the drop, keeps falling
  and is not pulled back in.
- **Flying out**: above every wall but a tunnel's runs a catch fence
  (two flickering energy beams on posts). A ship higher than the fence
  when it reaches a wall flies over it, out of the track, explodes (OUT)
  and is put back on the road like a falling one (see "The catch fence
  and the dive" below).
- **Bumps**: ships push each other apart side by side, and the one
  behind gives a little speed to the one in front (3 tenths of the
  difference, once a bump, `REAR_LOSS`). Since 2026-12-12 a nose-to-tail
  bump also shoves the faster ship behind to one side, clear of the tail
  in one bump as in a kart game (the overlap and half a metre more in
  about a sixth of a second, `REAR_CLEAR`, plus 3 m/s across,
  `REAR_PUSH`; the one in front a third of both the other way), so it
  slides past instead of riding the other's tail: the side it was
  already on, else the way it was moving, else the side with more road.
- The rivals follow the racing line, each in its own lane, steer round
  a ship ahead to pass, take the pads, and brake for what each turn
  allows. Three of
  them fly a ship equal to yours, the other four a slower one (see
  "The rivals" below). They
  **carve** with your buttons and rules (see "The rivals' carve" below)
  and, like you, pull both air brakes or none. They do not ram: a
  rival closes on a ship right in its track only gently until it has
  found room beside it. A ship that has finished touches nobody. They can
  be bumped, they hit walls and they can fall. A rival steers by the
  way it travels (the slip of a drift counts), but below 30 m/s the
  slip counts less, so two ships bumped nose to nose at a crawl turn
  away instead of holding each other. Before that rule, rivals on
  GLACIER could stay under 8 m/s for up to 53 s; now the longest such
  stretch is under 2 s (MEASURED (PC), random-key races, 2026-11-18).
- **How a rival holds its line** (repaired 2026-11-22, not yet seen on
  the board). The nose's turn rate moves only a quarter of the way to
  the stick's each tick, so the pilot used to lag, overshoot and swing
  from side to side about once a second (the weave the owner saw, also
  on your own ship after the finish, where the pilot takes over). Now
  the pilot asks for four times the change it wants, plus one unit past
  the rounding, so the rate lands on its wish in about a tick (since the
  rivals' rebuild also while carving, where it steers by the carve's own
  model of the slip). It aims at a pad as
  soon as the pad lies between the ship and the point it looks at, not
  only once that point is on the pad. And the baked racing line moves
  at most 0.5 m per 8 m segment on each side (`LINE_STEP`, reaching
  `LINE_REACH` = 10 segments: the move starts earlier and ends later),
  so the aim no longer jumps up to 5.75 m between two segments; where
  the line crosses from one side to the other both sides move, so the
  largest move between two segments is now 1 m (LAGOON, FURNACE) and
  0.5 m (GLACIER). MEASURED (PC), `tests/steer.rs` and `tests/laps.rs`
  `handover`, 2026-11-22: alone on a straight started 3 m off the line,
  the first overshoot fell from 0.46 to 0.93 m to 0.01 to 0.11 m (58 to
  126 m/s) and the swing is gone after about 1.3 s instead of 4 to over
  30 s; in races the rivals hit fewer walls and finish 2 to 10 % sooner
  with the same difficulty numbers. The steps and every table are in
  a report kept outside the repository.

### The carve and the sling

- **Start**: at speed (108 km/h or more), on the ground, press L or R.
  The way is the way the stick points as you press; with the stick in
  the middle, L carves left and R carves right. The nose starts turning
  smoothly (no kick), so a press alone costs no speed.
- **Hold**: while L or R stays held (either one), the nose keeps turning
  the carve's way: about 47 degrees a second with the stick in the
  middle, up to 94 into the turn, down to 3 out of it. The stick only
  makes it tighter or wider; it never turns it back. The ship's path
  follows the nose with a lag (about 16 degrees behind it in the middle,
  31 at full lock), so the nose points further into the turn than the
  ship goes, and the speed is kept: a carve costs 1/700 of the speed a
  tick, while a normal turn scrubs 1/12 of the slip off every tick.
  One carve at a time: the other button starts nothing new.
- **Heat**: the vanes heat with how far the ship **really turns**: the
  road's own turn under the ship plus how far the path points into the
  carve's side of the road, weighted by speed (full from 216 km/h). Steps
  at 30, 55 and 85 degrees: most corners reach step 1, the long ones 2,
  the hairpins and the biggest sweepers 3. The tail throws sparks under
  the hull (grey dust, then orange, red, white-hot; each step longer),
  and three marks low in the middle of the screen fill (step 3 blinks).
  In the NOSE view two small sparks rise from the bottom edge beside the
  marks. Holding on a straight or wiggling the stick does not heat
  faster: on a straight the path can only point so far across the road
  before the wall (crossing the whole road at full lock can just reach
  step 1, which does not pay: see below).
- **Let go**: the **sling**, stronger and longer by step. With the
  reward (row B, chosen 2026-11-22, see below) step 1 pushes for 1.5 s towards
  123 % of your top speed, step 2 for 2.25 s towards 134 %, step 3 for
  3.25 s towards 146 % (even without A). Letting go before step 1 pays
  nothing. While an air brake is pulled the sling does not push, but
  its time still runs out (so braking into the next corner is not
  undone by the sling). And the **settle**: the slip a carve held
  at least 12 ticks (0.2 s) leaves is turned into the path over the next
  16 ticks without losing speed, so letting go does not scrub speed off.
  A shorter press (a tap) leaves no settle and pays nothing.
- **Chain** (asked by the owner on 2026-12-10): a let-go while a sling
  still runs adds its step's time to what is left (at most 8 s,
  `CHAIN_TICKS`) and its step to the sling's level, up to 6
  (`CHAIN_MAX`): levels 1 to 3 are the steps above, 4, 5 and 6 push
  towards 158, 170 and 182 % of your top speed (`CHAIN_TOP`). With
  SPEED FX each level has its colour: orange, red, white, blue, violet,
  gold (level 6 also flickers white). The rivals chain too (same rules).
- **Lost**: a hard wall hit (more than 4 m/s across) takes a running
  sling down one level of its chain (the last level ends it). The carve
  goes on through any wall (since 2026-12-12, the owner's wish), but the
  wall's push turns the path back and takes that much heat away. Nothing else takes heat away (since
  2026-12-10): before, holding the stick against the carve could swing
  the path back out of the carve's side and lose heat. More than 8 ticks (0.13 s) off the
  ground ends it too (a crest, the jump; a short hop keeps it, and in
  the air the carve has no grip of its own), and so does slowing below
  79 km/h.
- **Touch**: in the bottom strip of the screen (below y 100 of 120), a
  finger far left or far right starts a carve that way; anywhere in the
  strip the finger keeps it going (and steers it tighter or wider);
  lifting the finger or moving it up out of the strip lets go.

Every number of the carve is in one commented block at the top of
`src/race.rs` (`CARVE_*`, `HEAT_*`, `REWARD`):

| Constant | Value | What |
|---|---|---|
| `CARVE_START_SPEED` | 30 m/s | no carve starts slower |
| `CARVE_END_SPEED` | 22 m/s | a carve ends (heat lost) slower than this |
| `CARVE_PICK` | 40 / 256 | the stick decides the way when pushed more than this, else the button |
| `CARVE_WIDE` / `MID` / `TIGHT` | 8 / 120 / 240 (256ths of 100 deg/s) | the nose's turn: stick full out / middle / full in |
| `CARVE_GRIP` | 20 | the slip turns 1/20 of the way back to the nose a tick, keeping the speed (on the ground only) |
| `CARVE_DRAG` | 700 | the carve loses 1/700 of the speed a tick |
| `CARVE_SETTLE` / `_PART` / `_MIN` | 16 / 4 / 12 | after letting go: 16 ticks of settle, 1/4 of the carve's slip turned into the path a tick, only after a carve held 12 ticks |
| `CARVE_WALL_SPEED` | 4 m/s | a wall hit faster than this across ends the carve |
| `CARVE_FULL_SPEED` | 60 m/s | heat counts in full from this speed, less below |
| `HEAT_1` / `2` / `3` | 30 / 55 / 85 degrees | the heat's steps |
| `CARVE_AIR_TICKS` | 8 | ticks off the ground a carve survives |
| `REWARD` | top 1260 / 1370 / 1500, 90 / 135 / 195 ticks, pull 30 (row B below) | the sling of each step: top speed (1024ths of your own top), ticks of push, and the pull (1/30 of the gap to the sling's top a tick) |

### The carve's reward (row B, chosen 2026-11-22)

The owner asked for a bigger reward (2026-11-22): last round's sling
(row D) made a good carver only about 6 % faster on the best lap.
Three stronger rows (A, B, C) were built beside it, and the owner
played the four rows on the board (through a temporary title line,
since removed) and chose **row B** on 2026-11-22. Only row B is in the
game now: `REWARD` in `src/race.rs`. The table and the measurements
below are kept as the history of that choice. The heat steps stay at
30 / 55 / 85 degrees.

| Row | Top, steps 1 / 2 / 3 (1024ths of your top) | Push, steps 1 / 2 / 3 | BRISK: best lap / three laps | STEADY | WILD |
|---|---|---|---|---|---|
| A | 1140 / 1195 / 1260 (111 / 117 / 123 %) | 70 / 105 / 150 ticks (1.2 / 1.75 / 2.5 s) | 8.6 / 5.2 % faster | 7.6 / 6.8 % | 3.8 / 0.7 % |
| **B (chosen)** | 1260 / 1370 / 1500 (123 / 134 / 146 %) | 90 / 135 / 195 (1.5 / 2.25 / 3.25 s) | 11.2 / 7.1 % faster | 11.1 / 9.2 % | 5.6 / 4.1 % |
| C | 1450 / 1620 / 1820 (142 / 158 / 178 %), pull 1/24 | 180 / 230 / 255 (3 / 3.8 / 4.25 s) | 13.0 / 9.9 % faster | 17.5 / 15.7 % | 7.3 / 5.3 % |
| D (last round) | 1130 / 1180 / 1240 (110 / 115 / 121 %) | 30 / 45 / 65 | 5.3 / 1.6 % faster | 4.0 / 3.4 % | 1.2 / -1.8 % |

MEASURED (PC), 2026-11-22, a bench kept outside the repository (the same
model pilots as `tests/laps.rs` `reward_table`), TIME TRIAL, the
scripted good carver against the same pilot without L or R, the three
tracks summed, nine starts a quarter metre apart on each, with the
sling stopped by the air brake). Aimed at 9, 12 and 15 % at BRISK: A and B
are close to 9 and 12 %, C reaches 13 % (15 % at BRISK would need a
pilot that brakes less for the next corner; at STEADY C gives 17 %).
B was proposed as the default before the owner played the rows: close
to the 12 % aim, and the step 3 top (146 %) throws the ship into the
next wall less often than C's 178 %. The owner chose B on the board.

The highest speed in a sling (MEASURED (PC), same runs, BRISK): row B
85 / 95 / 104 m/s for steps 1 / 2 / 3 on GLACIER, row C 100 / 112 /
124 m/s. No row makes the good carver fall after a sling (0 falls in
every run).

For every row, at BRISK: carving from side to side on the straights
makes the three laps 0.7 to 4.2 % slower and its best lap at most
0.4 % faster; taps in the corners make the three laps 0.9 to 1.6 %
slower; carving edge to edge on the straights 9 to 12 % slower.
Letting go costs nothing (the settle), and the third step needs as
much turning as before. At WILD taps cost more on FURNACE (8.7 %
slower over three laps: a tap's small turn there knocks the ship into
the next wall; the same with every row).

At WILD the scripted good carver gains less (row B: best lap 13.7 %
faster on LAGOON, 1.7 % slower on FURNACE, 5.2 % faster on GLACIER;
three laps 13.4 %, 1.5 % and -1.4 %): at 86 m/s its slings throw it
into the next wall more often. A pilot who lets go earlier at WILD
would do better; the scripted one is kept as it was.

**The air brake stops the push.** Before this rule the sling pushed
on while the scripted pilot braked for the next corner, and with row B
it hit walls more often in the 2 s after a let-go (MEASURED (PC),
before and after the change; the run files are kept outside the
repository: hard wall
hits in the 2 s after a let-go with the sling against the same runs
with the sling taken away, STEADY +25.9 % before and +4.1 % after,
WILD +18.1 % and +4.7 %, BRISK -3.0 % and -0.4 %).

### The catch fence and the dive (2026-12-11)

The owner's idea (2026-12-11): on the big jumps a ship flew so high
that it met the wall before it came down, and the walls held it as if
they reached the sky. Now the walls keep their height and a **catch
fence** stands on them; and a **dive** brings a ship down fast, with a
reward for letting go of it as late as possible.

- **The fence.** Its top is 2.5 m above the road (`WALL_TOP`). Below
  it a wall holds a ship as always. A ship whose height is above it
  when it reaches a wall passes over (the fence takes three quarters of
  its sideways speed), flies on outside the track and **explodes** when
  it comes down to 1 m above the road's level or after 1 s outside
  (`OUT_TICKS`), whichever is first; then it is put back on the road as
  after a fall (OUT shows, the screen flashes red with SPEED FX on, and
  the carve is lost). A ship that comes back over the fence before that flies on.
  A tunnel's walls reach its roof: they hold at any height. The fence
  is drawn as two energy beams (1.75 m and 2.4 m) with posts near the
  camera.
- **The dive.** Press L and R together in the air (on the touch strip:
  a finger in the middle). While both are held the ship falls with
  three times the pull (`DIVE_GRAV`), at most 40 m/s, and **charges**:
  every metre it falls while held is charged (at most 30 m,
  `DIVE_CHARGE_MAX`), so a bigger flight charges more. A dive is let
  go when either button is released; pressed again in the same flight
  it goes on charging from what it had. The rules since 2026-12-12 (the
  owner's: "more forgiving", with a little extra for the sweet spot):
  - the flight went at least 1 m above the hover height (`DIVE_HIGH`)
    and the dive was held at least 0.2 s (`DIVE_MIN`, 12 ticks); it
    lands on the road (not the gap, not outside the walls);
  - **held to the ground**, the charge is kept and paid when you let go
    on the road (at the latest after 2 s, `DIVE_KEEP`): a blinking
    `LET GO` shows it, and the engine's trail flickers violet;
  - **let go in the air**, it is paid at touchdown (the tick of the
    let-go still charges). At most 10 ticks
    before touchdown (`DIVE_PAY`) the rest of the fall counts too, as if
    held, and the charge gets a bonus: **GOOD DIVE** +25 %, at most 4
    ticks **PERFECT DIVE** +50 % (`DIVE_BONUS`). Let go earlier, only
    what was charged until then is paid;
  - the pay is a sling: step 1 under 5 m of charge (after the bonus),
    step 2 under 11 m, step 3 above (`DIVE_STEP`), and 4 ticks of push
    a metre on top (`DIVE_TICKS_M`, at most 120, `DIVE_EXTRA_MAX`).
  A dive pays like a carve's let-go, so it starts or adds to the chain.
  MEASURED (PC), `tests/dive.rs`: from 12 m up a fall alone takes 73
  ticks to the road and a dive 42; of the 41 ticks one can let go in,
  21 are too early for a bonus, 5 GOOD and 4 PERFECT. Ticks of push:

  | flight | held to the ground | GOOD | PERFECT |
  |---|---|---|---|
  | 2 m | 93 | (too short) | 97 |
  | 4 m | 101 | 105 | 154 |
  | 7 m | 158 | 166 | 170 |
  | 12 m | 238 | 250 | 262 |
  | 20 m | 270 | 286 | 310 |

  Until 2026-12-12 a dive held to the ground or let go too early paid
  nothing, and a flight's top decided a step more; the owner found that
  too strict.
- **The cues** (the owner's wish, 2026-12-11: when to let go was hard
  to see). While the player's ship is in a flight that can pay
  (`high`), the game looks ahead (`Ship::land_in`: the race's own rules
  for the air, the steering left out, at most 90 ticks) and shows what
  a let-go now would earn:
  - a **gauge** right of the ship: the ticks to the ground fall past a
    cyan GOOD band onto a gold PERFECT one; over it the height (`19 M`),
    right of its top the charge while diving (`+4 M`, violet), beside
    the marker `L+R` before the dive, `LET GO` in the GOOD window, a
    blinking `LET GO!` in the PERFECT one, `NO ROAD` in red where it
    would land in a gap or outside the walls. A dive must be held 12
    ticks to pay, so the cues only promise what it can earn
    (`Land::hold_pays`): a young dive shows `HOLD` and violet, and no
    `L+R` once the ground is too near for a dive to be held that long;
  - a **target** on the road where it comes down: a gold inner ring and
    an outer one closing on it a quarter metre a tick, in the same
    colours (violet too early);
  - while diving, **wind streaks** rush up past the ship and the
    engine's trail takes the cue's colour;
  - a pay throws a **shock ring** out around the ship with sparks (gold
    PERFECT, cyan GOOD, violet otherwise; wider for a step 3), the
    camera jolts, and the note says the grade and the charge
    (`PERFECT DIVE`, `8 M +50%`; `DIVE`, `18 M`).
  The look ahead only looks: the race never calls it. It said the
  grade right for every let-go of a 12 m drop, and for all 83 of the
  rivals' let-gos on real flights (MEASURED (PC), `tests/dive.rs`;
  the steering in the last ticks is what it leaves out). The ring and
  the sparks need SPEED FX; the gauge and the target show always.
- **The rivals dive** at BRISK and WILD, not at STEADY: after the top
  of a high flight, with no gap in the next 8 segments, they hold both
  until they are a few ticks from the road (`DIVE_AIM`, per class and
  per rival: BRISK 9, 13 and none; WILD 8, none and 13 ticks). So they
  land sooner and some of them earn GOOD dives; none is aimed at
  PERFECT. Since a dive pays however it is let go (2026-12-12), the
  pack (the rivals of a pace under 1024) does not dive: its dives
  closed its gap to the fronts at GLACIER WILD to 2.7 % (`tests/pace.rs`
  wants 3 %). A rival's dive may pay a higher step than its class's
  carve lets go at: the dive's step comes from its fall.

What it changed (MEASURED (PC), 7 seeds, catch-up OFF and LIGHT, the
scripted pilot as ship 0, which does not dive; LAGOON and FURNACE have
no flight high enough and are unchanged to the hundredth):

| GLACIER | rivals' mean finish before | after | fly-outs per race (all ships) | rivals' GOOD dives per race |
|---|---|---|---|---|
| STEADY | 85.80 s | 85.80 s | 0 | 0 |
| BRISK | 72.89 s | 71.88 s | 0 | 9.0 |
| WILD | 62.51 s | 61.07 s | 1.9 | 18.6 |

With a bigger flight paying more (the same run, later that day): BRISK
72.01 s, WILD 60.36 s; per race at BRISK 4.1 dives paid a step 1 and
4.9 a step 2, at WILD 2.4 a step 1 and 15.6 a step 2 (a GOOD dive after
a big flight); fly-outs and falls as above.

With the charge (2026-12-12, the pack not diving): BRISK 72.09 s, WILD
61.02 s; dives paid per race at BRISK 1.6 a step 1, 4.2 a step 2 and
0.8 a step 3, at WILD 2.2, 2.4 and 5.9; fly-outs per race BRISK 0.07,
WILD 2.6; falls BRISK 0.07, WILD 0.21.

At BRISK the falls into GLACIER's gap went from 1 in 14 races to 4
(the scripted pilot's too): the rivals' new landing times change who
is beside whom at the gap. The scripted pilot does not dive, so these
are not what a player gains.

### The rivals' carve

The rivals carve with the same rules as you: a press with the stick in
the middle, the stick held for the arc the pilot wants, letting go
where the corner ends, a wall comes close, the stick is pulled hard
against the carve or the class's heat step is reached. Which corners:
a fixed hash of the ship, the lap and the corner's place, so a race
plays the same every time. They throw the same sparks as you, at any
distance: beyond 16 m from the eye the sparks grow with the distance
(up to 4 times at 64 m) so a carving rival far ahead still shows a few
pixels. The skill is one row a class, `SKILLS` in `src/race.rs`:

| Class | Corners carved | Lets go at | Room it wants to both walls | Least turn over the next 64 m | Rest after a let-go |
|---|---|---|---|---|---|
| STEADY | 52 / 256 (about one in five) | step 1 | 3 m | 4000 (22 degrees) | 40 ticks |
| BRISK | 170 / 256 (two in three) | step 2 | 3 m | 4000 (22 degrees) | 30 ticks |
| WILD | 240 / 256 (nearly all) | step 3 | 2.5 m | 4000 (22 degrees) | 20 ticks |

The least turn of STEADY and BRISK was 6000 (33 degrees) until
2026-12-12: on the long, flowing LAGOON no bend turns that much, so
they hardly carved there (0.3 to 0.5 % of their ticks at STEADY, 2.5
to 2.9 % at BRISK); with 4000 it is 9 % and 32 %. The rest is for a
carve the same way again: into a corner the other way (an S, the last
carve's side is `Ship::last`) a rival waits only a quarter of it.

They never press with less than that room to either wall, nor slower
than 40 m/s (144 km/h; you can from 30 m/s), nor in a corner that
turns less than the class's least turn over the next 64 m (a short
kink pays no sling, so a press there is wasted). Overall a bit more
than half of the rivals' carves pay a sling, but not in every class
and track (MEASURED (PC), a bench kept outside the repository, all eight
ships computer-driven, seeds 0 to 6, so all 7 grids): 3,634 of 6,144
let-gos paid, 59.1 %. On LAGOON / FURNACE / GLACIER: STEADY 38 / 27 /
78 %, BRISK 64 / 46 / 72 %, WILD 64 / 58 / 68 %. Under half on LAGOON
STEADY (38 %), FURNACE STEADY (27 %) and FURNACE BRISK (46 %). Before
the turn rule, with rooms of 4 / 5 / 2 m, it was as low as 6 %.
`tests/rivals.rs` asks for at least a quarter in every class and track
(since the rebuild: of the carves they pick, with STEADY on FURNACE let
through at 10 %, where it presses more short carves; it measured 15 %
on the PC after the rebuild and 11 % after the least turn went to 4000
on 2026-12-12).

The one-sided air brake the rivals used to pull in tight turns is gone:
you cannot pull one. Against last round (MEASURED (PC), the same bench,
7 grids, before and after the change; the run files are kept outside
the repository; last
round had the one-sided brake, no rival carve, WILD 1024 and row D, so
the change is not the brake's alone), hard wall hits per race, before /
after:

| Track | STEADY | BRISK | WILD |
|---|---|---|---|
| LAGOON | 23.6 / 36.6 | 55.3 / 116.7 | 91.7 / 137.9 |
| FURNACE | 62.1 / 37.3 | 99.4 / 104.3 | 131.1 / 156.3 |
| GLACIER | 4.4 / 1.4 | 37.3 / 53.6 | 58.3 / 100.3 |

The rivals now carve and hit more walls in most cells (fewer only on
FURNACE STEADY and GLACIER STEADY). A clean driver (no L / R) won WILD
1 / 0 / 1 times in 7 on LAGOON / FURNACE / GLACIER before and 0 / 0 / 0
after (measured on the PC before and after the change; the run files
are kept outside the repository).

(These numbers are from before the rivals' rebuild below. Since then
every class also carves each corner it reaches over its plan's speed,
for the grip; `tests/rivals.rs` counts those carves apart.)

### The rivals (rebuilt 2026-11-22)

The owner beat every class easily, so the rivals were rebuilt against
the owner's own three recorded LAGOON races (one per class, replayed
on the PC with the console's race check matched). Nothing is given to
a rival that your ship does not have: a rival tick, put into your ship
with the same controls, moves it to the very same state
(`tests/rivals.rs`).

**Ships.** `PACE` in `src/race.rs`: the top speed and the planned
corner speed of each rival's ship, in 1024ths of the class's (your ship
is 1024). The seed turns the list round over the grid.

| Rivals | Ship | Slower than yours |
|---|---|---|
| three "fronts" | 1024, 1024, 1024 | 0 % (your own ship) |
| four "pack" | 968, 952, 936, 920 | 5.5, 7.0, 8.6, 10.2 % |

**Skill: one row a class** (`SKILLS`, the same code for every class and
track, so it carries to every track). No deliberate mistakes: the easy
class is only slower.

| Class | Corner speed it dares, of the plan (`dare`) | Both air brakes when over that by | ... while a sling pushes (`sling_brake`) | Carving, plans with this share of the tightest carve's turn (`carve_rate`) | Carves every corner it reaches over its plan (`need`) |
|---|---|---|---|---|---|
| STEADY | 940 / 1024 (8 % under) | 1/12 | 1/3 | 700 / 1024 | yes |
| BRISK | 1100 / 1024 (7 % over) | 1/12 | 1/5 | 700 / 1024 | yes |
| WILD | 1350 / 1024 (32 % over) | 1/12 | 1/5 | 700 / 1024 | yes |

Less over the planned speed it only lifts off the thrust; the one-side
air brake is gone. While carving the planned speed is what the carve's
turn rate can still follow (no grip runs out in a carve), so the rivals
brake later and corner faster than before. The aim keeps clear of the
room a carve needs and of a road narrowing ahead.

**No ramming.** A ship ahead in a rival's own track (within 24 m, and
across less than the bump box's width plus 0.3 m) caps its speed at that ship's
speed plus 1/30 of the gap a tick (`FOLLOW_CLOSE`), so it closes in
about half a second, until the steering has found room beside it. The
steering looks for that room sooner the faster it closes (from 16 m
plus 60 ticks of the closing speed, `PASS_LOOK`).

**In the air** (since 2026-12-12; a ship is in the air from 0.3 m over
its hover height). A rival used to steer at full lock in the air and
come down nose first into the next wall. Now it aims twice as far
ahead as on the road (`AIR_LOOK`, 42 ticks of its speed against 21),
where it will come down, steers only a sixth of what it lacks towards
that, and pulls both air brakes when the road turns more than
`AIR_TURN` (3000, 16 degrees) within its next second of travel and
there is no gap in that second (over a gap it keeps every metre).

**Jumps.** A rival keeps its thrust on for a jump's gap from 6
segments (48 m, `JUMP_LOOK`) before it while it is slower than the
speed that clears the gap (`CRUISE_JUMP_SPEED`, 60 m/s), and no
over-speed brake there. The slower pack of STEADY (top 58 m/s, the pack
5 to 10 % under that) fell into GLACIER's gap at 43 to 47 m/s; so a
rival whose top is under that speed gets its full pace (1024, no
slower ship and no catch-up) on the 20 segments (160 m, `JUMP_RUN`)
before a gap. Faster classes keep their pace there (with WILD also
raised, its fly-outs went up).

**The round of 2026-12-12** (MEASURED ON THE PC, rivals alone, all
eight ships computer-driven, catch-up OFF, seeds 0 and 3; before is the
long LAGOON with the shield, after is this round: no shield, the rear
push, the least turn 4000, the quarter rest into an S, the air driving
and the jump run-up). Leader's time / last ship's time in seconds and
hard wall hits, seeds 0 and 3:

| Track, class | Before | After |
|---|---|---|
| LAGOON STEADY | 322.5 / 360.6, 327.9 / 362.7 | 318.4 / 358.9, 326.2 / 360.1 |
| LAGOON BRISK | 256.1 / 294.9, 262.5 / 295.6 | 236.0 / 276.6, 242.5 / 273.1 (walls 8, 3; 1 fly-out) |
| LAGOON WILD | 191.2 / 215.1, 194.2 / 217.7 (walls 18, 7) | 185.9 / 217.0, 199.2 / 219.8 (walls 5, 5) |
| FURNACE WILD | 47.8 / 54.0, 49.2 / 53.8 (walls 24, 41) | 47.5 / 55.1, 48.3 / 55.7 (walls 21, 21) |
| GLACIER BRISK | 61.3 / 77.7, 66.9 / 78.8 (walls 32, 27) | 61.3 / 78.9, 65.3 / 79.1 (walls 2, 1) |
| GLACIER WILD | 54.4 / 63.5, 56.8 / 64.4 (walls 46, 42; 4 + 4 fly-outs) | 50.7 / 63.4, 55.7 / 62.8 (walls 3, 9; 2 fly-outs) |
| all 18 races | 250 hard wall hits, 8 falls and fly-outs | 83 hard wall hits, 3 falls and fly-outs, every ship finished |

Over seeds 0 to 6 (63 races) after the round: 309 hard wall hits, 2
falls, 13 fly-outs (12 of them GLACIER WILD, about 1.7 a race against
4 before, all at the landing into the 90 degree turn after the long
drop); the LAGOON WILD leader's mean 190.4 s. With the old full-lock
air steering the same 63 races hit 812 walls with 13 falls. The last ships
finish about as before (a second or two later at most); the gap to the
leader grew where the leader got faster. Tried and left out: a smaller
`CARVE_BEND` (FURNACE WILD's walls 164 to 245), WILD's least turn 3000
(GLACIER WILD 27 fly-outs) and the jump run-up's pace for every class
(GLACIER WILD 31 fly-outs).

**LAGOON's back half rebuilt (2026-12-12, later).** From the SEA LEAP
to the end of the pier the old back half had many small bends (25 to
40 degrees): a carve there paid little and the chain fell to 0 to 2.
Now the lighthouse, cliff, cave, mangrove, pier and spiral are few
bends of about 95 to 115 degrees at 2.75 to 3.05 degrees a segment,
0 to 3 segments apart, one before the leap and one right after it,
the spiral split in carves that chain, 1 to 2 segments straight where
the side changes. The lap is 905 segments (7,240 m) against 804; the
pier is shorter (328 m against 720), with one swing. MEASURED (PC), the
test carver of `tests/laps.rs` (laps 2 and 3, 30 runs per class over
rests and press thresholds), share of runs whose chain reaches 5 or 6
in each section, before / after:

| Section | WILD | BRISK |
|---|---|---|
| LIGHTHOUSE | 0 / 26 % | 83 / 80 % |
| CLIFF | 0 / 26 % | 13 / 66 % |
| LEAP | 0 / 26 % | 0 / 66 % |
| CAVE | 0 / 66 % | 0 / 66 % |
| MANGROVE | 0 / 100 % | 0 / 100 % |
| PIER DASH | 0 / 100 % | 0 / 100 % |
| SPIRAL | 0 / 76 % | 0 / 100 % |
| HOME RUN | 0 / 53 % | 66 / 100 % |

The harbour and the causeway stay at 100 %. One BRISK carver lap
holds the chain at 6 in every section. WILD falls short of it from the
lighthouse to the leap: at its chain-6 speed (about 156 m/s) a tight
carve started from the middle drifts outward 6 to 7 m in 8 segments of
a 3 degree bend, so the carver lets go at 25 to 30 degrees (no heat
step) and the sling runs out. The road holds about 2.3 degrees a
segment at that speed, not the carve limit's 600/v; WILD needs the
pilot to start the carve on the outside. Races (all eight ships
computer-driven, catch-up OFF), leader / last ship in seconds, seeds 0
and 3, every ship finished, no falls and no fly-outs:

| Class | Seed 0 | Seed 3 |
|---|---|---|
| STEADY | 358.2 / 408.0 | 367.8 / 407.8 |
| BRISK | 249.6 / 290.7 | 254.9 / 297.6 |
| WILD | 183.6 / 220.6 | 194.4 / 225.4 |

Over seeds 0 to 5 no fall and no fly-out on LAGOON (before: 1 BRISK
fly-out at the leap, 1 WILD fall on the cliff); seeds 6 to 11 had one
WILD fly-out at the cave's mouth. The slowest STEADY ship now needs
about 410 s, so the tests' race caps went from 400 s to 480 s. The
most triangles in one LAGOON picture at HIGH (`what_every_setting_costs`,
MEASURED (PC)): CHASE 998, FAR 1,009, NOSE 947, CHASE at 60 975
(before 954 / 958 / 918 / 967), all under 1,086. Scenery per 100
segments: lights 19 (21 before), pillars 11 (14), roof 11 (8), open
edge 5 (11), pads 1.5 (2.5).

**Against the owner's recorded races** (MEASURED ON THE PC with
`examples/refghost`, LAGOON, catch-up OFF, the owner's path as a ghost
the rivals steer round): the leading rival finished, before / after:
STEADY +27.8 % / +12.0 % (owner 0:58.93, leader 1:06.00), BRISK
+14.2 % / +2.5 % (owner 0:49.20, leader 0:50.43), WILD +23.5 % /
-0.04 % (owner 0:41.51, leader 0:41.50). The other fronts finished
3.3 to 6.9 s behind the leader in these three races (rivals alone on
LAGOON over the seven grids: 1.6 to 5.4 s), and some pack ships finished
less than 1 % behind the fronts' mean: the fronts lose time in traffic,
passing the pack from where the grid put them. A person who did not race those
three races may find it otherwise; that is for the board to show.

Hard wall hits and rival-to-rival contacts (MEASURED ON THE PC,
`tests/contacts.rs`, rivals alone, seven races on each of the three
tracks, before / after): wall hits STEADY 116 / 30, BRISK 1,009 / 254,
WILD 1,734 / 1,130; rival contacts in all 63 races 112 / 91, fewer in
STEADY (58 / 17) but more in BRISK (24 / 30) and WILD (30 / 44), where
the fronts now pass the pack far more often. The test asks for fewer
wall hits in every class and no more contacts in all; the table is
printed by `contacts_table`.

### The catch-up

A title setting, CATCH-UP: LIGHT (the default) or OFF. With LIGHT a
rival far behind you along the race flies a little faster and one far
ahead a little slower, both ways the same. Its size (`CATCH_FREE`,
`CATCH_FULL`, `CATCH_MAX` in `src/race.rs`): nothing while the rival is
within 40 m of you, then the rival's pace (its top speed and the corner
speed it plans) changes evenly with the gap, up to 20 / 1024 (2.0 %) at
200 m and beyond, never more. At BRISK's 72 m/s top that is at most
1.4 m/s. Only while the race runs and neither you nor that rival has
finished; never in a time trial. On the run-up to a jump's gap a rival
of a class slower than the gap needs flies at its full pace anyway (see
"Jumps" above). OFF leaves every ship as it is. A
recording's header carries the setting, so a replay knows it.

### After your finish

Your ship is flown home by a quiet pilot of its own (`Race::cruise`),
not the rivals' racing pilot: both air brakes while it is over 3/4 of
the class's top, then no thrust down to half the top and just enough
to hold that (faster before GLACIER's jump, so it clears the gap), no
carve, and it eases back to the racing line along a long look with half
the racing pilot's pull, so the nose settles instead of swinging.

### The tracks

Every road is **110 % wider** than first built (`WIDEN` = 210 since
2026-12-12, half as wide again as the 140 before, the owner's wish; in
`src/track.rs`; 110 from 2026-11-21, the owner's wish, and 140 since
2026-12-10, for the faster ships): the pieces' half widths of 5.5 to
7 m are scaled once while the tracks are baked, to 11.6 to 14.7 m
(23.1 to 29.4 m wall to wall). Walls, tunnels, the jump and the scenery follow
the baked width; the grid stays two by two, 3 m either side of the
middle. The racing line and the rivals' rules (room to the walls, the
carve's room) still see the road as it was at 110 (`pilot_half` in
`src/race.rs`, `line_room` in `src/track.rs`), so the extra width is
spare room on both sides: with it the computer's pilot driving your
ship hits a wall 1.75 / 4.25 / 4.5 times a race on LAGOON / FURNACE /
GLACIER (WILD, four grids), against 6 / 8.5 / 10.75 at 110 and 2 /
7.75 / 6.5 at 125, with the same finish times within 1 s
(`tests/width.rs`, MEASURED (PC)).
CAMBER has no map.

| Track | Length (COUNTED) | What it has |
|---|---|---|
| LAGOON | 7,240 m (905 segments of 8 m) | a grand coastal circuit nearly all in curves a carving ship takes flat out: harbour esses, a causeway of sweepers, a lighthouse sweeper, a cliff, a leap, a sea cave, mangrove sweepers, a pier and a spiral down to the line; from the lighthouse on, few big bends (about 110 degrees each) close together, one on each side of the leap, so the chain built in the esses lasts to the line (since 2026-12-11; 6,432 m with the first back half, 1,248 m before) |
| FURNACE | 1,112 m (139 segments) | narrow and twisting in a red desert: two tunnels, a hairpin |
| GLACIER | 1,488 m (186 segments) | big climbs and drops through ice, a jump over a gap, open edges on the high road |

### Speed classes

| Class | Top speed | A wall costs |
|---|---|---|
| STEADY | 58 m/s (about 209 km/h) | half |
| BRISK (default) | 72 m/s (about 259 km/h) | all |
| WILD | 86 m/s (about 310 km/h) | all |

The rivals' ships and skill per class are under "The rivals" above
(since 2026-11-22 the class's own `rival_top` and `pace` are gone: the
fronts fly your ship, the pack 5.5 to 10.2 % slower ships, and the
class's skill row sets how hard they corner). The turn speeds the
rivals plan for are made once per track for a fixed sideways grip, the
same in every class.

The rest of this section is from before the rivals' rebuild (kept for
the record; the rebuilt rivals are much faster, so these wins no longer
hold). On 2026-11-18 (MEASURED (PC), scripted pilots over seven
seeds per track and class, all three tracks): a scripted beginner (reacts 0.1 s
late, wobbles, lets go of thrust now and then) won about half the
STEADY races and was mid-field or behind in BRISK and WILD; a clean
racing line without brakes won every STEADY and BRISK race and about
two WILD races in three; holding thrust alone never won.

Once the rivals carved, before their rebuild (MEASURED (PC), 2026-11-22, a bench kept
outside the repository, the same model players as `tests/laps.rs`
`rivals_and_places`, the live game with the reward (row B), the
player on the last grid place, seeds 0 to 6: the grid is the seed
modulo 7, so these are all seven grids), wins out of 7 for
LAGOON / FURNACE / GLACIER:

| Class | Clean driver (no L / R) | Good carver | Bad carver (taps, abuse) |
|---|---|---|---|
| STEADY | 5 / 6 / 7 | 7 / 7 / 7 | 5 / 7 / 6 |
| BRISK | 0 / 0 / 0 | 6 / 6 / 6 | 0 / 0 / 1 |
| WILD | 0 / 0 / 0 | 6 / 6 / 1 | 0 / 0 / 1 |

The aim (ESTIMATE of what feels right): in STEADY a driver who never
carves can win; in WILD winning needs good carving. It holds on LAGOON
and FURNACE. It misses on GLACIER at WILD (the good carver wins 1 of
7, places 2, 6, 3, 2, 1, 6, 8), where the scripted good carver gains
little even in a time trial (see above): the rivals' WILD row and
`rival_top` cannot fix that without letting the clean driver win too;
the carver (or the reward at WILD) would have to change. These scripted
players are not people; the owner beat every class easily, which is
why the rivals were rebuilt against the owner's own races.

### Controls

| Pad | What it does |
|---|---|
| left stick or d-pad left/right | steer |
| A or the right trigger | thrust |
| L / R | the carve (see above); both together in the air: the dive |
| B or the left trigger | the brake (both air brakes) |
| X | next DETAIL (while racing) |
| Y | next VIEW (while racing) |
| SELECT | 30 or 60 pictures a second (while racing) |
| START | pause menu |

The **touch screen** alone can fly a whole race: a finger down thrusts
and steers towards itself (its distance from the middle of the screen
is how hard); in the bottom strip (the bottom sixth) and far to one
side it carves that way, and anywhere in the strip it holds the carve
(in the air, a finger in the middle of the strip dives; a finger never
brakes: lift it to coast). A tap on the top strip
pauses. In
the menus a tap on a line chooses it or steps its value; a tap outside
the pause panel closes it.

In the menus: up and down pick a line, left and right change a value,
A or START chooses, B or START closes the pause menu.

### Settings

All on the title; DETAIL, RATE, VIEW, SPEED FX and MAP also in the pause
menu, and DETAIL, RATE and VIEW on X, Y, SELECT while racing. Every option stays selectable; the default
is a pick, not a limit.

| Setting | Options | Default |
|---|---|---|
| TRACK | LAGOON, FURNACE, GLACIER | LAGOON |
| CLASS | STEADY, BRISK, WILD | BRISK |
| MODE | RACE, TIME TRIAL | RACE |
| DETAIL | LOW (16 segments ahead, no trees), MID (24), HIGH (32, everything near) | HIGH |
| RATE | 30 FPS, 60 FPS | 60 FPS |
| VIEW | CHASE (behind and above), FAR (further back), NOSE (no ship in view) | CHASE |
| CATCH-UP | LIGHT (rivals far behind a little faster, far ahead a little slower, at most 2.0 %), OFF | LIGHT |
| SPEED FX | FULL, LIGHT (each effect at half strength), OFF (the picture as before) | FULL |
| MAP | ON (the track's plan on the left, see below), OFF | ON |
| BACKDROP | RACE (a made-up race, filmed), SHIP (your ship turning on the grid); title only | RACE |
| AUDIO | ALL, FX (the effects and the engine, no music), MUSIC (the music alone), OFF; title only | ALL |

The race runs in fixed ticks of 1/60 s, so the rate and the detail
never change the race: both rates run the same race (tested).

### The map (2026-12-10)

With MAP ON, the race shows the track's plan seen from above on the
left, under your place: a light line on a dark shadow, a small chequer
at the start, each rival as a dot in its body colour on a dark square,
and your ship on top as a white square with a dark border. The plan
keeps its shape and fills a 40 × 40 pixel box (`track::MAP_W`,
`MAP_H`); the fit (`track::MapFit`: corner, scale, size) is worked out
with the rest of the track's bake (see "Tracks in RAM"), so nothing is
worked out per picture but the dots. A ship is drawn where the road's
middle is at its distance along the track (its sideways place is under
a pixel at this scale). The line joins every second segment's middle,
or fewer on a long track: at most 96 strokes (`hud::MAP_LINES`). It
cost about 1.3 KB of code when added; `tests/map.rs` checks that every
track's plan fills its box and never leaves it.

### Tracks in RAM (2026-12-11)

Only the tracks' pieces are constants (10 bytes a piece). The track
being raced is baked from them into 8 m segments (24 bytes each) in one
RAM buffer sized for the longest track (`track::MAX_SEGS`, 905 today,
the long LAGOON: 21,720 bytes; 804 and 19,296 bytes with the first
back half, 186 and 4,488 bytes before the long lap), when it
is first read after another track: at the race's start, or when the
title's TRACK line changes. Before, the three tracks were baked while
compiling and sat in the constants (481 segments, 11,544 bytes). For
FURNACE and GLACIER the records are the same to the byte
(`the_bake_gives_the_records_of_the_compile_time_bake` in
`src/track.rs`, which also holds the long LAGOON's own records). A bake
takes about 250 ns a segment on the PC; on the chip it is estimated at
4 to 7 ms for GLACIER and 18 to 32 ms for LAGOON (ESTIMATE, not
measured), once per race. On the
PC each thread has its own buffer, so tests on many threads race
different tracks at once. A track has fewer than 4,096 segments (32.7
km), checked while compiling.

### SPEED FX

How the speed feels; it only changes the picture, never the race (the
same race at all three values, `tests/speed_fx.rs`). With FULL:

- **Lens**: from a quarter of the class's top speed the lens widens,
  from a focal length of 96 down to 70 at top speed, about 50 in a
  step-3 sling and 44 at most (a long chain); it widens quickly and comes
  back slowly. In CHASE and FAR the
  camera moves in by half the change so the ship keeps its size. The
  hills and the sky follow the lens. Never at the title.
- **Camera**: it falls back a little while the ship speeds up and comes
  closer under the brakes (at most 1.4 m and 0.6 m).
- **Shake**: a hard wall hit shakes the view and a scrape a little.
  The ship itself rattles (the camera stays steady): while carving,
  more by the heat step, in a pad's push, in a sling, more by the
  chain level, and past the top speed, more the faster. In the NOSE
  view, where the ship is not in the picture, the view trembles past
  the top speed instead.
- **Speed lines**: lines at the picture's edges from 3/4 of the top
  speed: one faint short one there, about five grey ones at the top
  speed, then more, longer and whiter up to 30 at twice the top; during
  a boost or sling half of them take its colour.
- **Speed gauge**: a bar under the speed, slanted like the carve
  marks (every gauge on the bottom row leans
  forwards, at every setting): two thirds of it up to the
  top speed (the mark), the last third up to twice the top, in the
  push's colour (yellow for a pad, the chain level's colour for a
  sling); the speed's digits take that colour too.
- **Fuse**: while a push runs, the picture's edge is lit in its colour
  and burns down from the top's middle to the bottom's middle as its
  time runs out (thicker the higher the chain).
- **Flash**: at every boost pad, every let-go that pays and every chain
  level gained, a frame up to 5 pixels thick in the push's colour (a
  white line inside it at first), thinning and then blinking out over
  22 ticks.
- **Carve marks**: the three heat marks light in the colour of the
  chain level a let-go would reach now; above them the running level
  and the one a let-go reaches ("X3>5"); with no carve, the running
  level alone ("X3").
- **Trail and embers**: the engine's flame grows with the speed and
  much more in a boost or sling (and with each chain level), takes the
  chain level's colour; embers
  stream back from it, more and faster with the speed, many more in a
  push (a long chain mixes its levels' colours). Carving, sparks fly
  off the skids, up and out, more by the heat step.
- **Kerbs**: the stripes come twice as often (OFF keeps the old ones).

LIGHT halves the lens, the camera's moves, the shake, the speed lines
and the embers; OFF draws the race as before SPEED FX (lens, camera,
trail, carve marks and the rest of the HUD; the chain and the heat rule
are race rules and work at every setting).

### Sound (2026-12-11)

CAMBER is the first game with sound (game interface 4; the console's
synthesiser is `crates/console-sound`). The CYD has no speaker, so it is
heard in the simulator only for now. Everything is CAMBER's own and
original: 11 game instruments, 20 effects and two songs, one per track
(the owner's choice, 2026-12-11):

| Track | Song | Its instruments | Bank |
| --- | --- | --- | --- |
| LAGOON, GLACIER | ZENITH (`src/zenith.rs`) | 11 | 3,966 bytes |
| FURNACE | ACID THRONE (`src/throne.rs`) | 10 | 3,818 bytes |

Both are 160 beats a minute with a 2-bar count-in that lasts the
race's 3-second count. The two do not fit the console's 4 KB bank
together, so `src/bank.rs` builds two banks while compiling, each with
the game's instruments and effects first (the same bytes in both, so
every effect sounds the same) and one song after them; the game keeps
both. The finish effect is played on the song's lead (instrument 16
in both banks), so it sounds in the song's colour. The game hands the
console the bank of the song wanted only when that changes: on the
title when TRACK moves to a track with the other song (the new song
starts from its hook, and the click of the change still sounds, since
the console takes a call's bank before its commands); a race keeps the
bank of its track. The first song, "HEAT LINE", was judged off-style
and replaced; `examples/song_heat.rs` still renders it.

`src/sfx.rs` tells the console what to play in each call:

- **The engine**: three held tones (a growl, a turbine, the wind) on
  voices 0 to 2 from the count to the results. They follow your
  speed as a share of the class's top: the growl climbs 22 semitones
  and opens its filter, the turbine climbs 26 and gets louder, the wind
  grows with the square of the speed. Off the ground the growl climbs
  2 more; a boost or a sling lifts the turbine 3. Falling or flown out,
  it all sinks away. Only changes are sent.
- **The dive's riser** on voice 3 while a dive is held: it climbs with
  the charge (two octaves at the full charge) and opens up while letting
  go pays the bonus (the same moment the landing cue says so).
- **Effects** on voices 4 to 7 in turn: menu moves, a changed setting,
  in and back; the count's numbers and GO; boost pads; a sling (each
  level of its chain a whole tone higher); a hard wall hit (the catch
  fence above the 1.1 m wall sounds different); scrapes (at most every
  9 ticks); a high flight's touchdown; a dive's let-go by its grade;
  laps, the final lap and the finish (a win rings higher); flying out
  over the fence; being put back after a fall.
- **The song** of the track: from its count-in with each race (and
  again on RESTART), under the engine; from its hook on the title
  (ZENITH's finale, ACID THRONE's second drop); quieter while the race
  is paused.

`cargo run --offline --release --example sounds -- <folder>` renders,
for each bank, every effect, a made-up race moment and 35 s of the
song to WAV files; `--example song_euphoric` and `--example song_acid`
render each song whole through the song lab (`examples/songlab`), with
the bank the game uses; `cargo run --offline --release --example
race_sound -- <file.wav> [track] [class] [race seconds]` records the
title and a race (whole, or its first seconds) with the computer's
pilot at your keys, the game's own sound driver deciding every sound,
and says which song played when (it compares each stretch of music
with each song alone).

### The title

A column 72 pixels wide on the left holds the name and the menu; the
rest of the picture (about 55 %) is a live 3D backdrop on the chosen
track, in its theme, at your DETAIL. The column has two pages:

- **Main**: PLAY, TRACK, CLASS, MODE, OPTIONS, LEAVE, and the best lap
  of this session for the chosen track and class at the bottom.
- **OPTIONS**: DETAIL, RATE, VIEW, CATCH-UP, BACKDROP, SPEED FX, MAP,
  AUDIO, BACK (its nine rows are 10 pixels high, the main page's 13).

Up and down pick a line, left and right change a value, A or START
chooses (or steps the value), B on the OPTIONS page goes back to the
main page, on its OPTIONS line. A tap on a line (anywhere in its row of the column) chooses
it or steps its value; a tap on the backdrop does nothing. Every line
of both pages works by taps alone and by buttons alone (tested).

**BACKDROP** picks what moves behind the menu:

- **RACE** (default): a made-up race of the computer's pilots on the
  chosen track and class (`src/tv.rs`). It is a normal race stepped
  with no player, so it obeys the race's own rules; its events are
  dropped. A director cuts between four kinds of shot, in a fixed
  order: SIDE (a camera standing 3 m outside the road's edge that turns
  to follow the ships; also the start's), FAR (behind and above),
  FRONT (low, ahead, looking back; not in tunnels) and HIGH (high above
  and behind; not near tunnels). A shot follows the leader or now and
  then a ship in a close fight, and cuts after a few seconds, or sooner
  when the ship gets too far, enters a tunnel the camera is not in, or
  falls. When the race is over (at most 10 minutes) a new one starts.
- **SHIP**: your ship alone on the chosen track's grid, 12 m before
  the start gantry, turning once every 12 s, bobbing and swaying a
  little, at half its racing height so its shadow stays close. A still
  camera 6 m behind, 1.2 m to its left and 2.4 m up looks at it, with
  the road, the gantry and the track's sky and hills behind. The ship
  has your colours (magenta, yellow edges, cyan canopy and engine);
  the speed classes do not change a ship's colours, so CLASS changes
  nothing in this picture.

Both cameras aim a little left of the ship (`tv::AIM_LEFT`) so it
stands right of the column, at about x 116. Changing TRACK, CLASS or
BACKDROP starts the backdrop again at once on the new choice. Nothing
on the title writes a best lap or a log line, the recorder (`rec`)
never sees it, and PLAY starts the same race whatever ran behind the
menu (same options, same picture count: same race; tested).

**Cost.** The title asks for 30 pictures a second and never rests:
the backdrop always moves, so the console draws and sends 30 pictures
a second while the title is shown, as in a race. Per picture
(MEASURED (PC), `tests/cost.rs` `the_title_costs_no_more_than_a_race`,
all three tracks, BRISK; the race: the autopilot's whole race, CHASE,
30 a second):

| Detail | Backdrop | Corners turned mean / worst | Triangles mean / worst | Pixels painted mean / worst | Sent mean / worst |
|---|---|---|---|---|---|
| LOW | RACE | 277 / 555 | 166 / 303 | 29,347 / 40,678 | 5,370 / 10,900 |
| LOW | SHIP | 346 / 348 | 193 / 203 | 33,590 / 34,876 | 1,352 / 3,114 |
| LOW | a race | 306 / 529 | 193 / 319 | 31,062 / 42,119 | 12,855 / 18,568 |
| MID | RACE | 453 / 741 | 275 / 409 | 30,295 / 40,764 | 5,915 / 10,900 |
| MID | SHIP | 479 / 486 | 289 / 299 | 33,722 / 35,109 | 1,462 / 3,469 |
| MID | a race | 484 / 744 | 315 / 448 | 31,907 / 42,159 | 13,193 / 18,568 |
| HIGH | RACE | 639 / 909 | 396 / 619 | 30,486 / 41,141 | 5,981 / 10,900 |
| HIGH | SHIP | 640 / 686 | 455 / 483 | 34,035 / 35,308 | 1,586 / 3,564 |
| HIGH | a race | 690 / 946 | 466 / 661 | 32,103 / 42,666 | 13,204 / 18,568 |

The RACE backdrop is under a race's average in everything; its worst
picture turns a few more corners than a race's worst at LOW (555
against 529; the test holds the averages and the worst pixels
painted). SHIP is
nearly the same picture every time: every one of its pictures is less
work than a race's worst, and it sends about a tenth of a race's
pixels, but its average is over a race's average (LOW: corners +13 %,
pixels painted +8 %; the ship is big and close). The test holds SHIP
to the race's worst picture. Time on the chip: NOT CHECKED.

## How it is built

| File | What is in it |
|---|---|
| `src/lib.rs` | the console side: input to `Keys`, the palette, the rate it asks for (nothing while still), the log |
| `src/app.rs` | the screens (title, race, pause, results), the menus, the controls, ticks from the call's time |
| `src/race.rs` | one race in ticks: handling, walls, jumps and falls, pads, bumps, the rivals, laps, places |
| `src/track.rs` | the tracks as pieces; the one being raced baked into 8 m segments in RAM with position, heading, climb, bank, width, racing line and safe speed, and its map fit |
| `src/poly.rs` | CAMBER's choices for the shared 3D library `crates/game-3d` (shared projected corners, polygons cut against five planes with seams that cannot open, the 32-bit lens, models sorted far to near, checked sums) and CAMBER's own counts (`Stats`); the drawing itself is game-3d's, shared with KESTREL |
| `src/scene.rs` | the backdrop (dithered sky, sun, stars, two rows of far hills, the sea or ground), the track drawn far to near one segment at a time, scenery, ships with their shadow and trail, the cameras |
| `src/hud.rs` | the race's numbers, the count, the notes, the title's column and pages, the map, the pause menu, the results |
| `src/tv.rs` | the title's backdrops: the made-up race's director and cameras (RACE) and the turning ship on the grid (SHIP) |
| `src/art.rs` | the palette (materials in 4 haze steps and 2 to 3 light steps per track theme), the eight entrants' names and colours, the ship's model |
| `src/bank.rs` | the two sound banks, built while compiling: the game's instruments and effects (the same in both) and one song each; which track plays which song |
| `src/zenith.rs` | ZENITH, the song on LAGOON and GLACIER: its instruments and notes |
| `src/throne.rs` | ACID THRONE, the song on FURNACE: its instruments and notes |
| `src/sfx.rs` | what the console is told to play in each call: the engine, the dive's riser, the effects, the song |
| `src/fixed.rs` | whole-number maths: angles in degrees, `atan2`, turning, scaling, hash; the sine table, matrices and square root come from `crates/game-3d` |

**3D**: the track is a real polygon mesh. Each boundary between two
segments is turned into the camera's view once and its corners (road
edges, stripes, wall and roof tops, the skirt underneath) are shared
by every polygon that touches them. Segments are painted from the far
end towards the camera, which is the right order for a track seen from
on it; inside a segment: road, inner walls, roof, the ships on that
segment, then outer faces and what stands on the boundary. Every ship,
the player's too, is drawn in the turn of the segment under its tail
(3 m behind its middle), so nearer walls, tunnel mouths and crests
cover it and the road under it never does. From CHASE and FAR a rival
passing the camera (from 8 m behind to 3 m ahead of it) is left out:
it would fill the picture and hide your ship. The race numbers have a
dark outline all round so they read over sky, snow, lamp posts and
wall stripes. The haze
grows in four steps with distance so the end of the view fades into
the sky. Corners are 1/256 m, matrices 1/16384, screen positions
1/16 pixel; no floating point anywhere.

## Numbers

Every number says how it was found: **COUNTED** (exact, by the tests or
from the chip build's files), **MEASURED (PC)** (by the tests on the
PC, with the console's own rule for what it sends,
`console_video::diff`), or **ESTIMATE**. The board numbers were
estimated before the game had run on the board; the board
measurements since (2026-11-18 at 30, 2026-11-23 at 60) are under
"Pictures a second on the board".

**Size on the chip** (COUNTED, `games/build-chip.sh`, 2026-12-12, with
LAGOON's new back half of 905 segments): code 80,420 of 81,920 bytes
(98 %, 1,500 free); data 40,628 of 49,152 (83 %: constants 17,416,
starting values 1,464, zeroed 21,748, most of it the track buffer);
room left 10,024 of 131,072; the biggest stack frame (the game's
`update`) 3,648 bytes. The new back half has fewer pieces (80 for
the lap, 136 bytes fewer constants) but 101 more segments (2,424 bytes
more of the buffer). Before it (the same day, after the shield went and
the rivals' round: the rear push, the new carve rules, the air driving
and the jump run-up): code 80,432 (1,488 free); data 38,340 (constants
17,552, zeroed 19,324); room left 12,300. Removing the shield, the limp and the
recharge lane gave back more than the round added: 168 bytes of code
and 64 of constants. Before that round, with the flowing long LAGOON
of 804 segments: code 80,600 (1,320 free); data 38,404 (constants
17,616); room left 12,068; `update`'s stack frame 3,696. The first long LAGOON (761 segments, 2026-12-11)
had code 80,588, data 37,228 (constants 17,472, zeroed 18,292), room
left 13,256. With the `rec` feature it does not fit: code 85,360 (3,440
past the code slot), data 53,900, room left -8,188 (the link fails;
COUNTED with the 761-segment lap).
With the tracks baked in RAM but the short LAGOON (COUNTED, the same
day): code 80,592, data 22,804 (constants 16,848, zeroed 4,492), room
left 27,676. The bake took 3,416 bytes of code and 4,488 of zeroed RAM
and gave back 10,832 of constants: 2,928 bytes more room in all. With
the `rec` feature then: code 85,400 (3,480 past the code slot), data
39,476, room left 6,196.
Before (COUNTED, with SPEED FX,
the chain, the 40 % wider roads, the map, the catch fence, the dive,
its cues and charge, and the sound): code 77,176 of 81,920 bytes
(94 %, 4,744 free); data 29,148 of 49,152 (59 %: constants 27,680,
starting values 1,464, zeroed 4); room left 24,748 of 131,072. The
sound took 7,808 bytes of code and 8,144 of constants (most of them the
two banks, 3,966 and 3,818 bytes). On 2026-12-12, before the sound:
code 69,368 (85 %); data 20,828 (constants 19,536, starting values
1,288). On 2026-12-11, with the cues but before the charge: code
68,624; before the cues: 64,784 (79 %); before the fence and the dive:
62,316 (76 %). On 2026-11-28, with the code slot grown to 80 KB: code 53,824
(66 %); data 19,620 (constants 18,544, starting values 1,072, zeroed
4); room left 57,628. The `rec` build was not counted again; with its 58,620 bytes of code of
2026-11-23 it would fit the 80 KB slot without the spill (NOT
MEASURED).
Before (COUNTED, `games/build-chip.sh`, 2026-11-23, with the 56 KB
code slot, the title with its column menu and both backdrops): code
53,824 of 57,344 bytes; data 19,540 (constants 18,464, starting values 1,072, zeroed
4); room left 33,132 of 106,496 (the title took 4,892 code and 384
data, 5,276 bytes in all); `GAME.BIN` 73,396 bytes. With the `rec`
feature: code 58,620 (1,276 past the code slot), data 36,204, room left
11,672.
Before (COUNTED, `games/build-chip.sh`, 2026-11-22 late,
the rebuilt rivals with the CATCH-UP setting, overflow checks off):
code 48,932 of 57,344 bytes; data 19,156 (constants 18,120, starting
values 1,032, zeroed 4); room left in both slots together 38,408 of
106,496 (before the rebuild 40,564, so 2,156 bytes more); `GAME.BIN`
68,120 bytes. With the `rec` feature: code 53,844, data 35,812, room
left 16,840 (before 19,360). Earlier (COUNTED, 2026-11-22, with
the chosen reward (row B only), the rivals' carve with the turn rule
and the sparks at any distance, the rivals' steering repairs (lead,
pads, racing line) and game-kit's `restart` change, overflow checks
off): code 46,952 of 57,344 bytes (82 %, 10,392 free); data
18,980 of 49,152 (38 %: constants 17,976, starting values 1,000,
zeroed 4); `CAMBER.BIN` 65,964 bytes. Before the steering repairs:
code 46,840; before the `restart` change too: code 46,828, data the
same, file 65,840. Earlier the same day, with the four reward
rows and the temporary title line to try them: code 47,224, data
19,356, file 66,612; before the review fixes: code 46,792, data 19,124,
file 65,948.
On 2026-11-21, with the
carve and the wider road: code 45,920, data 18,868, file 64,820.
Before the carve (2026-11-19, on the shared 3D library
`crates/game-3d`): code 42,192, data 18,620, file 60,844.
With the checks on it was 51,680 code and 24,396 data. Before the move
to game-3d it was 51,644 code and 24,052 data (and 53,124 code before
the games stopped pulling in `core::fmt` for plain log lines).

### Overflow checks: off in CAMBER's chip build

Every other game's chip build has overflow checks on: a sum that runs
over (200 + 100 in a `u8`) stops the game. CAMBER's chip build has
them **off** (the owner's decision, 2026-11-19, for speed): the same
sum quietly wraps round, so a range mistake shows as a wrong picture
or a wrong number instead of a stop. The switch is the list
`OVERFLOW_CHECKS_OFF` in `games/build-chip.sh`; nothing in this
folder's `Cargo.toml` changes, and the PC tests (debug builds) keep
the checks on, so the tests still stop at such a mistake.

What it changes (COUNTED, chip build, 2026-11-19): code 51,680 to
42,192 bytes (9,488 less), data 24,396 to 18,620 (5,776 less: the file
names and lines kept for the panics). The calls that stop the game
after an add, subtract, multiply, negate or shift (374 places) are
gone. What still stops the game: a division by zero, an index outside
a list, and `i32::MIN / -1`; those checks are always on. On the board,
before the game library, a step took 17,871 us with the checks and
10,418 us without (BOARD).

Before the switch was turned on, the scripted plays were run with the
checks on: the golden test (debug build) and the autopilot through a
whole race on every track, at every detail, view and rate, and every
speed class in RACE and TRIAL: 72 races, 220,825 pictures (MEASURED
(PC), 2026-11-19, about 3.5 minutes). None tripped a check.

**Stack on the chip** (COUNTED from the `entry a1, N` of each function
in the chip build, 2026-11-19): `App::draw` 3,136 bytes (it holds the
ship renderer's working lists, about 1.1 KB), the kit's `update` 1,280,
`Race::setup` 784, `scene::ship` 672, `set_palette` 608, everything
else 448 or less. Deepest chain without a panic: about 5.9 KB (update,
draw, ship, polygon, clipping).

**No cracks between segments.** Two neighbouring segments can cut their
shared boundary at different points (the stripes near the camera, the
plain road far away; until 2026-12-12 also the recharge lane's edge). Each road strip
therefore goes through every point either neighbour uses on that
boundary, so the edges match point for point and no pixel row can slip
between them. It costs about 2 triangles a picture (MEASURED (PC)). A
polygon can now have 10 corners before clipping, so `MAX_POLY` is 16.

**Work per picture** (MEASURED (PC), `tests/cost.rs`, 2026-11-18, the
autopilot's whole race at BRISK on all three tracks, CHASE at 30; means
weighted by pictures, worst of the three tracks; all settings are in
`.local/camber/cost.txt`):

| Detail | Corners turned mean / worst | Triangles mean / worst | Pixels painted mean / worst | Changed mean | Sent mean / worst |
|---|---|---|---|---|---|
| LOW | 315 / 529 | 198 / 316 | 31,030 / 43,680 | 2,920 (15 %) | 13,280 / 18,690 |
| MID | 488 / 706 | 316 / 448 | 31,870 / 43,750 | 3,330 (17 %) | 13,520 / 18,880 |
| HIGH | 687 / 950 | 462 / 662 | 32,070 / 44,400 | 3,390 (18 %) | 13,530 / 18,880 |

The wider road (2026-11-21, MEASURED (PC), all 36 settings, the
autopilot's whole race): the worst picture per track turned 929 / 851 /
829 corners (LAGOON / FURNACE / GLACIER; before 950 / 865 / 829), drew
643 / 591 / 567 triangles (before 666 / 609 / 567) and sent 18,640 /
18,903 / 18,370 pixels (before 18,719 / 18,878 / 18,712). The races are
not the same ticks as before (the road is wider, so the autopilot drives
other lines), so the worst painted pictures cannot be compared one to
one: FURNACE's worst rose from 44,404 to 48,211, but that is a
different picture. Drawn as the SAME scenes (the new race copied
picture by picture into the old game, places across scaled by 100/110;
a bench outside the repository), the
wider road paints +0.4 % on average over all 36 settings and -0.7 % at
the worst picture (45,193 to 44,893); the biggest rise of one picture is
+2.3 % (GLACIER, FAR, LOW). The carve's sparks add about 0.1 % on
average and at most 357 pixels to one CHASE picture (in NOSE, which
draws no ship, only the HUD's two small streaks, at most 44 pixels). Speed on the chip: not checked on the board yet.

Painted pixels include the full-screen backdrop (19,200) but not the
HUD. The HUD's outline draws each text 9 times: about 3,400 to 3,900
more pixel writes a picture than plain text (MEASURED (PC), glyph
pixels of a typical race HUD). FAR is within 2 % of CHASE and sends up
to 18,720; NOSE sends about 11,700 to 11,800 on average (18,580 at
most); 60 a second changes 8 to 10 % a picture and sends about 11,700
to 12,200. No model triangle was ever dropped.

**Pictures a second on the board** (ESTIMATE, two cores, the owner's
build): the second core sends a picture (a whole one, 19,200 game
pixels, in about 14 ms; it sends about 13,500 on average and
18,900 at most) while the first draws the next, so the step decides it:
60 a second needs a step under about 14 to 15 ms, 30 under about 30 ms.
KESTREL's board steps (6.1 / 7.0 / 8.0 ms at LOW / MID / HIGH, with
87 / 124 / 179 triangles) give about 21 us more a triangle, all work
included; taking 15 to 25 us a triangle and 1.5 to 4.2 ms for the rest
(race, per-pixel backdrop, HUD, the console):

| Detail | Triangles mean / worst | Step mean | Step worst | 60 | 30 |
|---|---|---|---|---|---|
| LOW | 198 / 316 | 4.5 to 9.2 ms | 6.2 to 12.1 ms | holds | holds |
| MID | 316 / 448 | 6.2 to 12.1 ms | 8.2 to 15.4 ms | most pictures; the worst may slip | holds |
| HIGH | 462 / 662 | 8.4 to 15.8 ms | 11.4 to 20.8 ms | not sure (about 45 to 60) | holds |

**On the board** (one test build, MEASURED, 2026-11-18, LAGOON, MID,
CHASE): a step took about 18 ms on average and 20 ms at most at 30
frames a second (30 held), above the MID estimate here.

**On the board at 60** (MEASURED, 2026-11-23, firmware 1123n: the
owner's two-core build with the gamepad feature and the game flash
parts, no gamepad connected, buttons sent over the debug link; LAGOON,
BRISK, RACE, HIGH, CHASE, the game's defaults):

| | pictures a second | step, average / longest | late / crossed windows |
|---|---|---|---|
| standing on the grid, 9 s | 59.99 | 11.6 / 13.3 ms | 0 / 0 |
| the first 8 s under thrust | 59.69 | 13.6 / 16.9 ms | 1 / 0 |
| 20 s of driving with steering | 58.94 | 15.9 / 32.9 ms | 1 / 0 |

While driving, about 45,000 of the 76,800 panel pixels changed a
picture. The panel refreshes about 58.7 times a second, and a picture
that changes nearly everywhere cannot be shown more often than that, so
at about 58.9 the game runs at the panel's pace, not below it. The driving was crude
(held buttons, the ship brushed the walls); a clean lap at full speed
was not measured. The title's live scene runs at 30 (30.00 over 10 s,
a step of 11.7 ms on average and 12.6 at most).

## Measuring: the `rec` feature and `refghost`

**`rec`** (OFF by default; never in a build handed over for use) records
every race's controls, tick by tick, and when the race ends sends them
as log lines (`camber: rec H/D/E ...`, each at most 80 characters, 93
with the firmware's prefix). The header carries the format `VERSION`
(2), the race `RULES` the game was built with (6 since 2026-12-12: no
shield, a hard wall hit costs one chain level, the sideways push in
nose-to-tail bumps, the rivals' new carve and the long LAGOON; 5 the
dive's charge, 4 the catch fence and the dive, 3 chained slings and
heat lost only at a wall, 2 the rebuilt rivals),
track, class, mode, the CATCH-UP setting (0 OFF, 1 LIGHT), seed, steps
and the race check. `examples/rec` decodes a captured log, checks its
CRC and replays it; it refuses a recording of another format version
or other race rules with a message that says which. The format is in
`src/rec.rs`. Chip build:
`RUSTFLAGS='--cfg feature="rec"' games/build-chip.sh games/camber`.

**`refghost`** (`examples/refghost`, feature `rec`, PC only) turns a
replayed recording into the person's path (`path`), races today's rivals
against it as a ghost they steer round (`ghost`, `--contacts
none|oneway`), races the rivals alone on every track (`tracks`), gives
one line a class plus every track over seeds 0 to 6 (`brief`), or
flies an equal ship with the rivals' driving (`pilot`); `--set
CLASS.field=v` and `--pace` try other skill rows and ships. `--catchup
off|light` picks the setting. The rivals were tuned with it against the
owner's three LAGOON races; it says how the rivals do against those
races, not how hard the game is for anyone else.

## Tests

From this folder:

```sh
cargo fmt --check
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
cargo test --offline --locked --all-features
```

| File | What it checks |
|---|---|
| `tests/play.rs` | rivals finish every track at every class (two seeds), a time trial alone, a whole race through the keys on every track at both rates to the results and back, the same keys give the same race and pictures, both rates run the same race, every detail and view gives the same race on every track |
| `tests/controls.rs` | the title, pause and results menus by keys and by touch (every line of both title pages), every race control, a whole race by touch alone on every track |
| `tests/title.rs` | the RACE backdrop's cameras keep the followed ship in sight right of the menu, never stand on the road or in a tunnel's wall; three minutes of title write no best lap and no log line |
| `tests/backdrop.rs` | both backdrops: settings keep their values across OPTIONS and back (by buttons and by taps); PLAY starts the same race (RACE and TIME TRIAL, 70 s compared call by call: race, camera, picture, logs) after RACE, SHIP, or a track changed and back; the same keys give the same title pictures; ten minutes of title switching track, class and backdrop: no panic, no log, no best, no camera in the road or a tunnel's wall, the SHIP camera on the road behind the ship |
| `tests/carve.rs` | the carve: a press at speed starts it with no kick (not slower, not in the air, not a held button), the way (stick, then button; both buttons in the middle: none), one at a time and never turned back, heat never above the real turn (path and road) and wiggling no faster than holding, a straight alone never past step 2 (step 1 before the road at WIDEN 210; every track, straight and corner), the sling by step (stronger and longer) and nothing below step 1, letting go costs no more than coasting (the settle), a tap pays nothing and costs little, a wall (hard or a brush) never ends it, no carve grip in the air, the air and a crawl end it, B brakes and L / R do not, the touch strip; the reward (each step stronger and longer, row B's numbers, stronger than last round's D at every step, the heat steps unchanged); the air brake stops the sling's push at every step while its time runs on; the chain (a let-go during a sling adds its time up to `CHAIN_TICKS` and its step up to `CHAIN_MAX`; each level faster; a hard wall hit costs one level, the last ends the sling); heat lost only at a wall (stick held against the carve on LAGOON and FURNACE) |
| `tests/laps.rs` | with the reward, a good carver's best flying laps at least 9 % faster than the clean driver's on the three tracks, and abuse on the straights and taps in the corners no faster over three laps (runs every time); and, with `-- --ignored`: the reward table for six scripted drivers (`reward_table`; `CAMBER_DRIVERS`, `CAMBER_PATHS`, `CAMBER_CLASS`), the rivals and the three model players' places (`rivals_and_places`; `CAMBER_SEEDS`, `CAMBER_PLACE_SEEDS`), lap times and pictures (`CAMBER_DRIFT_OUT`, `CAMBER_DRIFT_TAG`), and the computer's pilot taking over your ship after the finish (`handover`: swings, stick and roll flips, knocks, 150 ticks after the finish) |
| `tests/steer.rs` | measurements only (`-- --ignored`; `CAMBER_STEER_OUT`, `CAMBER_STEER_TAG`): the pilot alone on a GLACIER straight with a flat racing line, started 3 m off it at 58 to 126 m/s (`straight_bench`: overshoot, time to settle, swing left, stick flips); whole races with eight computer-driven ships (`rivals_steer`: finish times, walls, falls, pads, stick and roll flips, distance from the line on plain road); the PC's time for a race tick (`pilot_time`); how far the baked racing line moves from one segment to the next (`line_steps`) |
| `tests/rivals.rs` | the rivals carve in every class up to their class's step (STEADY only step 1, BRISK up to 2, WILD to 3) and the harder class carves more corners; a rival presses only at speed, with room to both walls and after its rest (a quarter of it into a carve the other way); it presses with the stick in the middle, only in a corner that turns enough over the next 64 m (or, since the rebuild, a shorter one it comes to over its plan's speed), and holds or lets go exactly by the rules (corner ended, a wall near, step reached below step 3, stick against: each seen); at least a quarter of the carves the rivals pick pay a sling in every class and track (STEADY on FURNACE: at least 10 %; the carves for the grip counted apart); a rival moves exactly as the player's ship would with the same controls (over 165,000 ticks compared); the reward gives its sling time to every ship (four grids of every track); rivals pull no air brake on one side; `carve_stick` gives back the carve's rate; a carving rival shows the sparks, and still shows at least 4 pixels of them at 20 and 40 m on every track and detail (`CAMBER_SPARK_PICS` saves the pictures) |
| `tests/dive.rs` | the catch fence (over it a ship flies out, explodes and is put back; below it and in a tunnel the wall holds); the dive: falls faster, charges by its fall, held to the ground pays at the let-go on the road (at the latest after `DIVE_KEEP`), pressed again goes on charging, GOOD and PERFECT pay more than holding it down, a bigger flight pays more, a low hop pays nothing, each pay's sling ticks are its step's and 4 a metre; a dive too young to pay is never cued as one; the look ahead says each let-go's grade beforehand, on drops and on the rivals' real flights |
| `tests/pace.rs` | no rival flies faster than the player's ship could (its pace never over 1024, never over the longest sling chain's top on the flat); the catch-up stays inside its size (exactly 2.0 % at full distance, nothing within 40 m, both ways, nothing outside the running race; a slow class's full pace on the run-up to a jump's gap left out); the same race runs the same every time; the classes and the fronts and the pack come in order; the player's ship eases round after its finish on every track, class and grid (no carve, no air brake alone, no wall, no fall, at most 2 stick swings in 20 s, cruising at about half the top); a long run over every track, class, grid and both catch-up settings: no rival stuck (a ship just put back after a fall or a fly-out not counted while it starts again), none held at a wall 1.5 s, at most 16 falls in the 126 races (GLACIER's gap; 7 measured on 2026-12-12) and 40 fly-outs over the catch fence (30 measured on 2026-12-12, mostly WILD off GLACIER's first crest); the PC's time for a race tick (`step_time`, `-- --ignored`) |
| `tests/contacts.rs` | hard wall hits and rival-to-rival contacts, rivals alone, seven races a cell, against the numbers before the rebuild: fewer wall hits in every class, no more contacts in all (the table: `contacts_table`, printed with `--nocapture`); a faster ship behind (60 against 36 m/s, nose to tail, on a straight of every track that has one, from the same line, a little to the side and the other side) is shoved aside by one bump (at most 15 ticks of contact) and is past within 1 s |
| `tests/pictures.rs` | four pictures of the rebuilt rivals (grid, a fight in a corner, results, the CATCH-UP line; `-- --ignored`, `CAMBER_PICTURES=<dir>`); the backdrops (`backdrop_pictures`, `CAMBER_BACKDROP_PICTURES=<dir>`: SHIP at 8 angles on each track, the OPTIONS page at both values, 4 moments of RACE) |
| `tests/rec.rs` | (feature `rec`) every track, class and mode replays step by step, falls, noisy and slow races, a full buffer, damaged captures refused, a version 1 header and other rules refused, a race left at its first tick does not hide the next one, the game itself logs a recording that replays |
| `tests/sound.rs` | the sound: a whole race queues the count, GO, the laps and the finish in order; the bank is handed once per song change (each track's song, the title swapping it with TRACK, a race keeping its track's); both banks are whole and share their effects; the song starts from its hook on the title and from the count-in in a race; the engine's tones climb with the speed; the pause lets the engine go and lowers the song; AUDIO OFF stops the song and plays nothing more; no call fills its whole list of commands |
| `tests/golden.rs` | the golden record through `game_entry` (`tests/data/golden.txt`) |
| `tests/fill.rs` | game-3d's triangle filler, as CAMBER uses it (checked sums, rows counted), against the slow one, shared edges painted once |
| `tests/fuzz.rs` | random keys, triggers, touches and pauses on every track at both rates (`FUZZ_MIN`, default 3 minutes; the long run is 60), part of the time L and R mashed with the stick swinging or a finger in the carve strip: no panic, numbers (the carve's too) in range, no ship off the track for good or stuck; L / R mashing repeats exactly; and the computer's pilot driving the player with random L / R holds and stick overrides (4 seeds a `FUZZ_MIN` minute, every class): slings of every step happen, the numbers stay in range, the same seed repeats exactly, every let-go of any ship adds the reward's time for its step (up to `CHAIN_TICKS`), the chain's level stays in range; the rivals carve in all of these races, their carve numbers are checked every tick, no rival slings above its class's step, and rivals' slings of every step their class allows happen |
| `tests/width.rs` | measurements only (`-- --ignored`): `room_on_the_road` races WILD on every track (four grids) and counts hard wall hits, falls, finishes, time in a sling and at chain level 4+ for the computer's pilot driving your ship, the rivals and a pilot that sees 10 ticks late (to `.local/camber/width-<WIDEN>.txt`); `where_walls_are_hit` and `where_rivals_leave_the_road` (`--nocapture`) list each hit or each time a ship leaves the road |
| `tests/map.rs` | the race map: every track's plan fills its 40 × 40 box (one side at least 39) and every point of the road's middle lands inside |
| `tests/speed_fx.rs` | SPEED FX: the same race at OFF, LIGHT and FULL on every track; OFF never moves the lens or shakes; FULL widens the lens with the speed and brings it back, flashes and keeps the palette (`-- --ignored`: pictures of cruising, carves, boosts and every chain level to `.local/camber/shots/fx_*.png`) |
| `tests/cost.rs` | the work and the sent pixels of every setting (the table above) |
| `tests/shots.rs` | pictures to look at, each moment from all three views (`-- --ignored`; written to `.local/camber/shots`) |
| `tests/diag.rs` | where the rivals touch the walls (new touches by segment, and bumps), the tracks' lengths (`-- --ignored`) |

The long fuzz run, with overflow checks and debug assertions:

```sh
CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true \
FUZZ_MIN=60 cargo test --release --offline --test fuzz -- --nocapture
```

The home tile (`art.txt`, 36 x 36, 16 colours) is the player's ship
from behind on LAGOON with rivals ahead; `games/art/make_art.py` turns
it into `ART.BIN`.
