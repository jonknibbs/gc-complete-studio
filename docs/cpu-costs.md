# What things cost the CPU

**Older figures.** These were measured on 2026-12-22, before phase 34 made the engine quicker.
The current ones, and the estimate the build makes from them, are in `docs/cpu-budget.md`.
This page is kept for its list of possible improvements: 3, 6 and 7 are done, 2, 4 and 5 in
part, and 15 (particles) has gained from them (4,200 cycles a particle is now about 3,500).

How much of each frame the things a studio game can have take, measured in the emulator
(2026-12-22). It is the groundwork for phase 34, a CPU budget (`docs/plan.md`): the figures
a scene's estimate would add up, and the engine's dearest paths, worth making faster first.

The figures come from `crates/gc-studio/tests/cpu_cost.rs`, which builds a small scene for
each row, plays it, and measures it. To run it again (about 25 seconds):

```
cargo nextest run -p gc-studio --test cpu_cost --run-ignored only --no-capture
```

## How it was measured

- **A frame** is a vblank: 5.5296 MHz at 59.73 Hz, about **92,600 machine cycles**. The
  engine shows a new picture each vblank when it keeps up; a tick of logic is Timer1's,
  60.3 a second, so now and then a vblank runs two ticks.
- **Busy** is every cycle the CPU isn't waiting: everything but the main loop's wait for the
  next tick and `wait_vblank`'s. So logic, drawing, the VM, interrupts and the BIOS's
  interrupt handlers all count. A blit counts as busy too: the CPU halts until it's done.
- The emulator's **DMA timing model** is on (`System::set_dma_timing`: a blit costs a machine
  cycle a pixel). The emulator's timing differs from the console's in places, and the
  hardware's numbers wait on the calibration ROM (`docs/calibration.md`), so read these as
  what things cost against each other, not as promises.
- The runs here used the **open BIOS** (no BIOS dumps were found); the console's BIOS has its
  own interrupt handlers, which may cost a little more or less.
- Each scene plays 90 vblanks, then is measured for 120. "Each" is one thing's cost: the
  scene with the most of it that still kept up, less its base, divided by how many. Figures
  are rounded to the nearest 100 cycles.

## When a game slows down

The engine draws a picture after the ticks due and shows it at the next vblank. When a
picture's logic and drawing don't fit before that vblank, it shows a vblank late, and the
game runs at 30 pictures a second (its logic still keeps time: ticks run late and catch up).

**A scene starts to slow down at about 60-65% of a frame busy on average**, not 100%: the
average hides the frames with two ticks in them and the frames where the work starts late.
The heaviest scenes measured that kept up averaged about 62% (8 standing 32x32 actors); the
lightest that slowed down needed about 68% (8 actors following the player). So a budget of
**about 60% of a frame, 55,000 cycles**, is the line to stay under for now.

A slowed-down scene's busy figure isn't what it asks for: at 30 pictures a second it is idle
half the time. The tables say how many pictures a vblank each scene drew.

## The rule of thumb

| Thing | Cycles a frame | Share of a frame |
|---|---|---|
| The engine, a top-down scene with the player standing | 14,100 | 15% |
| An actor standing (8x8 to 16x16) | 3,500-3,900 | 4% |
| An actor standing, 32x32 | 5,500 | 6% |
| An actor moving (wander, zigzag) | 4,400-5,300 | 5-6% |
| An actor moving (follow, patrol, flee, a path) | 6,100-8,700 | 7-9% |
| An animated area | 3,500 | 4% |
| A particle (any size up to 8x8) | 4,100-4,200 | 4-5% |
| A script event run every tick | 1,400-2,400 | 2-3% |
| A trigger | 500 | 1% |
| The camera scrolling | 5,000 | 5% |
| A HUD whose number and bar change every tick, with the script changing them | 11,000 | 12% |
| Printed text with a value, printed again every tick, with its script | 18,100 | 20% |
| Music playing | 1,300 | 1% |
| A sample playing | 33,200 | 36% |

