; RING DEMO: two to four Game.com consoles in one game, over a ring of link cables.
;
; Each console's TXD goes to the next console's RXD, and the last console's to the first's
; (COMplete's docs/link-play-research.md, section 7). With two consoles that is the
; ordinary Compete.com cable. Every console hears only the console before it, so every
; packet is stored and forwarded round the ring until it gets back to its sender.
;
; 1. Press A to join. The console picks an id and sends a HELLO every half second. Every
;    console forwards every HELLO that isn't its own, adding one to its hop count, and
;    notes the id. When its own HELLO comes back, the hop count gives the number of
;    consoles in the ring; once it has seen that many ids, the order of the ids gives
;    each console its seat (the lowest id is player 1).
; 2. Then the game runs in lockstep with a fixed input delay: each frame, each console
;    sends its pad for DELAY frames later, tagged with its seat, the frame, and a hash of
;    its game state. A console runs frame f only once it holds every seat's input for f,
;    so every console runs exactly the same frames whatever the cable's latency. Each
;    player moves a sprite with the D-pad.
; 3. The HUD counts ticks spent waiting for inputs (WAIT), packets with a bad checksum
;    (BAD) and frames where another console's state hash differed from ours (DESYNC).
;
; The cart drives the UART itself (its registers, Timer0 as the baud clock and its own
; UART interrupt handler), so it needs no BIOS link services and runs on the console's
; BIOS and on the open BIOSes alike.
;
; Build and run (COMplete's gc-cli; `--roms demo` is the studio's open BIOS):
;   gcs asm examples/asm/ring/ring.s -o out/ring.tgc
;   gc-cli --roms demo link --cart out/ring.tgc --consoles 4 --frames 600 \
;       --press-a 40:a:4 --press-b 47:a:4 --press-c 54:a:4 --press-d 61:a:4 \
;       --press-a 200:right:60 --press-c 240:left:30 --sheet ring.png --every 150
; (`--press` alone presses on every console at once. Consoles that join on the very same
; frame from identical states, as emulated twins are, pick the same id; real players
; never press within the same few microseconds.)
;
; Register use: every routine may change r0-r9 unless its comment says otherwise; r10-r15
; are kept, except where a routine's comment says it moves rr10, rr12 or r10-r11 (the
; frame, play and drawing routines, and what calls them). The link routines (link_poll
; and what it calls) use r0-r9 only, which put_string relies on. The Timer1 handler runs on
; the BIOS's handler register bank and must leave its r14 alone (it holds MMU2); the UART
; handler runs on the interrupted bank and saves what it uses.

; ================================================================= the cart header
        .title "RING DEMO"
        .program_id 0           ; nothing saved
        .chip 256K

; ================================================================= constants
; --- the screen
SCREEN_W = 200
VRAM0 = $A000
VRAM_END = $E000
PAGE1 = $2000                   ; VRAM page 1 - page 0
COLUMN = 40                     ; VRAM bytes in a screen column
RULE = VRAM0 + 140 / 4          ; rows 140-143 of column 0: the rule above the text
RULE_BITS = %00001100           ; pen 3 in row 142
TEXT_X = 4
LINE1 = VRAM0 + TEXT_X * COLUMN + 144 / 4       ; text rows start on a multiple of 4
LINE2 = VRAM0 + TEXT_X * COLUMN + 152 / 4
ROW1 = VRAM0 + 144 / 4          ; column 0 of each text line, for clearing it
ROW2 = VRAM0 + 152 / 4

; --- the players
MAX_PLAYERS = 4
SPR_W = 8
MAX_X = SCREEN_W - SPR_W
MAX_Y = 130                     ; the playfield is rows 0-139
START_Y = 64
SPEED = 2                       ; pixels a frame

; --- states
ST_WAIT = 0                     ; PRESS A TO JOIN
ST_FIND = 1                     ; sending HELLOs, waiting to see the whole ring
ST_PLAY = 2                     ; lockstep

; --- the protocol. Every packet is PK_SIZE bytes, the last a checksum.
;   HELLO  F0      id hi   id lo   hops    sum
;   INPUT  E0+seat frame   pad     hash    sum      (frame: the low byte of the frame it is for)
PK_SIZE = 5
T_HELLO = $F0
T_INPUT = $E0
SUM_KEY = $5A                   ; sum = (bytes 0-3 added up) XOR SUM_KEY
DELAY = 4                       ; frames between sending an input and running it
SLOTS = 16                      ; frames of input kept per seat (a power of 2, > DELAY)
HELLO_EVERY = 30                ; ticks between HELLOs until ours comes back
MAX_HOPS = 8                    ; a HELLO that went round this often has lost its sender
MAX_OWED = 4                    ; frames a console may fall behind its ticks
COUNTS_EVERY = 16               ; ticks between redraws of the counters (a power of 2)
PAD_SENT = $0F                  ; the pad bits sent: the D-pad

