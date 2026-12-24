# The open BIOS

Phase 8's first part (`plan.md` §3.6). `bios/bios.s` is a small, clean-room BIOS that runs
studio games, and other carts written to the same contract, in the emulator without the
console's BIOS dumps. The studio's emulator tests and `gcs bios` use it when they find no
dumps. Real hardware keeps its own BIOS, so the engine is still tested against the console's
BIOS when the dumps are there.

The editor's Play uses the full one instead (below): the COMplete open BIOS, built in its own
repo, with the console's services, a menu and apps.

## Play: the COMplete open BIOS

Play, and Preview, which runs through it, use the
[COMplete open BIOS](https://github.com/jonknibbs/COMplete-open-bios) unless the user chooses their dumps. It is
MIT-licensed and does what the console's BIOS does: drawing, text, sound, timers, the
link port, the menu and the save manager. The studio doesn't build it. `bios/complete/` holds
one release's files as published: `open-internal.bin`, `open-kernel.bin`, `SHA256SUMS`,
`LICENSE` and `THIRD-PARTY-NOTICES`. `gc_studio::bios::complete` embeds the two images, and
its `VERSION` names the release.

Before power-on Play writes the 8 settings bytes the BIOS documents for tools that run one
game, at `FFF0` in battery RAM: `4F 42 01 00 00 00 01 00` (its mark, Start with slot 1, the
intro off). The BIOS then checks battery RAM (blank, so it formats the store silently), shows
the cart's start screen and runs it, with no menu. The cart draws its first frame at frame
243 from power-on (`play::OPEN_START` is 242). Play runs those frames as fast as it can and
counts the game as running 30 frames later, or once Preview sees the engine's tick move. When
the game exits (`6E`), the BIOS's menu shows.

To take a newer release:

```
gh release download vX.Y.Z -R jonknibbs/COMplete-open-bios -D bios/complete --clobber
(cd bios/complete && sha256sum -c SHA256SUMS)
```

Then set `complete::VERSION`, and run `cargo nextest run -p gc-editor -E 'test(play::)'`:
`the_open_bios_runs_the_cart_after_its_start_screen` fails if the start screen's length changed
(set `OPEN_START` to what it reports). The look snapshots of Play show the frame number, so
they change with it (`UPDATE_SNAPSHOTS=1`).

It was written from the cart interface in COMplete's
[`docs/bios-map.md`](https://github.com/jonknibbs/COMplete/blob/main/emulator/docs/bios-map.md) (sections 3,
5, 6 and 7) and from the machine state the console's BIOS leaves when it runs a cart, as the
emulator shows it. It contains no Tiger code or data.

## Building and using it

- `gc_studio::bios::images()` assembles it (gc-asm's `.kernel` mode) into the two images the
  emulator loads: the 4 KiB internal ROM and the 256 KiB kernel. Give them to
  `gc_core::Bios::from_bytes`.
- `gcs bios [DIR]` writes them as `open-internal.bin` and `open-kernel.bin` (default
  `out/bios/`). The emulator's `gc-cli --roms DIR` finds them by size like any dumps. Keep
  carts in another folder: a 256 KiB cart is the kernel's size.
- In the editor, the top bar's **BIOS** button says which is in use: "BIOS: open", the
  default, or "BIOS: your dumps" once they're chosen in its menu. Dumps found in the emulator's
  ROM folder are offered there, never used unasked.

## What it does

At power-on it sets the machine up as the console's BIOS leaves it for a cart, then runs the
cart in slot 1 straight away. There is no menu and no launch animation. The cart is sent
message 3 (init) twice, as at power-on and launch, then 0 (run). Run is entered with a jump,
with a return address pushed, because the emulator counts a cart as launched from the first
jump into it that leaves the stack where it was.

| Part | Where | What |
|---|---|---|
| Interrupt vectors | `1000-101F` | Words, pointing at the stubs below |
| Reset | `1020` | Interrupts off, kernel bank 2 at MMU1, then boot |
| Switching stubs | internal ROM | Timer1, the clock timer, PIO, external, WDT, NMI: save PS0 in `$A4`, switch to register bank `$38`, keep MMU2 in that bank's r14, map the source's bank byte (`$A5-$B3`) at MMU2 and jump through the RAM vector (`0100-010F`) |
| Calling stubs | internal ROM | Timer0 and the UART: call the handler on the running register bank, with the bank byte (`$A9`, `$A5`) at MMU2; it returns with `ret` and the stub restores MMU2. Timer0 plays the engine's samples. The UART is entered this way on the console too, so a cart's own UART handler (the ring demo's, say) runs on either BIOS |
| DMA, LCDC | internal ROM | A bare `iret` |
| Gate | `20F1` | System calls: `pushw rr6 / mov r7, #N / jmp $20F1` |
| Interrupt tail | `2142` | MMU2 from r14, PS0 from `$A4`, `iret` |
| Event post | `22FA` | Takes the event and drops it: no shell apps read events |
| Boot | bank 2 | Clears `0080-03FF`. Then the ports (P0C-P3C = `00 FC FF A2`, P3 = `73`, slot 1), the LCD (LCH `07`, LCV `27`, LCDC `B0`), Timer1 as the system tick, the clock timer (once a second), IE1 = `50`, the RAM vectors and bank bytes, and the clock at 1 January 2000. With battery RAM unsigned (no `AA AA AA AA` at `F3FC`), an empty store at `E000` (`F0 00 00 FF`) and the signature, as the console's BIOS writes at a cold boot; unlike it, nothing else in battery RAM is cleared, so tests can put save records there first |
| Shell | bank 2 | Checks `TigerDMGC` in the header (bank `$20`), stores the entry at `017A` and the slot at `017C`, maps the entry bank at MMU2 and sends the messages. A cart that returns from run, and an empty slot, end in a `halt` loop |

Services:

| Number | What |
|---|---|
| `4C` | The save record for the program id in rr0, found or made (with the caller's r2 in its header byte) and moved to the front. The ten records at `FC60-FEDF` are kept most recently used first, as the console's BIOS keeps them (checked against it, `tests/open_bios.rs`), so rr0 always comes back as `FC63`. Carry is set when the record was just made. A new record's data is all `FF`. When all ten are taken, a new record pushes the last one, the least recently used, out. Ids `0000` and `FFFF` mark free records |
| `6E` | Exit: with no menu to go back to, the console starts again. Battery RAM stays as it is |
| any other | Does nothing: carry clear, registers as they were |

The default handlers: Timer1 counts the system tick at `0112`, and the clock timer counts
seconds into minutes, hours, days (each month's length; February has 29 days when the
year, counted from 2000, divides by four), months and years at `0124-0129`. The others
return at once.

## What it doesn't do

- The menu, the built-in apps, the launch animation and its sounds, the system dialogs, the
  key repeat and the auto-power-off.
- The drawing, text, sound, timer, UART and input services. Studio games and the hand-written
  ROMs here drive the hardware themselves. Commercial carts need the real BIOS.
- The internal ROM's check of the kernel's signature.
- Slot 2.

## Tests

- `crates/gc-studio/tests/open_bios.rs`: every example project runs with no dumps. With the
  dumps present, each draws the same screens under both BIOSes over 400 frames with input,
  counted from the run message, with the open BIOS's machine started at the same frame and
  cycle the console's BIOS got there. Also: service `4C` returns and orders records as the
  console's BIOS does, the last record goes when all ten are taken, and the clock rolls over
  months, leap days and years.
- `crates/gcs/tests/open_bios.rs`: hello, the engine demo and Starfall draw the same screens
  under both BIOSes. The calibration ROM only runs, because it times itself by the clock's
  seconds, which tick at other moments under each BIOS.
- The editor's Play tests run under whichever BIOS is found, so with no dumps they run under
  this one (`GC_ROM_DIR` set to an empty folder shows it). The whole workspace's tests pass
  that way.
- `crates/gc-asm`: `.kernel`'s layout and its errors.