What a scene costs is roughly its base plus its things. A top-down village with the player,
six people standing, two wandering, a HUD that changes and music:
14,100 + 6 × 3,500 + 2 × 5,300 + 11,000 + 1,300 ≈ 58,000 cycles, about 63%: at the edge.

What stands out:

- **Drawing is most of an actor's cost, and size barely matters.** Every actor is restored
  from the background and drawn again every frame, moving or not, and nearly all of that is
  the engine's work around each blit, not its pixels: 8x8 to 16x16 adds 400 cycles, and
  32x32 2,000.
- **A particle costs as much as a standing actor.** 16 particles slow a scene down on their
  own (`docs/engine.md`, Particles).
- **How an actor moves matters more than its size.** Patrolling, fleeing and following a
  path cost twice what wandering does: they look at the walls and the player more.
- **A sample playing takes a third of the frame.** Timer0 interrupts 8,000 times a second to
  play it, through the BIOS's interrupt stub.
- **Printing text every tick is dear**; a HUD that changes every tick costs about 40% less for
  more on the screen, because it draws only what changed.

## The tables

### The engine and the player

| Scene | Busy a frame | Share | Worst frame | Pictures a vblank |
|---|---|---|---|---|
| Point and click, nothing in it | 9,600 | 10% | 15,300 | 1.00 |
| Top-down, the player standing | 14,100 | 15% | 20,600 | 1.00 |
| Top-down, the player walking | 16,600 | 18% | 26,400 | 1.00 |
| Platformer, the player standing | 16,800 | 18% | 26,600 | 1.00 |
| Platformer, the player running | 19,700 | 21% | 33,000 | 1.00 |
| Shmup, the player flying | 16,200 | 18% | 26,100 | 1.00 |
| Top-down 800 wide, the player walking and the camera scrolling | 21,600 | 23% | 31,100 | 1.00 |
| The same with 8 standing actors on the way | 40,500 | 44% | 52,500 | 1.00 |

Scrolling costs about 5,000 cycles over walking (a whole-screen redraw a frame, in a few large
blits). An actor costs less while the camera scrolls, about 2,400 cycles: the screen is drawn
whole, so it isn't restored.

### Actors

Top-down, the player standing (base 14,100). "With the most" is the scene with 8 of them.

| Actor | Each | Share each | With the most | Its share | Pictures a vblank |
|---|---|---|---|---|---|
| Standing, 8x8 | 3,500 | 4% | 42,400 | 46% | 1.00 |
| Standing, 16x16 | 3,900 | 4% | 45,400 | 49% | 1.00 |
| Standing, 32x32 | 5,500 | 6% | 57,700 | 62% | 1.00 |
| Standing, looking for the player (notice) | 5,400 | 6% | 57,000 | 62% | 1.00 |
| Wandering | 5,300 | 6% | 56,100 | 61% | 1.00 |
| Following the player | 6,100 | 7% | 56,200 | 61% | 0.76 |
| Patrolling | 7,100 | 8% | 53,400 | 58% | 0.50 |
| Patrolling, 16x16 | 8,100 | 9% | 60,000 | 65% | 0.50 |
| Fleeing the player | 8,600 | 9% | 65,400 | 71% | 0.51 |
| On a path | 8,700 | 9% | 67,000 | 72% | 0.50 |
| Animated area, a frame every 4 ticks | 3,500 | 4% | 41,800 | 45% | 1.00 |

Elsewhere:

| Actor | Base | Each | Share each | With 8 | Pictures a vblank |
|---|---|---|---|---|---|
| Standing in a platformer (drawn in slot order, not sorted by feet) | 16,800 | 3,000 | 3% | 40,800 | 1.00 |
| A shmup enemy zigzagging | 13,700 | 4,400 | 5% | 48,800 | 1.00 |
| A 32x32 prop in front of an actor (scenery in front, phase 30), over 8 standing actors | 42,400 | 800 | 1% | 49,000 | 1.00 |