; --- objects in RAM, one per player (as Starfall's)
O_ON = 0
O_X = 1
O_Y = 2
O_SPR = 3
O_RECT0 = 4                     ; x, y, w, h last drawn on VRAM page 0 (w = 0: nothing)
O_RECT1 = 8                     ; the same for page 1
OBJ_SIZE = 12

; --- DMA
SHEET_BANK = bank(sheet) / 2
ERASER_LINE = 32                ; sheet lines 32-63 are blank
DMC_OPAQUE = $83
DMC_TRANSPARENT = $82
PALETTE = $E4

; --- timing
TICK_SELECT = $81               ; Timer1: 60 ticks a second, as Starfall
TICK_LIMIT = 81
MAX_CATCH_UP = 4
IE0_RUN = $08                   ; the UART's interrupt; LCDC and DMA requests are polled
IE1_RUN = $50                   ; Timer1 and the clock timer

; --- the link port
UART_RATE = $07                 ; TM0D: the BIOS rate table's fastest entry (5)
TM0_ON = $80
URTC_OFF = $04                  ; 8 data bits, no parity, one stop bit; both directions off
URTC_ON = $1C                   ; the same, transmit and receive on
URTS_RX_FULL = 0                ; URTS bits
URTS_TX_EMPTY = 1
IR0_UART = 3
BUF = 128                       ; the receive and transmit rings (a power of 2)
BUF_MASK = BUF - 1

; --- the pad bits in `pad` (U D L R Menu Pause Sound A)
PAD_UP = 0
PAD_DOWN = 1
PAD_LEFT = 2
PAD_RIGHT = 3
PAD_A = 7

; --- the BIOS
IRQ_TAIL = $2142                ; how a Timer1 handler returns (restores MMU2 and PS0, iret)
TIMER1_VECTOR = $0102
TIMER1_BANK = $A6
UART_VECTOR = $0100
UART_BANK = $A5

; ================================================================= RAM
        .org $F400
ram_start:
; The first block is read by COMplete's ring tests (gc-host tests/link_ring.rs): keep it
; where it is.
state:       .ds 1              ; F400: ST_*
seat:        .ds 1              ; F401: 0-3, once playing
players:     .ds 1              ; F402: consoles in the ring, 0 until our HELLO is back
frame:       .ds 2              ; F403: the next frame to run
waits:       .ds 2              ; F405: ticks that passed without the frame they owed
bad:         .ds 2              ; F407: packets with a bad checksum
desyncs:     .ds 2              ; F409: frames where a seat's state hash differed from ours
objects:     .ds OBJ_SIZE * MAX_PLAYERS ; F40B
; The rest.
ticks:       .ds 1              ; counted by the Timer1 handler
done_ticks:  .ds 1
due:         .ds 1
back_page:   .ds 1
pad:         .ds 1
pad_new:     .ds 1
clock:       .ds 2              ; ticks since the start, for our id
spins:       .ds 2              ; passes through `poll`, the other half of our id
my_id:       .ds 2
own_back:    .ds 1              ; 1: our HELLO came back round
known_n:     .ds 1              ; other consoles' ids seen
known_ids:   .ds 2 * (MAX_PLAYERS - 1)
hello_timer: .ds 1
owed:        .ds 1              ; frames due (one a tick) but not yet run
text_dirty:  .ds 1              ; 1: redraw the status or counters line
vbl_limit:   .ds 1
frame_at:    .ds 2              ; where the HUD's frame number is drawn
rx_head:     .ds 1              ; the receive ring: the handler writes at head
rx_tail:     .ds 1
tx_head:     .ds 1              ; the transmit ring: the handler sends from tail
tx_tail:     .ds 1
pk_len:      .ds 1              ; bytes of the packet being received
pk_buf:      .ds PK_SIZE
out_buf:     .ds PK_SIZE        ; the packet being sent
in_tag:      .ds SLOTS * MAX_PLAYERS    ; per seat and slot: the frame's low byte,
in_pad:      .ds SLOTS * MAX_PLAYERS    ;   the pad,
in_hash:     .ds SLOTS * MAX_PLAYERS    ;   and the sender's state hash
rx_buf:      .ds BUF
tx_buf:      .ds BUF
ram_end:
        .if ram_end > $F800
        .error "out of the game's RAM (F400-F7FF)"
        .endif

; ================================================================= bank $20: code
        .bank $20
        .org $4020
entry:  cmp r2, #0              ; 0: run; return from every other message
        br z, start
        ret

start:  di
        mov MMU3, #bank(font)
        movw rr0, #ram_start
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #ram_end
        br nz, .clr
        call init_inputs
        movw rr0, #tick_irq
        movw TIMER1_VECTOR, rr0
        mov TIMER1_BANK, #bank(tick_irq)
        mov TM1D, #TICK_LIMIT
        mov TM1C, #TICK_SELECT
        call uart_init
        mov IE0, #IE0_RUN
        mov IE1, #IE1_RUN
        call clear_screen
        bclr LCDC, #6
        mov r0, #1
        mov back_page, r0
        call show_title
        ei

; ----------------------------------------------------------------- the main loop
; Between frames it handles the link: what has arrived is parsed and forwarded, and a
; frame owed runs as soon as every seat's input for it is in.
main:   call poll
        mov r0, ticks
        mov r1, done_ticks
        mov r2, r0
        sub r2, r1
        br z, main
        cmp r2, #MAX_CATCH_UP + 1
        br c, .run
        mov r2, #MAX_CATCH_UP
        mov r1, r0
        sub r1, r2
.run:   add r1, r2
        mov done_ticks, r1
        mov due, r2
.tick:  call link_poll           ; between ticks too: a slow frame mustn't fill the ring
        call update
        mov r0, due
        dec r0
        mov due, r0
        br nz, .tick
        call render
        call wait_vblank
        mov r0, back_page
        cmp r0, #0
        br z, .show0
        bset LCDC, #6
        clr r0
        br .flip
.show0: bclr LCDC, #6
        mov r0, #1
.flip:  mov back_page, r0
        br main

; Handle what the link has brought, and run any frame owed whose inputs are all in.
; Moves rr10 (run_frame).
poll:   movw rr0, spins
        incw rr0
        movw spins, rr0
        call link_poll
        mov r0, state
        cmp r0, #ST_PLAY
        br nz, .done
        jmp advance
.done:  ret

; Wait for the LCD's vblank request (or 2 ticks), handling the link meanwhile.
wait_vblank:
        mov r0, ticks
        add r0, #2
        mov vbl_limit, r0
        bclr IR0, #0
.w:     bbs IR0, #0, .done
        call poll
        mov r0, ticks
        mov r1, vbl_limit
        cmp r0, r1
        br nz, .w
.done:  ret

; Timer1, on the BIOS's handler register bank.
tick_irq:
        mov r0, ticks
        inc r0
        mov ticks, r0
        movw rr0, clock
        incw rr0
        movw clock, rr0
        jmp IRQ_TAIL

; ----------------------------------------------------------------- one tick
update: call read_input
        mov r0, state
        cmp r0, #ST_PLAY
        jmp z, play_tick
        cmp r0, #ST_FIND
        jmp z, find_tick
        mov r0, pad_new         ; waiting: A joins
        bbs r0, #PAD_A, join
        ret

; Pick our id and start looking for the others.
join:   movw rr0, clock         ; when A was pressed, to the tick and the main-loop pass
        movw rr2, spins
        xorw rr0, rr2
        cmpw rr0, #0
        br nz, .id
        movw rr0, #1
.id:    movw my_id, rr0
        mov r0, #ST_FIND
        mov state, r0
        clr r0
        mov hello_timer, r0     ; the first HELLO on the next tick
        mov r0, #1
        mov text_dirty, r0
        call clear_line2
        ret

; Until our HELLO comes back, send one every HELLO_EVERY ticks. Once it has, and every
; other console's id has been seen, take our seat and start.
find_tick:
        mov r0, own_back
        cmp r0, #0
        br nz, .closed
        mov r0, hello_timer
        cmp r0, #0
        br nz, .count
        call send_hello
        mov r0, #HELLO_EVERY
.count: dec r0
        mov hello_timer, r0
        jmp draw_status
.closed:
        mov r0, players
        cmp r0, #MAX_PLAYERS + 1
        jmp nc, draw_status     ; a ring this big isn't playable
        mov r1, known_n
        inc r1
        cmp r1, r0
        jmp c, draw_status      ; someone's HELLO hasn't reached us yet
        jmp begin_play

; Our seat is the number of ids below ours. Each player starts at its own place; then
; our input for frame DELAY goes out (frames 0 to DELAY-1 run with no input). Moves rr10.
begin_play:
        clr r4
        mov r5, known_n
        movw rr0, my_id
        movw rr2, #known_ids
        cmp r5, #0
        br z, .set
.below: movw rr6, @rr2
        addw rr2, #2
        cmpw rr6, rr0
        br nc, .next
        inc r4
.next:  dbnz r5, .below
.set:   mov seat, r4
        movw rr10, #objects
        clr r4
        mov r5, players
.p:     mov r0, #1
        mov O_ON(rr10), r0
        clr r2
        mov r3, r4
        addw rr2, #start_x
        mov r0, @rr2
        mov O_X(rr10), r0
        mov r0, #START_Y
        mov O_Y(rr10), r0
        mov O_SPR(rr10), r4
        addw rr10, #OBJ_SIZE
        inc r4
        dbnz r5, .p
        mov r0, #ST_PLAY
        mov state, r0
        clr r0
        mov owed, r0
        call send_input
        jmp draw_hud

; A frame is owed each tick. A tick that comes round with the last one still owed was
; spent waiting for someone's input.
play_tick:
        mov r0, owed
        cmp r0, #0
        br z, .owe
        movw rr2, waits
        incw rr2
        movw waits, rr2
        mov r1, #1
        mov text_dirty, r1
.owe:   cmp r0, #MAX_OWED
        br nc, .run
        inc r0
        mov owed, r0
.run:   call advance
        call draw_frame
        mov r0, text_dirty      ; the counters take a frame's time to draw: at most every
        cmp r0, #0              ; COUNTS_EVERY ticks
        br z, .done
        mov r0, ticks
        and r0, #COUNTS_EVERY - 1
        br nz, .done
        jmp draw_counts
.done:  ret

; Run owed frames for as long as every seat's input is in. Moves rr10.
advance:
        mov r0, owed
        cmp r0, #0
        br z, .done
        call run_frame
        br z, advance
.done:  ret

; Run `frame` if every seat's input for it is in, and send ours for frame + DELAY. Z set
; if it ran. Moves rr10.
run_frame:
        mov r1, frame + 1       ; the low byte: inputs are tagged with it
        mov r6, r1
        and r6, #SLOTS - 1
        clr r4                  ; rr4 = seat x SLOTS + slot, from seat 0
        mov r5, r6
        mov r7, players
.have:  mov r0, in_tag(rr4)
        cmp r0, r1
        br nz, .wait
        add r5, #SLOTS
        dbnz r7, .have
        mov r5, seat            ; our own state hash, to compare the others' with
        swap r5
        or r5, r6
        mov r3, in_hash(rr4)
        mov r5, r6
        movw rr10, #objects
        mov r7, players
.apply: mov r0, in_hash(rr4)
        cmp r0, r3
        br z, .same
        movw rr0, desyncs
        incw rr0
        movw desyncs, rr0
        mov r0, #1
        mov text_dirty, r0
.same:  mov r0, in_pad(rr4)
        call move_player
        addw rr10, #OBJ_SIZE
        add r5, #SLOTS
        dbnz r7, .apply
        movw rr0, frame
        incw rr0
        movw frame, rr0
        mov r0, owed
        dec r0
        mov owed, r0
        call send_input
        clr r0
        cmp r0, #0              ; Z: it ran
.wait:  ret

; Move the player at rr10 by the pad in r0. Uses r1.
move_player:
        mov r1, O_X(rr10)
        bbc r0, #PAD_LEFT, .right
        sub r1, #SPEED
        br nc, .right
        clr r1
.right: bbc r0, #PAD_RIGHT, .x
        add r1, #SPEED
        cmp r1, #MAX_X + 1
        br c, .x
        mov r1, #MAX_X
.x:     mov O_X(rr10), r1
        mov r1, O_Y(rr10)
        bbc r0, #PAD_UP, .down
        sub r1, #SPEED
        br nc, .down
        clr r1
.down:  bbc r0, #PAD_DOWN, .y
        add r1, #SPEED
        cmp r1, #MAX_Y + 1
        br c, .y
        mov r1, #MAX_Y
.y:     mov O_Y(rr10), r1
        ret

; r0 = a hash of the game state: every player's position. Uses r1, rr2, r5.
state_hash:
        clr r0
        movw rr2, #objects
        mov r5, #MAX_PLAYERS
.o:     mov r1, O_X(rr2)
        rl r0
        xor r0, r1
        mov r1, O_Y(rr2)
        rl r0
        xor r0, r1
        addw rr2, #OBJ_SIZE
        dbnz r5, .o
        ret

; ----------------------------------------------------------------- input slots
; Frames 0 to DELAY-1 run with no input from anyone; every other slot is tagged with a
; frame it can't be asked for until a real input has overwritten it.
init_inputs:
        clr r4
        clr r5
.slot:  mov r0, r5
        and r0, #SLOTS - 1
        cmp r0, #DELAY
        br c, .tag
        xor r0, #$80
.tag:   mov in_tag(rr4), r0
        inc r5
        cmp r5, #SLOTS * MAX_PLAYERS
        br nz, .slot
        ret

; Keep an input: seat r0, frame r1 (its low byte), pad r2, hash r3. Uses rr4, r6; keeps
; r0-r3.
store_input:
        clr r4
        mov r5, r0
        swap r5                 ; seat x SLOTS
        mov r6, r1
        and r6, #SLOTS - 1
        or r5, r6
        mov in_tag(rr4), r1
        mov in_pad(rr4), r2
        mov in_hash(rr4), r3
        ret

; ----------------------------------------------------------------- packets out
send_hello:
        mov r0, #T_HELLO
        mov out_buf, r0
        movw rr0, my_id
        movw out_buf + 1, rr0
        clr r0
        mov out_buf + 3, r0
        jmp send_out

; Our pad for frame + DELAY, with the hash of the state now: keep it and send it.
send_input:
        call state_hash
        mov r3, r0
        movw rr0, frame
        addw rr0, #DELAY        ; r1 = the frame's low byte
        mov r2, pad
        and r2, #PAD_SENT
        mov r0, seat
        call store_input
        add r0, #T_INPUT
        mov out_buf, r0
        mov out_buf + 1, r1
        mov out_buf + 2, r2
        mov out_buf + 3, r3
send_out:
        movw rr2, #out_buf
        call pk_sum
        mov out_buf + 4, r0
        movw rr8, #out_buf
; Queue the packet at rr8 and start sending. A packet that doesn't fit is dropped whole.
send_packet:
        mov r0, tx_tail
        mov r1, tx_head
        sub r0, r1
        dec r0
        and r0, #BUF_MASK       ; the room left
        cmp r0, #PK_SIZE
        br c, .full
        mov r6, #PK_SIZE
.b:     mov r0, (rr8)+
        call tx_put
        dbnz r6, .b
        di                      ; if the transmitter is idle, its interrupt won't come:
        bbc URTS, #URTS_TX_EMPTY, .busy ; send the first byte here
        call tx_next
.busy:  ei
.full:  ret

; Put r0 in the transmit ring (which has room). Uses r1, r2, rr4.
tx_put: mov r1, tx_head
        movw rr4, #tx_buf
        add r5, r1
        adc r4, #0
        mov @rr4, r0
        inc r1
        and r1, #BUF_MASK
        mov tx_head, r1
        ret

; If the transmit ring isn't empty, send its oldest byte (the transmitter is idle). Called
; from the UART handler and from send_packet with interrupts off. Uses r1-r5.
tx_next:
        mov r1, tx_tail
        mov r2, tx_head
        cmp r1, r2
        br z, .done
        movw rr4, #tx_buf
        add r5, r1
        adc r4, #0
        mov r3, @rr4
        mov URTT, r3
        inc r1
        and r1, #BUF_MASK
        mov tx_tail, r1
.done:  ret

; r0 = the checksum of the 4 bytes at rr2. Uses r1.
pk_sum: mov r0, @rr2
        mov r1, 1(rr2)
        add r0, r1
        mov r1, 2(rr2)
        add r0, r1
        mov r1, 3(rr2)
        add r0, r1
        xor r0, #SUM_KEY
        ret

; ----------------------------------------------------------------- the UART
uart_init:
        mov URTC, #URTC_OFF     ; both directions off while the rate changes
        mov TM0D, #UART_RATE    ; Timer0 is the baud clock
        mov TM0C, #TM0_ON
        movw rr0, #uart_irq
        movw UART_VECTOR, rr0
        mov UART_BANK, #bank(uart_irq)
        bclr IR0, #IR0_UART
        mov URTC, #URTC_ON
        ret

; The UART's interrupt: a byte has arrived, or one has gone out, or both. A byte that
; arrives with the receive ring full is lost. The BIOS calls it on the interrupted register
; bank, with its bank at MMU2 (COMplete's bios-map, section 5), so it saves what it uses
; and returns with `ret`; the BIOS puts MMU2 back and returns from the interrupt.
uart_irq:
        pushw rr0
        pushw rr2
        pushw rr4
        mov r0, URTS
        bbc r0, #URTS_RX_FULL, .tx
        mov r1, URTR
        mov r2, rx_head
        movw rr4, #rx_buf
        add r5, r2
        adc r4, #0
        mov @rr4, r1
        inc r2
        and r2, #BUF_MASK
        mov r3, rx_tail
        cmp r2, r3
        br z, .tx
        mov rx_head, r2
.tx:    bbc r0, #URTS_TX_EMPTY, .done
        call tx_next
.done:  popw rr4
        popw rr2
        popw rr0
        ret

; ----------------------------------------------------------------- packets in
; Parse every byte the handler has put in the receive ring. Keeps r10-r15.
link_poll:
        mov r1, rx_tail
        mov r2, rx_head
        cmp r1, r2
        br z, .done
        movw rr4, #rx_buf
        add r5, r1
        adc r4, #0
        mov r0, @rr4
        inc r1
        and r1, #BUF_MASK
        mov rx_tail, r1
        call parse_byte
        br link_poll
.done:  ret

; Add byte r0 to the packet being received. A packet starts with a type byte; a packet
; whose checksum is wrong is counted, and the search for the next one starts at its
; second byte.
parse_byte:
        mov r1, pk_len
        cmp r1, #0
        br nz, .add
        call is_type
        br nz, .done            ; not the start of a packet
.add:   movw rr2, #pk_buf
        add r3, r1
        adc r2, #0
        mov @rr2, r0
        inc r1
        mov pk_len, r1
        cmp r1, #PK_SIZE
        br nz, .done
        movw rr2, #pk_buf
        call pk_sum
        mov r1, pk_buf + 4
        cmp r0, r1
        jmp z, on_packet
        movw rr0, bad
        incw rr0
        movw bad, rr0
        mov r0, #1
        mov text_dirty, r0
        jmp resync
.done:  ret

; Z set if r0 is a packet type. Uses r2.
is_type:
        cmp r0, #T_HELLO
        br z, .yes
        mov r2, r0
        and r2, #$FC
        cmp r2, #T_INPUT
.yes:   ret

; Drop the packet buffer's first byte, and more until it starts with a type byte.
resync: mov r1, pk_len
        dec r1
        mov pk_len, r1
        br z, .done
        movw rr2, #pk_buf
        mov r4, r1
.shift: mov r0, 1(rr2)
        mov (rr2)+, r0
        dbnz r4, .shift
        mov r0, pk_buf
        call is_type
        br nz, resync
.done:  ret

on_packet:
        clr r0
        mov pk_len, r0
        mov r0, pk_buf
        cmp r0, #T_HELLO
        br z, on_hello
; An input. Ours, back round the ring, stops here; the others are kept and forwarded.
; (Inputs can arrive before we play: they are kept for when we do.)
        and r0, #MAX_PLAYERS - 1
        mov r1, state
        cmp r1, #ST_PLAY
        br nz, .keep
        mov r1, seat
        cmp r0, r1
        br z, .own
.keep:  mov r1, pk_buf + 1
        mov r2, pk_buf + 2
        mov r3, pk_buf + 3
        call store_input
        movw rr8, #pk_buf
        jmp send_packet
.own:   ret

; A HELLO. Ours, back round the ring, tells us its size: every console has seen it. The
; others are noted and forwarded with one more hop.
on_hello:
        movw rr0, pk_buf + 1
        mov r2, state
        cmp r2, #ST_WAIT
        br z, .other
        movw rr2, my_id
        cmpw rr0, rr2
        br nz, .other
        mov r2, pk_buf + 3
        inc r2
        mov players, r2
        mov r2, #1
        mov own_back, r2
        mov text_dirty, r2
        ret
.other: call add_known
        mov r0, pk_buf + 3
        inc r0
        cmp r0, #MAX_HOPS
        br nc, .drop
        mov pk_buf + 3, r0
        movw rr2, #pk_buf
        call pk_sum
        mov pk_buf + 4, r0
        movw rr8, #pk_buf
        jmp send_packet
.drop:  ret

; Note id rr0 if it is new. Uses rr2, r4-r7.
add_known:
        mov r4, known_n
        movw rr2, #known_ids
        mov r5, r4
        cmp r5, #0
        br z, .add
.find:  movw rr6, @rr2
        cmpw rr6, rr0
        br z, .done
        addw rr2, #2
        dbnz r5, .find
.add:   cmp r4, #MAX_PLAYERS - 1
        br nc, .done            ; more than a ring of four
        movw @rr2, rr0
        inc r4
        mov known_n, r4
        mov r4, #1
        mov text_dirty, r4
.done:  ret

; ----------------------------------------------------------------- the pad
read_input:
        mov P1, #$FF
        mov P2, #$7F
        mov r0, P0
        com r0
        mov P2, #$FF
        mov r3, pad
        com r3
        and r3, r0
        mov pad_new, r3
        mov pad, r0
        ret

; ----------------------------------------------------------------- drawing with DMA
; As Starfall: erase what each player drew on the back page two frames ago, then draw
; every player in play. Moves rr10 and rr12.
render: movw rr10, #objects
        mov r5, #MAX_PLAYERS
.erase: call rect_ptr
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .enext
        mov r0, @rr12
        mov r1, 1(rr12)
        mov r3, 3(rr12)
        mov r8, #ERASER_LINE
        clr r9
        mov r7, #DMC_OPAQUE
        call blit
.enext: addw rr10, #OBJ_SIZE
        dbnz r5, .erase
        movw rr10, #objects
        mov r5, #MAX_PLAYERS
.draw:  call rect_ptr
        clr r2
        mov 2(rr12), r2
        mov r0, O_ON(rr10)
        cmp r0, #0
        br z, .dnext
        mov r0, O_SPR(rr10)     ; sprite s is sheet lines 8s-8s+7
        mov r8, r0
        sll r8
        sll r8
        sll r8
        clr r9
        mov r2, #SPR_W
        mov r3, #SPR_W
        mov r0, O_X(rr10)
        mov r1, O_Y(rr10)
        mov @rr12, r0
        mov 1(rr12), r1
        mov 2(rr12), r2
        mov 3(rr12), r3
        mov r7, #DMC_TRANSPARENT
        call blit
.dnext: addw rr10, #OBJ_SIZE
        dbnz r5, .draw
        ret

; rr12 = the back page's rectangle of the object at rr10. Uses r4.
rect_ptr:
        movw rr12, rr10
        addw rr12, #O_RECT0
        mov r4, back_page
        sll r4
        sll r4
        add r13, r4
        adc r12, #0
        ret

; Copy a w x h rectangle (r2, r3) from sheet line r8, sheet y r9 to the back page at
; screen x r0, y r1, with DMC r7. Uses r4.
blit:   mov DMBR, #SHEET_BANK
        mov DMY1, r8
        mov DMX1, r9
        mov r4, r2
        dec r4
        mov DMDY, r4
        mov r4, r3
        dec r4
        mov DMDX, r4
        mov DMY2, r0
        mov DMX2, r1
        mov DMPL, #PALETTE
        mov r4, back_page
        sll r4
        mov DMVP, r4
        di                      ; halt until the DMA is done, everything else masked
        mov IE0, #$80
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        mov IE1, #IE1_RUN
        mov IE0, #IE0_RUN
        ei
        ret

; ----------------------------------------------------------------- text
; Drawn by the CPU on both pages, as Starfall's. A character takes a few thousand cycles,
; so only what changes is redrawn.
clear_screen:
        movw rr0, #VRAM0
        clr r2
.c:     mov (rr0)+, r2
        cmpw rr0, #VRAM_END
        br nz, .c
        movw rr8, #RULE
        mov r2, #RULE_BITS
; Write byte r2 into all 200 columns at the row byte rr8 points to, on both pages.
fill_row:
        mov r4, #SCREEN_W
.c:     mov @rr8, r2
        mov PAGE1(rr8), r2
        addw rr8, #COLUMN
        dbnz r4, .c
        ret

clear_line1:
        movw rr8, #ROW1
        clr r2
        call fill_row
        movw rr8, #ROW1 + 1
        clr r2
        jmp fill_row

clear_line2:
        movw rr8, #ROW2
        clr r2
        call fill_row
        movw rr8, #ROW2 + 1
        clr r2
        jmp fill_row

show_title:
        movw rr12, #LINE1
        movw rr10, #s_title
        call put_string
        movw rr12, #LINE2
        movw rr10, #s_join
        jmp put_string

; While looking for the others: how many consoles we have seen, and the ring's size once
; our HELLO is back.
draw_status:
        mov r0, text_dirty
        cmp r0, #0
        br z, .done
        clr r0
        mov text_dirty, r0
        movw rr12, #LINE2
        movw rr10, #s_found
        call put_string
        mov r0, known_n
        add r0, #'1'
        call put_char
        movw rr10, #s_ring
        call put_string
        mov r0, players
        cmp r0, #0
        br nz, .size
        mov r0, #'?' - '0'
.size:  add r0, #'0'
        call put_char
        mov r0, players
        cmp r0, #MAX_PLAYERS + 1
        br c, .done
        movw rr10, #s_too_big
        jmp put_string
.done:  ret

; The HUD: Pn OF n   FRAME nnnn, then the counters. Moves rr10 and rr12.
draw_hud:
        call clear_line1
        call clear_line2
        movw rr12, #LINE1
        movw rr10, #s_p
        call put_string
        mov r0, seat
        add r0, #'1'
        call put_char
        movw rr10, #s_of
        call put_string
        mov r0, players
        add r0, #'0'
        call put_char
        movw rr10, #s_frame
        call put_string
        movw frame_at, rr12
        call draw_frame
draw_counts:
        clr r0
        mov text_dirty, r0
        movw rr12, #LINE2
        movw rr10, #s_wait
        call put_string
        movw rr0, waits
        call put_word
        movw rr10, #s_bad
        call put_string
        movw rr0, bad
        call put_word
        movw rr10, #s_desync
        call put_string
        movw rr0, desyncs
        jmp put_word

draw_frame:
        movw rr12, frame_at
        movw rr0, frame
; Draw rr0 as four hex digits at rr12. Moves rr12 and r10-r11.
put_word:
        mov r10, r1
        mov r11, r0
        call put_hex
        mov r11, r10
; Draw r11 as two hex digits at rr12. Moves rr12; keeps r10-r11.
put_hex:
        mov r0, r11
        swap r0
        call put_nibble
        mov r0, r11
put_nibble:
        and r0, #$0F
        cmp r0, #10
        br c, .digit
        add r0, #'A' - '0' - 10
.digit: add r0, #'0'
        jmp put_char

; Draw the string at rr10 (ending in 0) at rr12, handling the link between characters (a
; line of text takes most of a frame). Moves rr10 and rr12.
put_string:
        call link_poll
        mov r0, (rr10)+
        cmp r0, #0
        br z, .done
        call put_char
        br put_string
.done:  ret

; Draw character r0 (' ' to 'Z') at rr12, on both pages; rr12 moves on 6 columns.
put_char:
        sub r0, #' '
        clr r2
        mov r3, r0
        mult rr2, #7
        addw rr2, #font
        mov r4, #%10000
.col:   movw rr0, rr2
        clr r8
        clr r9
        mov r6, #7
.row:   sll r9
        rlc r8
        sll r9
        rlc r8
        mov r7, (rr0)+
        and r7, r4
        br z, .off
        or r9, #3
.off:   dbnz r6, .row
        sll r9
        rlc r8
        sll r9
        rlc r8
        call put_column
        srl r4
        br nz, .col
        clr r8
        clr r9
put_column:
        mov r0, r8
        mov r1, r9
        mov @rr12, r0
        mov 1(rr12), r1
        mov PAGE1(rr12), r0
        mov PAGE1 + 1(rr12), r1
        addw rr12, #COLUMN
        ret

; ================================================================= bank $21: data
        .bank $21
        .org $6000

s_title:   .db "RING DEMO: UP TO 4 PLAYERS", 0
s_join:    .db "PRESS A TO JOIN", 0
s_found:   .db "FOUND ", 0
s_ring:    .db "  RING ", 0
s_too_big: .db "  TOO BIG", 0
s_p:       .db "P", 0
s_of:      .db " OF ", 0
s_frame:   .db "   FRAME ", 0
s_wait:    .db "WAIT ", 0
s_bad:     .db " BAD ", 0
s_desync:  .db " DESYNC ", 0

start_x:   .db 24, 72, 120, 168 ; each player's starting x

; The font: ' ' (32) to 'Z' (90), 7 rows a glyph, 5 bits a row, bit 4 on the left
; (Starfall's).
font:
        .db %00000, %00000, %00000, %00000, %00000, %00000, %00000  ; ' '
        .db %00100, %00100, %00100, %00100, %00100, %00000, %00100  ; !
        .ds 7 * 5, 0                                                ; " # $ % &
        .db %00100, %00100, %00000, %00000, %00000, %00000, %00000  ; '
        .db %00010, %00100, %01000, %01000, %01000, %00100, %00010  ; (
        .db %01000, %00100, %00010, %00010, %00010, %00100, %01000  ; )
        .db %00000, %00100, %10101, %01110, %10101, %00100, %00000  ; *
        .db %00000, %00100, %00100, %11111, %00100, %00100, %00000  ; +
        .db %00000, %00000, %00000, %00000, %00110, %00100, %01000  ; ,
        .db %00000, %00000, %00000, %11111, %00000, %00000, %00000  ; -
        .db %00000, %00000, %00000, %00000, %00000, %01100, %01100  ; .
        .db %00001, %00010, %00010, %00100, %01000, %01000, %10000  ; /
        .db %01110, %10001, %10011, %10101, %11001, %10001, %01110  ; 0
        .db %00100, %01100, %00100, %00100, %00100, %00100, %01110  ; 1
        .db %01110, %10001, %00001, %00010, %00100, %01000, %11111  ; 2
        .db %11111, %00010, %00100, %00010, %00001, %10001, %01110  ; 3
        .db %00010, %00110, %01010, %10010, %11111, %00010, %00010  ; 4
        .db %11111, %10000, %11110, %00001, %00001, %10001, %01110  ; 5
        .db %00110, %01000, %10000, %11110, %10001, %10001, %01110  ; 6
        .db %11111, %00001, %00010, %00100, %01000, %01000, %01000  ; 7
        .db %01110, %10001, %10001, %01110, %10001, %10001, %01110  ; 8
        .db %01110, %10001, %10001, %01111, %00001, %00010, %01100  ; 9
        .db %00000, %01100, %01100, %00000, %01100, %01100, %00000  ; :
        .ds 7 * 4, 0                                                ; ; < = >
        .db %01110, %10001, %00001, %00010, %00100, %00000, %00100  ; ?
        .ds 7, 0                                                    ; @
        .db %01110, %10001, %10001, %11111, %10001, %10001, %10001  ; A
        .db %11110, %10001, %10001, %11110, %10001, %10001, %11110  ; B
        .db %01110, %10001, %10000, %10000, %10000, %10001, %01110  ; C
        .db %11100, %10010, %10001, %10001, %10001, %10010, %11100  ; D
        .db %11111, %10000, %10000, %11110, %10000, %10000, %11111  ; E
        .db %11111, %10000, %10000, %11110, %10000, %10000, %10000  ; F
        .db %01110, %10001, %10000, %10111, %10001, %10001, %01111  ; G
        .db %10001, %10001, %10001, %11111, %10001, %10001, %10001  ; H
        .db %01110, %00100, %00100, %00100, %00100, %00100, %01110  ; I
        .db %00111, %00010, %00010, %00010, %00010, %10010, %01100  ; J
        .db %10001, %10010, %10100, %11000, %10100, %10010, %10001  ; K
        .db %10000, %10000, %10000, %10000, %10000, %10000, %11111  ; L
        .db %10001, %11011, %10101, %10101, %10001, %10001, %10001  ; M
        .db %10001, %10001, %11001, %10101, %10011, %10001, %10001  ; N
        .db %01110, %10001, %10001, %10001, %10001, %10001, %01110  ; O
        .db %11110, %10001, %10001, %11110, %10000, %10000, %10000  ; P
        .db %01110, %10001, %10001, %10001, %10101, %10010, %01101  ; Q
        .db %11110, %10001, %10001, %11110, %10100, %10010, %10001  ; R
        .db %01111, %10000, %10000, %01110, %00001, %00001, %11110  ; S
        .db %11111, %00100, %00100, %00100, %00100, %00100, %00100  ; T
        .db %10001, %10001, %10001, %10001, %10001, %10001, %01110  ; U
        .db %10001, %10001, %10001, %10001, %10001, %01010, %00100  ; V
        .db %10001, %10001, %10001, %10101, %10101, %10101, %01010  ; W
        .db %10001, %10001, %01010, %00100, %01010, %10001, %10001  ; X
        .db %10001, %10001, %01010, %00100, %00100, %00100, %00100  ; Y
        .db %11111, %00001, %00010, %00100, %01000, %10000, %11111  ; Z

; ================================================================= banks $24-$25: images
; One 8x8 sprite per player, 8 sheet lines each; lines 32-63 blank, the eraser. Each `.dw`
; is the top 8 pixels of a line (a screen column), 2 bits a pixel, top first. Banks
; $22-$23 stay empty for the packer's security-check fix (docs/assembly.md).
SOLID = %1111111111111111
EDGE = %1100000000000011
X_0 = %1100000000000011         ; the cross: rows c and 7-c in column c
X_1 = %0011000000001100
X_2 = %0000110000110000
X_3 = %0000001111000000

        .bank $24
        .org $6000
sheet:
        .dw SOLID               ; lines 0-7: player 1, a solid square
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw SOLID               ; lines 8-15: player 2, an outline
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw EDGE
        .align 64, 0
        .dw SOLID
        .align 64, 0
        .dw X_0                 ; lines 16-23: player 3, a cross
        .align 64, 0
        .dw X_1
        .align 64, 0
        .dw X_2
        .align 64, 0
        .dw X_3
        .align 64, 0
        .dw X_3
        .align 64, 0
        .dw X_2
        .align 64, 0
        .dw X_1
        .align 64, 0
        .dw X_0
        .align 64, 0
        .dw X_3                 ; lines 24-31: player 4, a diamond
        .align 64, 0
        .dw X_2
        .align 64, 0
        .dw X_1
        .align 64, 0
        .dw X_0
        .align 64, 0
        .dw X_0
        .align 64, 0
        .dw X_1
        .align 64, 0
        .dw X_2
        .align 64, 0
        .dw X_3
        .align 64, 0
        .ds 64 * 32, 0          ; lines 32-63: blank, the eraser
