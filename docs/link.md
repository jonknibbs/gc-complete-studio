# Link play and online play (phase 26)

Phase 26 lets studio games use the link port: **link play** (two consoles on a Compete.com
cable, or two COMplete windows over the network, playing one game) and **online play** (a game
talking to a server through a gateway on the port). The plan is in `plan.md` §4, Phase 26.
This page is milestone 0: the design, with the numbers it rests on. It answers (a)-(g) of
the plan. COMplete's side is in its `docs/link-play-research.md` (the hardware, the cable,
the ring demo's results) and `docs/online-plan.md` (the gateway and the protocol).

The ring demo (`examples/asm/ring`, 2026-12-21) came first and settles most of the
questions for link play. It is a hand-written cart that drives the UART itself (its
registers, Timer0 as the baud clock and its own interrupt handler, entered by a call on
either BIOS), finds the other consoles, takes seats and plays in lockstep with an input
delay, a checksum on each packet and a state hash to catch desyncs. COMplete's
`tests/link_ring.rs` ran it on 2-4 consoles with up to 45 ms a hop: no lost bytes, bad
packets or desyncs. The engine's driver follows it.

## Decisions (2026-12-22)

| Question | Decision |
|---|---|
| The UART driver | The engine's own, interrupt-driven, in a link bank; no BIOS services |
| Timer0 | The link's while the link is open; sample effects are silent until it closes |
| Overruns during blits | `dma_go` serves the UART while it waits for a blit (milestone 1); flow control on a handshake line only if hardware shows overruns |
| Link play | Lockstep on inputs, 2 ticks of delay on a cable; no rollback |
| The screen | Shared: both consoles show the same picture, the camera following player 1 |
| Text boxes and choices | Answered by the player who started the script |
| Joining | Player 2 joins player 1's game: player 1's variables, flags and objects are copied over, and both start a scene together |
| Send / On received | Not for link play (lockstep already shares everything); for online play only |
| The server | A Rust crate in this repo, run locally; no public server in this phase |
| Chat | Phrases only |
| The modem | Left to the Internet cart; studio games go online through the gateway |

## (a) The UART driver

**The engine's own.** The console's BIOS has UART services (3C-42, rings in its RAM at
`0180+`), but the open BIOS doesn't, and the ring demo shows that a cart driving the
hardware itself runs the same on both. The open BIOS needs no new services. The handler is
entered by the BIOS's calling stub (`docs/bios.md`): the vector at `$0100`, its bank byte in
`$A5` mapped at MMU2, `ret` at the end, and the interrupted register bank, so it saves what
it uses.

**The pipe.** The link runs at the BIOS table's fastest rate, the one MKT and the ring demo
use: TM0D 7, selection 0. In COMplete's UART model (a bit is 32 of Timer0's compare periods)
that is a 44.8 µs bit, 22.3 kbaud, and with 8 data bits, no parity and a stop bit, a byte
every 448 µs: **2,477 CPU cycles a byte, 37 bytes a frame** each way (CPU 5.53 MHz, 60.3
frames a second). Whether a real console holds that rate is for hardware (g).

**Where the code goes.** The engine's banks have 14 bytes to spare (10,226 of 10,240), so
nearly all of it goes in a bank of its own, as the motion, text and save banks do, and only
in a game whose scripts use link play (the compiler's `LINK`; `.if LINK` in the engine):

- the **UART handler** (`uart_irq`) and `lk_next`, about 90 bytes, in the engine bank below
  `$6000`, since the stub maps `$A5`'s bank at MMU2. They move bytes between the UART and
  two rings and do nothing else. (Milestone 0 thought of a bank of its own assembled at
  `$4000`; the engine bank is simpler, and `dma_go` calls the handler too.)
- the **link bank** at `$6000` through MMU3, like the motion bank: the handshake, the
  packets, and later lockstep and the online messages. It is reached through three far
  calls: boot's `lk_boot`, the tick's `lk_tick` and the `LINK` opcode's `lk_op`.

A game without link play has none of it: its engine is byte for byte what it was. A game
with it has 273 more bytes in the engine's banks (the handler, `lk_next`, `op_link`,
`lk_pass` and the hooks; `layout.rs` allows 288 over the budget), which come out of the
room its tables have, and the link bank, 2,582 bytes of a budgeted 4,096 (half its bank,
the rest kept for online play).