Drawing by the feet (top-down and point-and-click) costs about 500 cycles an actor over slot
order. Scenery in front costs little: a blit over the actor where they overlap.

### Scripts

A script that runs every tick, with that many of the event in it (base: the loop alone,
14,600). A thread runs at most 100 VM instructions a tick, so a long script spreads over
ticks and costs less a frame than it would.

| Event | Each, every tick | Share each | With 10 | Its share |
|---|---|---|---|---|
| Add to a variable | 1,400 | 2% | 29,100 | 31% |
| Set a variable to an expression (`a + b * 3`) | 2,400 | 3% | 39,000 | 42% |
| If, on a comparison | 1,500 | 2% | 29,200 | 32% |
| Put the player somewhere | 1,500 | 2% | 29,700 | 32% |

A thread that only waits a tick and loops costs 700 cycles a frame (7 of them: 19,100). A
script that waits costs almost nothing while it waits: what costs is what runs each tick.

### Triggers

| Thing | Each | Share each | With 16 |
|---|---|---|---|
| A trigger the player isn't in | 500 | 1% | 22,700 (25%) |

### Text and the HUD

Top-down, the player standing.

| Scene | Busy a frame | Share | Worst frame |
|---|---|---|---|
| Nothing (the base) | 14,100 | 15% | 20,600 |
| A line of printed text (30 characters), printed once | 16,000 | 17% | 22,600 |
| Printed text with a value, printed again every tick | 32,200 | 35% | 44,900 |
| The text box open | 11,000 | 12% | 17,100 |
| A HUD band (text, a number and a bar), unchanged | 15,600 | 17% | 22,200 |
| The same HUD, its number and bar changing every tick | 25,100 | 27% | 36,100 |

The text box open costs less than the scene without it: the player holds still, and nothing
under the box is restored or drawn. The two rows that change every tick include the script
that changes them (an Add to a variable, and a Set or a Print).

### Sound

Top-down, the player standing.

| Scene | Busy a frame | Share | Worst frame |
|---|---|---|---|
| Nothing (the base) | 14,100 | 15% | 20,600 |
| Music playing | 15,300 | 17% | 22,900 |
| A sound effect every 8 ticks | 14,700 | 16% | 21,500 |
| A sample playing (8 kHz) | 47,300 | 51% | 53,200 |

### Particles

Top-down, the player standing; the particles still, so each is restored and drawn every
frame (base 14,100).

| Particle | Each | Share each | With 16 | Its share | Pictures a vblank |
|---|---|---|---|---|---|
| 1x1 | 4,100 | 4% | 46,700 | 50% | 0.50 |
| 8x8 | 4,200 | 5% | 47,700 | 52% | 0.50 |

These are a little above `tests/particles.rs`'s 3,600 a particle, which counts only the time
inside the particle bank; here the interrupts that land while it runs count too. With 8
particles, which still draw a picture every vblank, the bank takes 4,100 (1x1) to 4,200 (8x8,
square or picture) each; 16 don't keep up, so what they measure is less than they ask for.
The build's estimate counts 4,200 each (`particles::CYCLES_EACH`).

## Not measured yet

- **Link play**: it needs two consoles on the cable (`tests/link.rs` has them); its tick
  waits for the other console's input, so its cost is partly waiting.
