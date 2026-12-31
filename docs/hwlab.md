# HW LAB: hardware tests for a flash cart

HW LAB is a cart that asks a real Game.com the questions the emulators can only guess at: how
long DMA takes, whether cart ROM is slow, what the undocumented opcodes do, how the sound and the
LCD behave. The same cart runs in COMplete, so its emulator numbers are here to compare with.

**It has only run in the emulator so far.** Nothing here has been tried on a console.

`gcs hwlab` writes two files:

| File | For |
|---|---|
| `out/hwlab.tgc` | Emulators, 256 KiB |
| `out/hwlab.bin` | A flash cart, 2 MiB: the same image repeated to fill the chip, which puts the header where the console looks for it |

A flasher that repeats small files itself (game.flash's `flash.py` with `MIRROR` set to `TRUE`)
can take the `.tgc` instead.

Source: `crates/gcs/src/hwlab.s` (menu and screens), `hwlab_rows.s` (the tests),
`hwlab_text.s` (words and sound steps).

## Before you start

- **Use fresh batteries or a mains adapter**, and note which. A low battery may change the results.
- **Your saves are safe from this cart.** It writes only the part of battery RAM that games may
  use (`F400-F7FF`). A game that keeps its own data there will lose it.
- **Don't run `gcs calib` on a console with saves you want.** That older ROM writes at `E000`,
  where the BIOS keeps every game's saves, and the BIOS then clears them all at the next
  power-on. HW LAB covers what it measured.
- **If the console asks about its data at power-on, keep it (A).** HW LAB's results are in there.

## What to do

In order of value. The first two steps answer most of the questions.

1. **Run safe tests** (4 minutes, no need to touch it). B stops between tests, and running it
   again goes on from there.
2. **Results**: photograph all ten pages. Left and right change page. `SUM` checks the numbers
   read off a photo: its first two digits are the page's 48 bytes added up, its last two are the
   running totals added up, both keeping only the last two hex digits. Use the Results pages for
   this. During a run `SUM` is the one from before the page's tests.
3. **The clock**: film the menu's `CLOCK SECONDS` beside a stopwatch for at least two minutes.
   Every count is per console second, so an error here scales all of them.
4. **Registers at launch**: photograph it.
5. **Run risky tests** (half a minute). These try LCD timings and opcodes nobody has documented,
   and one may hang the console. If it does, switch off and on, launch again and choose it again: the
   guilty row reads `HUNG` and the rest carry on. A hang is an answer too.
6. **Touch**: tap the centre of each cross with the stylus.
7. **Sound**: record all 20 steps (about 40 seconds), from the headphone socket into a PC if
   you can, uncompressed, with automatic gain off.
8. **Screen**: film each pattern, in slow motion for the two that flash.
9. **Buttons and touch, live**: try each button, then two at once, and photograph anything odd.
10. **Link port pins**: with a meter, note each contact's voltage at each step. Measure only;
    don't join contacts together.

Run the safe tests twice (**Clear results** in between) to see how much a row moves by itself.
A result reads `------` until its test has run.

## Reading the numbers

Each row is three bytes in hex. Counts are per console second unless the row says otherwise.
"Emulator" is COMplete's answer on 2026-12-31 with the console's own BIOS. Where two are given,
the first has its DMA timing on and the second has DMA instant. Counts within about 10 of each
other are the same.

### Clocks, interrupts, registers

| Row | Shown as | Emulator | Decimal | What it settles |
|---|---|---|---:|---|
| 00 | CPU LOOPS | `0229CF` | 141,775 | The CPU's speed against the console's clock. The FPGA core's 5 MHz would give `01F4CD` |
| 01 | CPU LOOPS LCD OFF | `0229D1` | 141,777 | Whether the LCD's own reads slow the CPU |
| 02 | VBLANKS IN 4 S | `0000EE` | 238 | The frame rate. About 239 is 59.7 Hz. The FPGA core's LCD formula would give about 302 |
| 03 | T1 S0 D=FF | `004C97` | 19,607 | Timer1's clock with no prescale |
| 04 | T1 S1 D=01 | `001312` | 4,882 | The /1024 prescale |
| 05 | T1 S1 D=10 | `000131` | 305 | Limit D counts D (`0131`) or D + 1 (about `011F`) |
| 06 | T1 S1 D=00 | `001313` | 4,883 | What a limit of 0 does: as 1 (`1313`), or 256 (about `0013`) |
| 07 | T1 S2 D=01 | `00098A` | 2,442 | The prescale steps |
| 08 | T1 S7 D=01 | `00004C` | 76 | The slowest prescale |
| 09 | T0 S1 D=10 | `000131` | 305 | Timer0 runs like Timer1 |
| 0A | T1 S7 TM1D CHANGES | `00004C` | 76 | TM1D reads back as the running count (`4C`) or as the limit (`00`) |
| 0B | IR1 IN,AFTER,COUNT | `000001` | 1 | IR1 inside the handler, after it, and how often it ran. First byte `40`: accepting an interrupt leaves its request set, as in the FPGA core |
| 0C | IR1 MASKED,TAKEN,IR1 | `400100` | 4,194,560 | Requests latch while masked (`40`), and how many are then taken. Middle `00`: they are lost, as in MAME |
| 0D | IR1 W40,W00,SET TAKEN | `400001` | 4,194,305 | Whether software can set and clear a request |
| 0E | TM1D DMBR LCDC READ | `007FB0` | 32,688 | TM1D after writing `5A`; the unused bits of DMBR; LCDC reads back |
| 0F | VRAM READ C000 A000 | `000000` | 0 | Whether the CPU can read VRAM. `5A` first: it can |
| 10 | READ 0400 0800 0FFF | `000000` | 0 | What unmapped addresses return |
| 11 | INT ROM 1ST,SUM | `1095B7` | 1,086,903 | The first byte and sum of the internal ROM: a different value means a different BIOS from the dump |
| 12 | KERNEL SUM | `9E86AD` | 10,389,165 | The same for the kernel ROM's 256 KiB |

If every timing row is out by the same proportion, the CPU's clock differs. If only some are,
those instructions or memories do.

### Memory speed

Each row runs sixteen of an instruction in the loop of row 13. Cycles for one =
(5,529,600 / count - 39) / 16. If row 13 differs, use its own 5,529,600 / count in place of 39.

| Row | Shown as | Emulator | Decimal | Cycles each | What it settles |
|---|---|---|---:|---:|---|
| 13 | LOOP ALONE | `0229CE` | 141,774 | 0 | The loop round every row here and below |
| 14 | NOP | `013034` | 77,876 | 2.0 | Cost of fetching one byte |
| 15 | MOV R,#N | `00D1B2` | 53,682 | 4.0 | Two bytes |
| 16 | MOVW RR,#NN | `009FFD` | 40,957 | 6.0 | Three bytes |
| 17 | READ CART ROM | `008155` | 33,109 | 8.0 | Cart ROM reads |
| 18 | READ KERNEL ROM | `008155` | 33,109 | 8.0 | Kernel ROM reads |
| 19 | READ EXT RAM | `008155` | 33,109 | 8.0 | Ext RAM reads |
| 1A | READ ON-CHIP RAM | `008155` | 33,109 | 8.0 | No bus at all: compare with 17-19 |
| 1B | WRITE EXT RAM | `008155` | 33,109 | 8.0 |  |
| 1C | WRITE ON-CHIP RAM | `008155` | 33,109 | 8.0 |  |
| 1D | WRITE VRAM | `008155` | 33,109 | 8.0 | VRAM writes with the LCD reading it |
| 1E | WRITE VRAM LCD OFF | `008156` | 33,110 | 8.0 | And without |
| 1F | LOOP, CODE IN RAM | `0229CD` | 141,773 | 0 | 13 again, fetched from RAM: slower cart ROM shows here |
| 20 | NOP, CODE IN RAM | `013035` | 77,877 | 2.0 |  |
| 21 | MOVW, CODE IN RAM | `009FFE` | 40,958 | 6.0 |  |
| 22 | RD CART, CODE IN RAM | `008156` | 33,110 | 8.0 |  |

- Rows 14-16 slower and 20-21 not: cart ROM costs extra on every fetch.
- Rows 17-1A all equal: no memory has a wait of its own.

### DMA

This is the most valuable group. In the emulator every size costs about the same here, a known
fault in its model with back-to-back transfers. The real numbers replace the model.

| Row | Shown as | Emulator | Decimal | What it settles |
|---|---|---|---:|---|
| 23 | DMA ROM 8X8 | `00A266` / `0127E0` | 41,574 / 75,744 | Fixed cost of a transfer |
| 24 | DMA ROM 32X32 | `00981B` / `0127E0` | 38,939 / 75,744 |  |
| 25 | DMA ROM 64X64 | `00981B` / `0127E0` | 38,939 / 75,744 |  |
| 26 | DMA ROM 160X200 | `00981A` / `0127E0` | 38,938 / 75,744 | Cost per pixel, from the difference to row 23 |
| 27 | SAME, LCD OFF | `00981A` / `0127DF` | 38,938 / 75,743 | Whether the LCD competes for VRAM |
| 28 | DMA ROM 160X4 | `00981A` / `0127DF` | 38,938 / 75,743 | With 29: cost per line against cost per byte |
| 29 | DMA ROM 4X160 | `00981A` / `0127DF` | 38,938 / 75,743 |  |
| 2A | DMA 64X64 TRANSP | `00981A` / `0127DF` | 38,938 / 75,743 | Transparency |
| 2B | DMA 64X64 ALL TRANSP | `00981A` / `0127DF` | 38,938 / 75,743 | Whether skipped pixels are cheaper |
| 2C | DMA 64X64 SRC X+1 | `00981A` / `0127DF` | 38,938 / 75,743 | Misaligned source |
| 2D | DMA 64X64 DEST X+1 | `00981A` / `0127DF` | 38,938 / 75,743 | Misaligned destination |
| 2E | DMA 64X64 BOTH X+1 | `00981A` / `0127DF` | 38,938 / 75,743 | Both, so aligned with each other |
| 2F | DMA 64X64 MIRRORED | `00981A` / `0127DF` | 38,938 / 75,743 |  |
| 30 | DMA KERNEL 64X64 | `00981A` / `0127DF` | 38,938 / 75,743 | Kernel ROM against cart ROM |
| 31 | DMA VRAM 160X200 | `00981A` / `0127DF` | 38,938 / 75,743 | VRAM to VRAM |
| 32 | DMA EXT>VRAM 160X4 | `00981A` / `0127DF` | 38,938 / 75,743 |  |
| 33 | DMA VRAM>EXT 160X4 | `00981A` / `0127DF` | 38,938 / 75,743 |  |
| 34 | CPU LOOPS DURING DMA | `83FFFF` | 8,650,751 | First byte: DMC afterwards. Then the loops run before DMA finished. `0001`: the CPU is stopped. `FFFF`: DMA never ended without a `halt` |
| 35 | T1 IRQS WHILE DMAING | `001312` | 4,882 | 4,882 are due. Fewer: Timer1 requests are lost behind blits, which is what slows music and timing in some games |
| 36 | DMA TRANSP+PALETTE | `646455` | 6,579,285 | Whether transparency tests the pixel before or after the palette |
| 37 | DMA MIRROR X | `E4E455` | 15,000,661 |  |
| 38 | DMA SOURCE Y DOWN | `AA5500` | 11,162,880 |  |
| 39 | DMA DEST X PAST 160 | `FFFF55` | 16,777,045 | Past the right edge: wraps to the next line, or not |
| 3A | DMA SRC X PAST 256 | `005555` | 21,845 |  |
| 3B | DMA ONTO ITSELF | `1B1B1B` | 1,776,411 | A blit over its own source: how much is read before writing |

For rows 23-33, cycles for one transfer = 5,529,600 / count, less the loop round it, about 73
(the instant-DMA figure). A 160x200 transfer is 32,000 pixels, so at one cycle a pixel row 26
would read about `0000AC`.

Rows 36-3B are bytes read back from the picture, not counts.

### UART

No cable is needed: the console reports when each byte has gone.

| Row | Shown as | Emulator | Decimal | What it settles |
|---|---|---|---:|---|
| 3C | UART BYTES S0 D=07 | `000875` / `00088E` | 2,165 / 2,190 | The bit length again, and what 3E is compared with |
| 3D | UART BYTES S0 D=10 | `0003CC` | 972 | Bit length: 32 Timer0 periods (about 972) or 64 (about 486) |
| 3E | UART 2 WRITES D=07 | `00088E` | 2,190 | The same as 3C: a second write waits in a holding register or is dropped. Half: each is sent |
| 3F | UART URTS URTR P3 | `42007F` | 4,325,503 | URTS, the byte received, P3. Middle `A5`: the console hears itself |

### Instruction timing

As under Memory speed. The emulator's figures are MAME's. For a pair (`PUSH+POP`), the figure is
for both.

| Row | Shown as | Emulator | Decimal | Cycles each |
|---|---|---|---:|---:|
| 40 | MOV R0,R1 | `00D1B2` | 53,682 | 4.0 |
| 41 | MOV R14,R15 | `009FFD` | 40,957 | 6.0 |
| 42 | MOV R14,#N | `009FFD` | 40,957 | 6.0 |
| 43 | MOV R0,NNNN | `004D6A` | 19,818 | 15.0 |
| 44 | MOV R0,NNNN(RR2) | `006476` | 25,718 | 11.0 |
| 45 | MOV R0,@R5 | `009FFD` | 40,957 | 6.0 |
| 46 | MOV R0,(RR2)+ * | `00555F` | 21,855 | see below |
| 47 | MOVW RR0,RR2 | `008F0A` | 36,618 | 7.0 |
| 48 | MOVW RR0,@RR2 | `006476` | 25,718 | 11.0 |
| 49 | MOVW @RR2,RR0 | `006476` | 25,718 | 11.0 |
| 4A | ADD R0,R1 | `00B580` | 46,464 | 5.0 |
| 4B | ADD R14,R15 | `009FFD` | 40,957 | 6.0 |
| 4C | ADD R0,#N | `009FFD` | 40,957 | 6.0 |
| 4D | ADD R0,@RR2 | `008155` | 33,109 | 8.0 |
| 4E | ADDW RR0,RR2 | `006C89` | 27,785 | 10.0 |
| 4F | ADDW RR0,#NN | `006C89` | 27,785 | 10.0 |
| 50 | ANDW RR0,RR2 | `005220` | 21,024 | 14.0 |
| 51 | INC R0 | `00D1B2` | 53,682 | 4.0 |
| 52 | INCW RR0 | `008155` | 33,109 | 8.0 |
| 53 | SLL R0 | `00D1B2` | 53,682 | 4.0 |
| 54 | SWAP R0 | `008F09` | 36,617 | 7.0 |
| 55 | DA R0 | `00D1B0` | 53,680 | 4.0 |
| 56 | MULT RR0,R5 | `003310` | 13,072 | 24.0 |
| 57 | DIV RR0,RR4 | `001B4E` | 6,990 | 47.0 |
| 58 | DIV RR0,#3 | `001D12` | 7,442 | 44.0 |
| 59 | BSET R0,#3 | `00D1B0` | 53,680 | 4.0 |
| 5A | BMOV BF,R0,#3 | `009FFD` | 40,957 | 6.0 |
| 5B | MOVM R0,#M,#N | `008154` | 33,108 | 8.0 |
| 5C | BR TAKEN | `008155` | 33,109 | 8.0 |
| 5D | BR NOT TAKEN | `00D1B0` | 53,680 | 4.0 |
| 5E | JMP TAKEN | `009FFD` | 40,957 | 6.0 |
| 5F | JMP NOT TAKEN | `009FFC` | 40,956 | 6.0 |
| 60 | DBNZ TAKEN | `006CAC` | 27,820 | 10.0 |
| 61 | BBS TAKEN | `006C88` | 27,784 | 10.0 |
| 62 | BBS NOT TAKEN | `009FFC` | 40,956 | 6.0 |
| 63 | CALL+RET | `00373E` | 14,142 | 22.0 |
| 64 | PUSH+POP | `003999` | 14,745 | 21.0 |
| 65 | PUSHW+POPW | `003310` | 13,072 | 24.0 |
| 66 | DI+EI | `00D1B2` | 53,682 | 4.0 |

Row 46 sets its pointer again each time round, which is in its count: compare it only with the
emulator's.

### What instructions do

The result, then PS1 in the last byte: C Z S V D H B I from bit 7 down. The emulator follows
MAME, and any difference here is a bug to fix in both.

| Row | Shown as | Emulator | What it settles |
|---|---|---|---|
| 67 | ADC 7F+01 | `008024` |  |
| 68 | ADC 80+80 | `0000C0` |  |
| 69 | ADDW 7FFF+0001 | `800024` | 16-bit flags: which carry sets H, which byte sets V |
| 6A | ADDW 0FFF+0001 | `100004` |  |
| 6B | ADDW 000F+0001 | `001004` |  |
| 6C | ANDW FFFF,8000 | `800000` | S and Z of a 16-bit AND |
| 6D | CMP 10,01 D+H SET | `00100C` | Whether CMP clears D and H |
| 6E | SUB 10,01 | `000F0C` | H on a borrow |
| 6F | NEG 00 | `0000C0` | C of NEG 0 |
| 70 | NEG 80 | `008030` |  |
| 71 | INC 7F | `008020` | V of INC and DEC |
| 72 | INC FF | `000050` |  |
| 73 | DEC 80 | `007F00` |  |
| 74 | DEC 00 | `00FF30` |  |
| 75 | INCW 7FFF | `800020` |  |
| 76 | DA 9A | `0000C0` |  |
| 77 | DA AFTER 42-15 | `00270C` | DA after a subtraction |
| 78 | SWAP 0F | `00F000` |  |
| 79 | EXTS 0080 | `FF8000` |  |
| 7A | MULT RR0,FF ALL FLAGS | `FE01AE` | Which flags MULT leaves alone |
| 7B | MULT R1 (ODD),3 | `020000` | MULT with an odd register |
| 7C | DIV 1234/7 | `029900` |  |
| 7D | DIV 1234/0 | `123410` | Division by zero: the quotient left |
| 7E | DIV REM IN R4,R5 | `050700` | Where the remainder goes |
| 7F | BYTE -(R2) | `220400` | Order of the decrement and the read |
| 80 | MOV @R2,#77: R4,R6 | `067700` | Whether `@R2` means register or memory page 0 |
| 81 | BMOV BF,R0,#7 | `008002` |  |
| 82 | BTST 0F,F0 V+C SET | `000FC0` | Which flags BTST leaves alone |
| 83 | POP TO PS1 BITS | `00FEFE` | Which PS1 bits POP can set |

### Risky

| Row | Shown as | Emulator | What it settles |
|---|---|---|---|
| 84 | VBL 4 S LCV=2F | `0000EF` | Whether LCV sets the frame rate. The FPGA core's formula: about 290 |
| 85 | VBL 4 S LCH=0F | `0000EF` | Whether LCH does. The formula: about 151 |
| 86 | VBL 4 S LCDC=B2 | `0000EF` | Whether LCDC's low bits do. The formula: about 151 |
| 87 | OPCODE 2D L,REGS,PS1 | `070080` | In the emulator all nine do nothing, one byte long |
| 88 | OPCODE 3D L,REGS,PS1 | `070080` |  |
| 89 | OPCODE 59 L,REGS,PS1 | `070080` |  |
| 8A | OPCODE F2 L,REGS,PS1 | `070080` |  |
| 8B | OPCODE F3 L,REGS,PS1 | `070080` |  |
| 8C | OPCODE F4 L,REGS,PS1 | `070080` |  |
| 8D | OPCODE F5 L,REGS,PS1 | `070080` |  |
| 8E | OPCODE F6 L,REGS,PS1 | `070080` |  |
| 8F | OPCODE F7 L,REGS,PS1 | `070080` |  |

For 87-8F:

- First byte: `7`, one byte long; `6`, two; `4`, three. Add `08` if the stack pointer moved and
  `10` if the register bank changed.
- Second byte: how many registers changed, then the last one that did.
- Third byte: PS1 afterwards. It was 0 before, and `80` is the test's own.

### Touch (90-9C)

The column, the row, and how many crossings read as touched. The labels give the cross's position
on the 200x160 screen. This shows where the touch grid really sits over the picture, and how often
a stylus covers two cells.

## The other screens

**Sound.** In the emulator:

| Steps | Emulator | What it settles |
|---|---|---|
| SG0 N=356, 40, 20 | 440, 4,010 and 8,220 Hz | The pitch formula |
| SG0 N=1, N=0 | Silent | What very short periods do |
| SQUARE LEVEL 31 to 1 | In proportion to the level | The volume curve |
| SG1; both at once | As SG0; the two added | Whether the mix clips |
| RAMP WAVE | The low nibble is played first | A rising or a falling ramp |
| NOISE N=4095, 356, 20 | An approximation | The noise's rate and, from the slow one, its pattern |
| DAC, SGC=88, 89, 80 | See the recording | Whether the DAC silences the other channels, and which bits enable it |

Record the emulator's to compare: `gc-cli run --cart out/hwlab.tgc --audio lab.wav`, with
`--press` to choose the test.

**Screen.** LCDC `80` to `B0` are the four palettes, and `B1` shows what bit 0 does. Then a block
that goes light and dark every half second (the LCD's response time), one that does so every
vblank (grey, or a flicker?), and the LCD switched off (light or dark?).

**Link port.** Which contact goes low at `DTR LOW` and `RTS LOW`, and which moves at `TXD SLOW`,
gives the pinout. The highest voltage seen gives the logic level. The idle voltage of the others
says which are inputs.

## Sending the results to the emulator

Photos of the ten pages and the registers screen, and the recordings, are enough to work from. Add
the hardware's column to the tables here when they exist.