**RAM.** The engine's RAM, `E004-F3FB`, has 6 bytes free (`E8FA-E8FF`). The link takes
`F600-F7FF`, the top half of the 1 KiB left to the game (`F400-F7FF`, phase 15's user
RAM, still unused), so phase 15 keeps `F400-F5FF` in one piece. It uses about 350 bytes:

| Bytes | What |
|---|---|
| 64 | the receive ring |
| 64 | the transmit ring |
| 70 | the packet being received and the one being queued (up to a DATA's 35) |
| 88 | the inputs for 8 ticks: each console's own and the other's, each slot's tick tag, pad, `pad2`, cell and hash, and our own state's hash for each tick |
| about 60 | state: the link's state and mode, the seat, IE0 as it runs, the lost scene, both HELLO numbers, timers, the link tick, player 2's input this tick, trigger bits and fraction of a pixel, whose each script is, and the counters (bad packets, lost bytes, waits, resends, desyncs) |

**Overruns.** The engine's `dma_go` masks every interrupt but DMA's while a blit runs, as
the BIOS's blit routine does. The UART keeps one received byte: a byte that arrives during
a blit waits, and a second one is an overrun. At the emulator's DMA cost (1 cycle a pixel,
not yet measured on hardware: `calibration.md`), a 48x48 blit lasts about one byte and a
full-screen background (32,000 pixels) about 13. A scene change draws two of those. So the
engine can't simply hope the bytes miss the blits.