- **Projectiles** (`actor.launch`, the shmup's shot): an actor that flies, so about a moving
  actor's cost while one is out, but not measured on its own.
- **Collectables and objects**: actors while they're in the scene.
- **The touch screen, menus and the inventory**, and scenes changing.
- **Worst frames as a budget**: the averages above are what the rule of thumb adds up; a
  budget may do better from the worst frames.

## Where the time goes

`cpu_profiles` in the same test file puts each busy cycle to the engine routine it was spent
in (the global label before it, in the bank mapped there; the BIOS's code counts as one). The routines
taking the most, in cycles a frame:

```
cargo nextest run -p gc-studio --test cpu_cost --run-ignored only --no-capture -E 'test(profiles)'
```

| Scene (busy a frame) | Where it goes |
|---|---|
| Point and click, nothing in it (9,600) | `read_touch` 1,300 · `draw_page` 1,200 · `rect_ptr` 900 · `depth_sort` 900 · `update` 900 · `check_hits` 700 · `check_keys` 700 · `sd_tick` 600 · `drive_channel` 400 · `run_threads` 400 |
| 8 standing actors (42,400) | `bg_blit` 8,000 · `draw_actor` 7,800 · `depth_sort` 4,100 · `draw_page` 3,100 · `under_box` 1,600 · `rect_ptr` 1,500 · `clip` 1,200 · `dma_go` 1,200 · `pal_fx` 1,100 · `actor_pal` 700 |
| 4 patrolling actors (42,500) | `bg_blit` 4,400 · `draw_actor` 4,300 · `actor_hit` 4,100 · `depth_sort` 2,700 · `try_move` 1,700 · `box_grid` 1,600 · `mo_move_actor` 1,300 · `cell_at` 800 |
| 4 actors on a path (48,900) | `actor_hit` 4,800 · `bg_blit` 4,400 · `draw_actor` 4,300 · `depth_sort` 2,700 · `box_grid` 2,500 · `try_move` 2,000 · `cell_at` 1,800 · `walk_to` 1,500 |
| 10 Add to a variable every tick (29,100) | `vm_next` 3,900 · `stack_slot` 3,100 · `vm_pop` 2,100 · `vm_push` 2,100 · `vm_var` 900 · `op_alu` 900 |
| 16 triggers (22,700) | `trig_mask` 4,300 · `box_vs` 3,500 · `check_triggers` 1,000 |
| Printed text with a value, every tick (32,200) | `print_draw` 2,900 · `pt_mark` 2,100 · `bg_blit` 1,900 · `print_put` 1,200 · `pt_write` 1,100 · `glyph_blit` 1,000 |
| A sample playing (47,300) | `smp_irq` 27,400 · the BIOS (its interrupt stub) 6,500 |
| 16 particles, at 30 pictures a second (46,700) | `pa_draw` 9,100 · `pa_move` 7,600 · `bg_blit` 7,300 · `pa_tick` 3,400 · `fx_ptr` 1,700 · `under_box` 1,400 · `pa_restore` 1,400 · `clip` 1,200 · `pal_fx` 1,000 · `pa_rect` 900 |

## Possible improvements

Each with what the figures above say it would save. The savings are estimates from the
profiles, to be measured again once made; `cpu_cost.rs` is the check. They're grouped by
what they touch, roughly in order of value for the work.

### At a glance

| Improvement | Saves (estimate) | Who gains | Work |
|---|---|---|---|
| 1. Skip the touch screen in games that don't use it | 1,300 a frame | Games without touch | Small |
| 2. Skip empty slots and empty tables every tick | 2,000-3,000 a frame | Every game | Small |
| 3. The sound driver idle when nothing plays | 1,000 a frame | Games without music playing | Small |
| 4. Cheap checks first in the drawing helpers | 300-400 an actor or particle | Every game | Small |
| 5. Moving actors: skip actor-against-actor checks when nothing is solid | about 1,000 a moving actor | Games with moving actors | Small |
| 6. Triggers looked at only when the player moves | nearly all of 500 a trigger | Scenes with triggers | Small |
| 7. A small-rectangle restore | 500-600 an actor or particle | Every game | Medium |
| 8. Skip restoring and drawing actors that haven't changed | about 3,000 a still actor | Scenes with still actors | Large |
| 9. The depth sort only for actors that moved | up to 400 an actor | Top-down and point-and-click | Medium |
| 10. Walls looked at only when crossing a cell | several hundred a moving actor | Games with moving actors | Medium |
| 11. A faster VM: the stack, and joined instructions | about two thirds of an event's cost | Games with busy scripts | Medium |
| 12. Waiting threads skipped cheaply | most of 700 a thread | Games with many scripts | Small |
| 13. Printing only what changed | most of 18,000 for text printed every tick | Games printing values | Medium |
| 14. Samples: a tighter handler, or a lower rate | 15,000-25,000 while one plays | Games with samples | Medium |
| 15. Particles' speed pass | about half of 4,100 a particle | Games with particles | Medium |
| 16. Drawing at 30 pictures a second, by choice | about half of the drawing | Heavy scenes | Medium |

Together, 1-7 and 12 are small, safe changes worth about 5,000-6,000 cycles a frame in every
game (6% of a frame) and more with actors. 8 is the biggest win for most scenes. For the
village scene above (58,000, at the edge), 1-8 would bring it to about 30,000-35,000.

### The engine's fixed costs

An empty point-and-click scene takes 9,600 cycles a frame, and a top-down scene with only the
player 14,100. Much of it is work for things the scene doesn't have.

1. **The touch screen in games that don't use it.** `read_touch` selects each of the 13
   columns and reads its rows, every tick: 1,300 cycles a frame, with the stylus up or the
   game not looking. The compiler knows whether a game uses touch (point-and-click scenes,
   touch scripts and regions, taps, `engine.touch_*`); without it, a flag can skip the scan.
   With it, a first read with every column selected says whether the stylus is down at all,
   and only then the 13.
2. **Empty slots and tables.** Several loops visit all 16 actor slots every tick or frame
   whatever is in them: `draw_page`'s restores and `rect_ptr` (900-1,500), `check_hits`
   (700, for actors with a `hitBy`), `depth_sort`'s first pass, and `check_keys` its 8 button
   slots (700, with none attached). A count or a bit mask kept as things change (actors
   added and removed, buttons attached) lets each skip what's empty, or stop at once when
   nothing is there.
3. **The sound driver when nothing plays.** `sd_tick`, `player_step` and `drive_channel`
   take about 1,000 cycles a frame with no music and no effect playing. A flag for "anything
   playing" lets it return at once.

### Drawing actors (and particles)

A standing 8x8 actor costs about 3,500 cycles a frame, nearly all of it drawing: restoring
its rectangle (`bg_blit`, about 1,000), drawing it (`draw_actor`, about 1,000), its place in
the depth order (about 500), and the helpers both call (`under_box`, `clip`, `pal_fx`,
`actor_pal`, `rect_ptr`, `dma_go`: about 1,000 together).

4. **Cheap checks first.** `under_box` works out the rows before it asks whether the text
   box is open at all; asking first makes it nearly free while the box is closed, which is
   most frames (it is called twice an actor). `pal_fx` and `actor_pal` can return the plain
   pen map at once when there's no flash and no screen effect, and `clip` take a short path
   when the whole rectangle is on the screen, as nearly every actor's is.
7. **A small-rectangle restore.** `bg_blit` is written for any rectangle: it splits it at the
   256x256 blocks of the background and works out each piece's block with a multiply. An
   actor's or a particle's rectangle is nearly always inside one block; a short path for that
   (one block, one blit) would take about half of its cost.
8. **Skip actors that haven't changed.** Every actor is restored and drawn again every frame,
   moving or not. One whose frame, place, mirroring and pen map are the same as when it was
   last drawn on this page, and that nothing restored this frame overlaps, can be left as it
   is: no restore, no draw. The care is in the overlaps (an actor walking past a still one,
   particles, printed text, scenery in front), the two pages (each keeps its own last
   drawing) and anything that changes how it looks (flashes, the screen's fades). This is the
   largest saving for most scenes: still actors, still animated areas between their frames,
   and people standing in towns would cost little more than their logic.
9. **The depth sort only for what moved.** In top-down and point-and-click scenes, each
   actor's key (its feet) is worked out again every frame, looking up its sprite's hitbox.
   Keeping each key and working it out only for actors that moved, and skipping the sort
   when none did, saves most of 500 an actor.

### Moving actors

Patrol, flee, path and follow cost 2,000-5,000 cycles of logic an actor over standing.

5. **Actor against actor, only when something is solid.** Each step of a moving actor asks
   `actor_hit` whether it would walk into a solid actor: a loop over all 16 slots, each
   looking up a sprite's hitbox. It costs about 1,000 a moving actor a frame even when no
   actor is solid, as in these scenes. A count of solid actors lets it skip at once; with
   some, each actor's box can be worked out once a tick, not once a step.
10. **Walls only when crossing a cell.** `try_move`, `box_grid` and `cell_at` look at the
    collision grid for each pixel moved. The cells a box covers change only when it crosses
    a cell's edge (every 8 pixels); until then the last answer holds.

### Scripts

An event run every tick costs 1,400-2,400 cycles: an Add to a variable is four VM
instructions, about 350 cycles each, and most of that is getting to the instruction and the
stack, not doing it.

11. **A faster VM.** Each push and pop works out the stack slot's address from the thread's
    record (`stack_slot`, called by both); keeping the stack's address while a thread runs
    takes most of `vm_push`, `vm_pop` and `stack_slot` (7,300 of the 29,100 in the profile).
    Joined instructions for the commonest events, made by the compiler (add a number to a
    variable; compare a variable with a number and jump; set a variable to a number), would
    run an event in one dispatch instead of four (`vm_next` is 3,900 of the 29,100).
12. **Waiting threads.** A thread waiting a tick costs about 700 cycles a frame to look at and
    resume. Keeping the tick each thread wakes on lets the scheduler pass the others with a
    compare.

### Triggers and text

6. **Triggers only when the player moves.** `check_triggers` works out which triggers the
    player is in (`trig_mask`, `box_vs`) every tick: about 500 cycles a trigger, with the
    player standing still. If the player's box hasn't changed, neither has the answer.
13. **Printing only what changed.** Printing a line again (with a value, every tick) draws
    every character again and marks its rows to be drawn again over the actors: about
    18,000 cycles a frame for one line. Comparing with what's there and drawing only the
    characters that differ, as the HUD does with its numbers, makes a score that changes
    now and then nearly free. (Until then, a HUD is the cheaper way to show a value.)

### Sound

14. **Samples.** While a sample plays, Timer0 interrupts 8,000 times a second (about 133 a
    frame): `smp_irq` is 27,400 cycles a frame and the BIOS's interrupt stub 6,500. The stub
    can't be avoided (the vector is the BIOS's), but the handler can be shorter: it maps the
    sample's memory bank in and out for every sample and unpacks a nibble each time.
    Unpacked 8-bit samples (twice the cart space) and the bank kept mapped while one plays
    would take about half of the handler. A sample rate of 4 kHz for effects that don't
    need more halves it again, as a choice per sound.

### Particles, and heavy scenes

15. **The particles' speed pass.** As 4, 7 and 2 above, and: the effect's flags and frame
    kept in each particle's record, so moving and drawing don't look up the effect with a
    multiply (`fx_ptr`, 1,700 a frame for 16); the rectangle's place kept rather than worked
    out (`pa_rect`). About half of 4,100 a particle.
16. **Drawing at 30 pictures a second, by choice.** A scene whose logic must keep time but
    whose picture can halve (a busy shmup wave, a crowd) could draw every other vblank on
    purpose: logic at 60 ticks a second, drawing half as often. Better than slowing down
    unevenly, and a setting the budget bar could suggest.
