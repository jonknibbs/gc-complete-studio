# The CPU budget (phase 34)

What the console's processor has time for in a frame, what each thing in a scene takes of it,
and how the studio says before Play that a scene will slow down.

A frame is about 92,600 machine cycles (5.5296 MHz at 59.73 Hz). The tick of logic and the
picture both come out of it. A picture that isn't done by the next vblank waits for the one
after, so the game drops from 60 pictures a second to 30, though it keeps its speed (the
logic runs a tick for each that passed). It starts at an average of about 60% busy, not 100%: the average hides
the frames that have two ticks in them, or a script's burst of work.

**The figures are the emulator's**, with its DMA timing on. They wait for the calibration ROM
(`docs/calibration.md`) to be checked on a console, and should be read as "about".

## The estimate

`gc_studio::cpu` adds up a scene **with everything going**: the player walking, the camera
moving if the scene is bigger than the screen, music on, the scripts that run every tick
running, its particles (what its emitters and weather keep alive, and its biggest burst, up to
the pool's 16), and every actor moving as it does. Of the actors, those on the screen are the ones
in the screenful with the most to draw; the rest cost only their logic. What the scripts
launch counts as half of it in the air at once.

It leaves out what comes and goes: a recording playing (about 36% of a frame while it does,
marked as `sample`), a HUD value changing, a one-off event. It can't tell what a game's own
assembly takes (phase 15), so the routines run every tick aren't in it either. So a scene can be busier for a
moment than its estimate, and is usually quieter.

- `Build::usage.scenes` has a `SceneCost` a scene: cycles, and its parts, the dearest first.
- The build warns about a scene past **60%**, or the project's own `cpuLimit` (20-200,
  `project.json`; Game settings, Speed), and names the three dearest things after the engine.
- The editor's status bar has a **CPU** meter, for the scene open or else the game's busiest;
  the scene's inspector lists what the CPU is spent on.
- `gcs check --json` has it under `budget.cpu`, with a fix for the warning.

`crates/gc-studio/tests/cpu_budget.rs` holds it to the emulator: eighteen made-up scenes must
measure within -10% and +15% of their estimate (on 2026-12-24 all were within 5%), and each
example must start under its own. A change to the engine that makes something dearer fails
there; the constants at the top of `cpu.rs` are what to update, from the tables below:

```
cargo nextest run -p gc-studio --test cpu_budget --run-ignored only --no-capture
```

`cpu_costs` prints the tables, `cpu_profiles` where the time goes by engine routine.

## What was made faster

Measured first, then the work a scene doesn't need was skipped, so the figures describe the
engine as it is now. It is 205 bytes larger for it (`ENGINE_BUDGET` in `tests/layout.rs`
went from 10,240 to 10,496 bytes).

| Change | Where |
|---|---|
| Button scripts are looked for only when a button was just pressed | `check_keys` |
| Restoring a rectangle inside one 256x256 block takes a short path | `bg_blit` |
| An actor that can't be hit is dismissed before its box is worked out | `actor_hit` |
| The triggers under the player are remembered until the player moves | `trig_mask` |
| Drawing walks the actors' rectangles directly, and asks about the text box only when it's open | `draw_page`, `under_box` |
| The sound driver returns at once when nothing plays | `sd_tick` |

| Cycles a frame | Before | After |
|---|---|---|
| Point and click, nothing in it | 9,575 | 6,681 |
| Top-down, the player walking | 16,649 | 13,127 |
| Platformer, the player running | 19,753 | 16,231 |
| Shmup, the player flying | 16,251 | 12,730 |
| Top-down, the camera scrolling | 21,595 | 18,636 |
| A standing 8x8 actor | 3,538 | 2,898 |
| A patrolling 8x8 actor | 7,104 | 6,275 |
| A trigger, the player standing | 538 | 56 |

One idea was dropped: reading the touch panel with every column selected at once, to skip the
scan while nothing touches it. Neither COMplete nor MAME models it, so it would be a guess
about the hardware.

## The costs (2026-12-24)

"Each" is one more of it in the scene, from the largest number that keeps up. "Pictures a
frame" under 1.00 is a scene that has slowed down; a scene drawing fewer pictures does less
work a frame, so its share looks smaller than it is.

### The engine and the player

| Scene | Busy a frame | Share | Worst frame | Pictures a frame |
|---|---|---|---|---|
| Point and click, nothing in it | 6681 | 7% | 10635 | 1.00 |
| Top-down, the player standing | 10637 | 11% | 15547 | 1.00 |
| Top-down, the player walking | 13127 | 14% | 17499 | 1.00 |
| Platformer, the player standing | 13412 | 14% | 21635 | 1.00 |
| Platformer, the player running | 16231 | 18% | 23646 | 1.00 |
| Shmup, the player flying | 12730 | 14% | 17196 | 1.00 |
| Top-down 800 wide, the player walking and the camera scrolling | 18636 | 20% | 26397 | 1.00 |
| The same with 8 standing actors on the way | 37561 | 41% | 43362 | 1.00 |

### Actors (top-down, the player standing)