**What the engine does (milestone 1).** In a game with link play, `dma_go` enables the
UART's request as well as DMA's while it waits for a blit, so a byte arriving wakes its
`halt`. With interrupts still off, it runs the handler itself (`call uart_irq`), clears the
request and halts again until DMA's request comes. A byte is then taken within a few
instructions of arriving, however long the blit. Whether the CPU can take an interrupt
while a transfer runs is not known for a real console. If it is stalled for the whole
transfer, bytes can still be lost on hardware. The handler counts every lost byte (the
UART's overrun bit, or the receive ring full) in `lk_over`, so the first hardware run will
show it.

**What the emulator can't show.** COMplete completes a DMA transfer as soon as it starts
and charges its time as bus contention afterwards, with interrupts on. So in the emulator
a blit never holds a byte off, and no test there can make a blit cause an overrun. The
emulator tests check that nothing is lost (`lk_over` and `lk_bad` stay 0 over ten seconds
linked), not this case.

**If hardware shows overruns**, the fallback is **flow control on a handshake line**, which
the cable carries (P3.1, RTS, to the other console's P3.3, DSR). The receiver lets its
ready line go high around long blits. The sender starts a byte only while its DSR reads
low, and its tick starts it again. The pins are already driven: the link holds both of its
lines low while open.

## (b) Timer0

Timer0 is both the UART's baud clock and the sample effects' clock (`engine.md`, Sound:
selection 1, count 1, an interrupt every 1,024 peripheral clocks, 4.88 kHz). They can't
share it. A UART bit is 32 compare periods, so at the samples' setting the link would run
at 152 baud. At the link's setting Timer0 compares every 7 peripheral clocks, 714 kHz, far
too often to interrupt. There is no other timer to move samples to: Timer1 is the tick and
the clock timer is the BIOS's.

So **samples are silent while the link is open.** `smp_start` returns at once while the
link holds Timer0 (searching or linked), and opening the link cuts a sample that is playing
(the DAC to 0 and the chip back to the music). Music is unaffected: it is the sound chip's
channels, stepped by the tick. Once the link closes, or is lost, samples play again
(`tests/link.rs`). A build warning for sample effects in a linked game, and a mark in the
editor's sound picker, are left for milestone 2. Online play holds Timer0 only while
connected.

## (c) Lockstep

Both consoles run the same game from the same state on the same inputs, so they never
disagree and only inputs cross the cable. What the engine already gets right:

- **Logic runs on logic ticks.** The main loop runs `update` once per tick due (up to 4).
  A tick's logic reads only the RAM and the pads; `tick_count` (`engine.tick`) counts logic
  ticks, not Timer1's; the random number is a 16-bit LFSR stepped by the logic.
- **Drawing, music and the clock don't feed logic.** Phase 20's clock values aren't built
  yet. When they are, a linked game reads player 1's, sent at the handshake.

What changes:

- **The tick is gated.** In a linked scene, logic tick *t* runs only once both players'
  inputs for *t* are in. Each tick, the console reads its own pad and stylus and sends them
  for tick *t + D*. Timer1 still paces the game. A tick that can't run waits: drawing and
  music go on, logic doesn't, as MKT waits. The two consoles' Timer1 rates differ a little,
  and those waits absorb the difference.
- **D is 2 ticks on a cable.** A packet (below) takes 6 bytes, 2.7 ms, and Timer1 phases
  differ by up to a tick, so 2 covers it with room. The ring demo's 4 felt slow (COMplete's
  `link-play-research.md` 7.8). Over the network, each console times the handshake's round
  trip and the larger of the two sides' D (up to 8) is used.
- **The random seed** is agreed at the handshake (the two consoles' HELLO numbers XORed)
  in place of boot's fixed `$ACE1`, so linked games don't play the same every time.
- **Player 2's inputs** come from the slots: `p2_pad`, `p2_pad2` and `p2_touch` beside
  the engine's own, which then hold player 1's on both consoles. On player 2's console the
  local pad goes into the slots as player 2's and is read back from them like the far one's,
  so neither console treats its own input differently.
- **Who answers a text box or choice.** Each thread notes the player who started it, in
  bit 7 of `T_KEY` (the button slot + 1 needs bits 0-3), so the thread record stays at 42
  bytes. Talking, a trigger, a tap or a button sets it. A scene's and a timer's scripts
  belong to player 1. The text box, choices, menus and number entry read that player's pad.
  The other console shows the same box and waits. `engine.who` (1 or 2) gives the player to
  a script: deterministic, since both consoles agree who started it.
- **No `engine.me`.** Which console a script runs on would desync any logic that read it.
  The HUD can show "P1"/"P2" text per console later, if a case comes up.
- **Saves.** Saving works on each console (each keeps its own copy). Loading a save while
  linked is refused, since each console would load its own. The build warns about load events
  in linked scenes. Passwords work, since what is typed is lockstepped.
- **The desync check.** Each INPUT carries a byte hashing the sender's state at the start
  of an earlier tick (tick - D): `rng`, `tick_count`, both players' positions and a
  sixteenth of the variables and flags, a different sixteenth each tick, so all of them are
  covered every 16 ticks for 40 bytes' work a tick. A hash that differs is a desync: the
  link closes, `engine.link` says 6, and the game goes to the Wait event's lost scene.
  `lk_desyncs` counts them for the watch, and the emulator tests treat one as a failure.
- **No rollback.** Rolling back means keeping and restoring the logic state, about 4 KB,
  and the RAM has nowhere to put it. Lockstep with D = 2 is about 2 frames of extra latency
  on a cable, and two-player Game.com games play like that.

**The shared screen.** Logic reads the camera: a tap is turned into a world position
through it (`tp_x`), menus place their sprite cursor by it, a dropped object lands by it.
So both consoles keep the same camera, and both show the same picture. In a flip-screen
scene, either player crossing an exit changes the screen for both, and player 2 arrives
beside player 1. A scrolling scene follows player 1. Keeping both players in view is left
for later; the build can't promise it in every scene.

**Player 2** is an actor slot: the last, slot 15 (`$player2`), so the scene's own actors
keep their slots and a game with link play has one fewer for them (the compiler counts it).
When a scene with a player starts, player 2's actor comes in 16 pixels to the right of
player 1's, a copy of it drawn a shade darker. Each tick, after the actors' moves and the
checks, it takes its turn: swapped into slot 0 with player 2's buttons, its own trigger
bits and its own fraction of a pixel, it is moved by the player's code (walking, collisions
and, in platformers, the jump) and the triggers, talking, taps and button scripts are
checked for it, then swapped back. That swap keeps player 2 out of the engine bank: only
the swap is in the link bank, and the engine runs the moves and checks (`lk_pass`). In a
scene with no player, only the buttons are swapped, so player 2's taps and button scripts
still work. Shmups keep one player in this phase. Noticing the player and `near` still
look at player 1 only.

**Joining.** **Wait for player 2** (`link.wait`, with a scene to go to if it's given up or
the link is lost) waits while both consoles send HELLOs. There is no search screen of the
engine's: the scene the event is in goes on, so a game shows its own, and can say what
`engine.link` says (searching, another game, another build). When each has the other's
HELLO and they match (below), the console with the lower HELLO number is player 1
(milestone 1). Player 1 then sends its level, variables and flags, its objects' places and
what it carries (about 900 bytes, in 32-byte chunks each acknowledged: about a second and
a half on the emulator's cable), while both consoles' logic holds still. Then START: the
seed (both HELLO numbers XORed), the scene playing on player 1's console, where its player
is, and its tick count. Both start that scene at link tick 0, so Wait for player 2 runs
again in its script, is over at once, and the script goes on in step on both. Whatever
each console did before it waited, they start the same.

Two consoles switched on in the same frame with the same cart are twins: their HELLO
numbers come out the same for ever. Real consoles never are; the emulator's are, so the
tests and **Play two** start player 2's console a few frames after player 1's.

**When a byte is late or lost.**

- *Late*: the tick waits (milestone 2). After 2 seconds with nothing heard (milestone 1:
  linked consoles send an ALIVE every 20 ticks), or at once when the other console's DTR
  goes high (the cable pulled, or it closed its link), the link closes and the game goes to
  the Wait event's lost scene.
- *Corrupt or lost*: packets are a fixed size with a type byte and a checksum (as the
  ring's). On a bad one the receiver drops bytes until it lines up again. A tick that has
  waited 10 ticks for the other's input asks for it again (RESEND), and the answer is that
  tick's input and the two after it. Each console keeps its last 8 ticks of input, more
  than D, for resends. Joining resends a DATA, ACK or START unanswered for 30 ticks. While
  playing, a console whose DTR goes high loses the link only once a tick has to wait, so
  both consoles closing the link on the same tick (Back to one player) isn't taken for a
  pulled cable.

**Is player 2 here** is `engine.linked`: 1 while linked. Being linked means the other
console has been heard within the last two seconds and its DTR is low.

## (d) The messages

**Link play** uses fixed-size packets with a checksum, like the ring demo's: simple, cheap
to check in the handler's spare time, and easy to line up after a bad byte.

| Packet | Bytes |
|---|---|
| HELLO | `F0`, protocol version, program id (2), build hash (2), HELLO number (2), heard (1 once it has heard the other console), sum |
| ALIVE | `F4`, sum: every 20 ticks while linked |
| DATA | `F5`, the chunk's number, 32 bytes of the copy, sum: player 1 to player 2 while joining |
| ACK | `F6`, the chunk's number, sum: player 2's answer |
| START | `F1`, the seed (2), D, the scene (2), player 1's x and y (2 each), the tick count (2), sum |
| INPUT | `E0`, the tick (low byte), pad, `pad2`, touched cell (column and row, 4 bits each), the hash of this console's state at the start of tick - D, sum |
| RESEND | `F2`, the tick wanted (low byte), sum |

The checksum is the packet's other bytes added up, XOR `$5A`, as the ring demo's. A
console leaving says nothing: its DTR going high says it.

- The **program id** is the cart header's. The **build hash** is a CRC the compiler takes
  over the game's whole source (`LK_HASH`: CRC-16/CCITT of everything but the pictures' and
  samples' bytes), so two builds of the same game refuse to pair. `engine.link` says 3 for
  another game, 4 for another build, and the search goes on.
- An INPUT is 7 bytes a tick, 422 bytes a second of the line's 2,200.
- The two handshake lines: P3.0 (DTR, to the other's CTS) and P3.1 (RTS, to the other's
  DSR) are driven low while the link is open, and go back to inputs, reading high, when it
  closes. Linked, a CTS that reads high loses the link at once.

**Online play** uses COMplete's `gc-link` online protocol (its `online-plan.md` §6): frames
with a CRC, sequence numbers, acknowledgements, resends and credits, so the gateway never
sends faster than the console reads. It isn't written yet. It is COMplete's online phase 1,
and the studio pins the tag that ships it. The engine's side is a second message layer in
the link bank over the same driver and rings: a session (hello with the program id and the
build hash), its own position for echoes, the echoes' positions, phrase ids, scores. Online
packets are larger and fewer, a few a second, and flow control works the same way: the ready
line towards the gateway, and the gateway's credits towards the console.

## (e) The server and hosting

**A local server only in this phase.** The server is a crate in this repo (`crates/gc-server`):
scores, recorded echoes and phrase chat over HTTP, then live echoes over WebSocket, in the
order of COMplete's online plan. It runs on the developer's machine. **Play online** in the
editor uses COMplete's `LocalBackend` in process with no server at all (bots, recorded echoes
from a file, scripted phrases), and a second mode runs the crate on `localhost` with
COMplete's `NetBackend`. That makes "two emulators on two machines in the same room" work on a
local network.

Hosting a public server is left for a later phase, with milestone 5 (hosting) out of this
one. When it comes: shared web hosting would do for scores, recorded echoes and polled chat,
and live echoes need a host that runs a program (COMplete's `online-plan.md` §4). The API is
designed for that split: everything but live echoes over plain HTTP.

## (f) Safety

**Phrases only.** Each game has a phrase list in the editor (up to 64, in the cart's font),
sent as phrase ids. The server passes only ids that are in the game's list. There is no
free text, so there is nothing to moderate. That also keeps the server out of the UK Online
Safety Act's user-to-user duties as far as phrases allow. Free text, the keyboard and the
moderation tools are a later phase, after a check of Ofcom's guidance at that time.

Names are chosen from word lists (adjective + animal, say), not typed, for the same reason.
The server still rate-limits each player (phrases, scores and position updates a second) and
checks that scores and positions are plausible for the game, since the emulator can edit
memory. A game made by someone else can send the studio's server only these messages, at
these rates, with these sizes. Anything else is dropped at the gateway or the server.

## (g) Real hardware

Nothing here has run on a console. There is no game.flash cart yet.
In order, once there is one:

1. **The ring demo on two consoles** on a Compete.com cable: the first test of the UART at
   22 kbaud and of COMplete's UART model against hardware (`link-play-research.md` 7.7).
2. **A studio game's link play on two consoles**, with the overrun counters on the watch
   screen.
3. **The ESP32 gateway** (COMplete's parked firmware on `gc-link`), once the link port's
   pinout and voltage are probed (`link-play-research.md` 7.4) and a plug is found.

**The modem** stays the Internet cart's. A studio game dialling out would need something
answering a phone line, and the gateway does the same job without one. Studio games go
online only through the gateway.

## Milestones, with what this changes

Milestone 1 (the driver, the handshake, Wait for player 2, Is player 2 here, the search and
lost screens) and milestone 2 (lockstep, player 2, Play two, the examples) need nothing new
from COMplete: `gc_host::link`'s `PairClock` and `Cable` at the pinned tag already pair two
consoles.

**Milestone 1 is done (2026-12-22).** The link bank (`engine/link.s`), the handler in the
engine bank, the `LINK` opcode (86) and `engine.link` (9), `link.wait` and `link.close`,
`engine.linked`, the editor's Link events, and `crates/gc-studio/tests/link.rs`: two
consoles find each other and take seats and stay linked for ten seconds with nothing lost;
pulling the cable loses the link at once and goes to the lost scene; a lone console says
HELLO every half second and B gives up; another game or build refuses to pair; and samples
are silent while linked and play once the link closes. They pass under the console's BIOS and the open BIOS.
What it left to milestone 2: making room in the engine bank for player 2 (a game with link
play runs 184 bytes over the engine's budget, which `layout.rs` allows for now), and the
build warning for samples.

**Milestone 2 is done (2026-12-22).** Lockstep with D = 2: the main loop asks the link bank
before each logic tick (`lk_gate`), and a tick runs only once both consoles' inputs for it
are in; `lk_input` sends this console's input for tick + 2 and hands the engine player 1's;
`lk_p2_in`, `lk_pass` and `lk_p2_out` give player 2 its turn. Joining copies player 1's
state and starts both at link tick 0. The desync check hashes, each tick, the random
number, the tick count, both players' positions and a sixteenth of the variables and flags
(all of them every 16 ticks); a hash that differs closes the link (`engine.link` 6) and
goes to the lost scene. Text boxes, choices, menus, entries and button waits are answered
by the player whose script it is (who started it, or **Whose turn**, `link.turn`), and
`engine.who` says which. `$player2` names player 2's actor. The build warns about samples.
**Play two** in the editor runs two consoles on the cable side by side. `examples/quest`
has Two players in its menu, and `examples/sticks` is a turn-based game. `tests/link.rs`
also checks both players moving the same on both consoles, a slow cable (three frames each
way: ticks wait, and stay in step), a lost burst of input asked for again, a desync caught,
player 2 answering its own text box, the quest for two and sticks' turns. Found on the way:
the save bank's tables had gone into the link bank in milestone 1 (now after it, checked by
`layout.rs`). Left for later: noticing the player and `near` looking at the nearer player,
two players in shmups, keeping both players in view in a scrolling scene, and refusing
loads while linked.

Milestone 2 drops **Send** and **On received** for link play: under lockstep both consoles
already run the same scripts on the same inputs, so a value one sends, the other has.
They stay for online play (milestone 3), where the console and the server do differ.

Milestones 3 and 4 wait for COMplete's online phases 1 and 2 (the protocol and
`OnlineGateway`) and a tag this repo pins. Milestone 5 (hosting, free text) is out of this
phase. Milestone 6 (hardware) waits for a game.flash cart.