Base: 10637 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| Standing, 8x8 | 2898 | 3% | 8: 33819 | 37% | 1.00 |
| Standing, 16x16 | 3282 | 4% | 8: 36892 | 40% | 1.00 |
| Standing, 32x32 | 4818 | 5% | 8: 49180 | 53% | 1.00 |
| Wandering, 8x8 | 4560 | 5% | 8: 47121 | 51% | 1.00 |
| Patrolling, 8x8 | 6275 | 7% | 8: 58246 | 63% | 0.92 |
| Patrolling, 16x16 | 7286 | 8% | 8: 53395 | 58% | 0.50 |
| Following the player, 8x8 | 5707 | 6% | 8: 53082 | 57% | 0.93 |
| Fleeing the player, 8x8 | 4881 | 5% | 8: 49687 | 54% | 1.00 |
| On a path, 8x8 | 7865 | 8% | 8: 60045 | 65% | 0.49 |
| Standing, looking for the player (notice), 8x8 | 4732 | 5% | 8: 48494 | 52% | 1.00 |
| Animated area, 8x8, a frame every 4 ticks | 2826 | 3% | 8: 33245 | 36% | 1.00 |

### Off the screen (top-down, 800 wide, the player standing at the left)

Base: 10637 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| Standing | 1004 | 1% | 8: 18667 | 20% | 1.00 |
| Wandering | 2845 | 3% | 8: 33395 | 36% | 1.00 |
| Patrolling | 4343 | 5% | 8: 45379 | 49% | 1.00 |

### Triggers, the player walking and the camera scrolling

Base: 18636 cycles a frame (20%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| A trigger | 444 | 0% | 16: 25737 | 28% | 1.00 |

### Actors in other scenes

Base: 13412 cycles a frame (14%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| Standing in a platformer (slot order), 8x8 | 2353 | 3% | 8: 32232 | 35% | 1.00 |
| Patrolling in a platformer | 9868 | 11% | 4: 52885 | 57% | 1.00 |
| A moving platform | 4852 | 5% | 4: 32820 | 35% | 1.00 |

### Shmup enemies

Base: 10276 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| Zigzagging, 8x8 | 3749 | 4% | 8: 40265 | 43% | 1.00 |

### Scenery in front

Base: 33819 cycles a frame (37%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| A 32x32 prop in front of an actor (8 actors) | 829 | 1% | 8: 40450 | 44% | 1.00 |

### Script threads

Base: 10637 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| A thread looping once a tick (on a hidden actor) | 724 | 1% | 7: 15705 | 17% | 1.00 |

### Scripts (a script running every tick)

Base: 11196 cycles a frame (12%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| var.add (Add to a variable) | 1444 | 2% | 10: 25636 | 28% | 1.00 |
| var.set to an expression (a + b * 3) | 2441 | 3% | 10: 35609 | 38% | 1.00 |
| control.if on a comparison | 1460 | 2% | 10: 25797 | 28% | 1.00 |
| actor.set_position on the player | 1509 | 2% | 10: 26281 | 28% | 1.00 |

### Triggers (the player outside them)

Base: 10637 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| A trigger | 56 | 0% | 16: 11533 | 12% | 1.00 |

### Text and the HUD (top-down, the player standing)

| Scene | Busy a frame | Share | Worst frame | Pictures a frame |
|---|---|---|---|---|
| Nothing (the base) | 10637 | 11% | 15547 | 1.00 |
| A line of printed text (30 characters), once | 12536 | 14% | 17446 | 1.00 |
| Printed text with a value, printed again every tick | 28208 | 30% | 39060 | 1.00 |
| The text box open | 8767 | 9% | 13676 | 1.00 |
| A HUD band: text, a number and a bar, unchanged | 12129 | 13% | 17043 | 1.00 |
| The same HUD, the number and bar changing every tick | 21657 | 23% | 30933 | 1.00 |

### Sound (top-down, the player standing)

| Scene | Busy a frame | Share | Worst frame | Pictures a frame |
|---|---|---|---|---|
| Nothing (the base) | 10637 | 11% | 15547 | 1.00 |
| Music playing | 13202 | 14% | 20387 | 1.00 |
| A sound effect every 8 ticks | 12440 | 13% | 19384 | 1.00 |
| A sample playing (8 kHz) | 44095 | 48% | 49670 | 1.01 |

### Particles (top-down, the player standing; drawn again every frame)

Measured on 2026-12-26, with phase 24 merged. Base: 10643 cycles a frame (11%).

| Thing | Each, a frame | Share each | With the most | Its share | Pictures a frame |
|---|---|---|---|---|---|
| A particle, 1x1 | 3306 | 4% | 16: 63534 | 69% | 1.00 |
| A particle, 8x8 | 3426 | 4% | 16: 65454 | 71% | 1.00 |

A particle cost about 4,200 before the engine was made quicker, and 16 halved the pictures.
The estimate counts 3,500 each (`particles::CYCLES_EACH`).

Several actors chasing a walking player get in each other's way, and take about 8,100 cycles
each instead of the 5,700 of the table; the estimate uses the larger. A row of printed text (a
scene's name) that a character stands over is drawn again every frame, about 9,300 cycles.

## What is left

In order of what they would save, none of them done:

- **Actors that haven't changed** are restored and drawn every frame, about 2,900 cycles each.
  Skipping them means knowing that nothing under or over them moved on either page: the
  largest gain, and the riskiest.
- **Printed text**: a line printed every tick lays out and draws all of it. `pt_mark` alone is
  about 440 cycles a call.
- **Recordings** take about 33,500 cycles a frame while they play.
- **Platformer walkers** look for the floor with several box tests a tick.
- **Reading the touch panel** takes about 1,300 cycles in every frame of every game.
- **The depth sort** compares every pair of actors though the order rarely changes.
