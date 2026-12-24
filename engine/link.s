; Link play (phase 26; docs/link.md): two consoles on a cable, in a game built with LINK.
;
; Assembled on its own at 6000 in a memory bank of its own (the link bank), which the engine
; maps at MMU3 to run it: through the farcalls of lk_boot (boot), lk_gate (the main loop,
; before each logic tick), lk_input (update, after read_input), lk_p2 (update, after the
; checks) and lk_op (op_link). From here, call only engine routines below $6000 (bank $20),
; and name no engine table. crates/gc-studio/tests/layout.rs checks it.
;
; The UART's interrupt handler (uart_irq) and lk_next are in engine.s, below $6000: the
; BIOS's stub maps the handler's bank at MMU2 only. They move bytes between the UART and
; two rings (lk_rx, lk_tx, in the link's RAM at F600, ram.s); everything else is here.
;
; Packets: a type byte, its bytes, and a checksum (the bytes before it added up, XOR
; LK_KEY). The receiver lines a packet up by its type byte and drops bytes until one comes.
;   HELLO  F0 version  program id (2)  build hash (2)  number (2)  heard  sum       (10)
;   START  F1 seed (2)  D  scene (2)  x (2)  y (2)  tick (2)  sum                   (13)
;   RESEND F2 tick  sum                                                             (3)
;   ALIVE  F4 sum                                                                   (2)
;   DATA   F5 chunk  32 bytes  sum                                                  (35)
;   ACK    F6 chunk  sum                                                            (3)
;   INPUT  E0 tick  pad  pad2  cell  hash  sum                                      (7)
;
; 1. Searching, a console sends a HELLO every LK_HELLO_EVERY ticks with a number of its own.
;    Hearing a HELLO of the same game and build, it notes it and answers at once with `heard`
;    set; a HELLO with `heard` set, from a console it has heard, links them: the lower number
;    is player 1.
; 2. Joining (lk_mode LM_COPY): both consoles' logic holds still while player 1 sends its
;    variables, flags, level, objects and inventory (the copy, COPY_LEN bytes) in DATA
;    chunks, each acknowledged by player 2; then START: the random seed, the scene playing
;    and where its player is, and its tick count. Both start that scene (player 1 on sending
;    START, player 2 on hearing it) at link tick 0.
; 3. Playing (LM_PLAY): logic tick t runs only once both consoles' inputs for t are in. Each
;    tick, a console sends its pad, pad2 and touched cell for t + LK_DELAY (INPUT), with a
;    hash of its state at the start of tick t - which the other compares with its own. A
;    tick waiting LK_RESEND_EVERY ticks asks for the input again (RESEND).
; The link is lost after LK_QUIET ticks with nothing heard, or when the other console's DTR
; (our CTS, P3.2) is high: at once while joining, and while playing once a tick has to wait
; (so a console that closes its link on the same tick as this one isn't taken for a pulled
; cable). A hash that differs is a desync: the link closes, as when lost.

LK_VERSION = 2                  ; the protocol's version, in HELLO
LK_KEY = $5A                    ; a packet's checksum: its bytes added up, XOR this
T_HELLO = $F0
T_START = $F1
T_RESEND = $F2
T_ALIVE = $F4
T_DATA = $F5
T_ACK = $F6
T_INPUT = $E0
HELLO_SIZE = 10
START_SIZE = 13
RESEND_SIZE = 3
ALIVE_SIZE = 2
LK_CHUNK = 32                   ; bytes of the copy a DATA carries
DATA_SIZE = LK_CHUNK + 3
ACK_SIZE = 3
INPUT_SIZE = 7
LK_HELLO_EVERY = 30             ; ticks between HELLOs while searching
LK_ALIVE_EVERY = 20             ; ticks between ALIVEs while joining
LK_RESEND_EVERY = 30            ; ticks before a DATA, START or ACK goes again
LK_WAIT_RESEND = 10             ; ticks a tick waits for an input before asking again
LK_QUIET = 120                  ; ticks with nothing heard that lose the link
LK_DELAY = 2                    ; ticks between reading an input and running it
LK_SLOTS = LK_NSLOT             ; ticks of input kept (a power of 2, > LK_DELAY)
LK_RATE = $07                   ; TM0D: the BIOS rate table's fastest entry, 22 kbaud
LK_TM0_ON = $80                 ; Timer0 on, selection 0
URTC_OFF = $04                  ; 8 data bits, no parity, one stop bit; both directions off
URTC_ON = $1C                   ; the same, transmit and receive on
P3_LINES = $03                  ; P3.0 (DTR, "here") and P3.1 (RTS)
P3C_LINES = $02                 ; P3C: P3.0-1 are outputs
P3_CTS = 2                      ; the other console's DTR
UART_VECTOR = $0100
UART_BANK = $A5
LM_HAND = 0                     ; lk_mode: the handshake
LM_COPY = 1                     ;   joining
LM_PLAY = 2                     ;   playing in lockstep
LK_P2 = actors + LK_P2_SLOT * ACTOR_SIZE ; player 2's actor
LK_P2_SHADES = $F8              ; its pen map: a shade darker than player 1 (pens 1-3 to 2, 3, 3)
; The copy: the level, variables and flags; and the room, the objects and what is carried.
COPY_A = cur_level
COPY_A_LEN = flags + MAX_FLAGS / 8 - cur_level
COPY_B = cur_room
COPY_LEN = COPY_A_LEN + inv_list + INV_MAX - cur_room
LK_CHUNKS = (COPY_LEN + LK_CHUNK - 1) / LK_CHUNK

; At boot, from engine.s: the link closed, its RAM cleared (F600 is battery RAM: whatever
; was left there), and IE0 as it runs without it.
lk_boot:
        movw rr0, #lk_ram
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #lk_end
        br nz, .clr
        mov r0, #IE0_RUN
        mov lk_ie0, r0
        ret

; LINK's operands at rr12 (op_link, engine.s): a byte, which, then
;   0 (open): the scene to go to if the link is lost (word, 0: none). Opens the link and
;     starts searching; an open link is left as it is.
;   1 (wait): carry set until playing in lockstep (op_link runs it again next tick: rr12 is
;     put back to the op), or not linked (B gave up, or it was lost: then the lost scene).
;   2 (close): closes the link, and goes back to one player.
;   3 (who): rr0 = 1 or 2, the player whose action started this script; r3 = 3 (op_link
;     pushes it).
;   4, 5 (turn): this script is player 1's (4) or player 2's (5) from now: its text boxes,
;     choices, menus, entries and button waits take that player's buttons.
; Keeps rr14 (the thread).
lk_op:  mov r3, (rr12)+
        cmp r3, #1
        br z, .wait
        br c, .open
        cmp r3, #3
        br z, .who
        br nc, .turn
        call lk_close
        clrc
        ret
.turn:  call lk_thread_bit      ; r2
        mov r0, lk_thr2
        or r0, r2
        cmp r3, #5
        br z, .set
        xor r0, r2
.set:   mov lk_thr2, r0
        clrc
        ret
.who:   call lk_thread_bit      ; r2
        clr r0
        mov r1, #1
        mov r4, lk_thr2
        and r4, r2
        br z, .one
        inc r1
.one:   clrc
        ret
.wait:  mov r0, lk_state
        cmp r0, #LK_OFF
        br z, .done
        cmp r0, #LK_LOST        ; (and LK_DESYNC)
        br nc, .lost
        cmp r0, #LK_ON
        br nz, .again
        mov r0, lk_mode
        cmp r0, #LM_PLAY
        br z, .done
.again: subw rr12, #2           ; this op again next tick
        setc
        ret
.lost:  call lk_go_lost
.done:  clrc
        ret
.open:  mov r0, (rr12)+         ; the scene if lost
        mov r1, (rr12)+
        movw lk_lost, rr0
        mov r0, lk_state
        cmp r0, #LK_ON
        br z, .done
        call lk_open
        clrc
        ret

; r2 = the bit of the thread at rr14 (thread n: bit n). Uses rr0.
lk_thread_bit:
        movw rr0, rr14
        subw rr0, #threads
        mov r2, #1
.n:     cmpw rr0, #0
        br z, .done
        subw rr0, #THREAD_SIZE
        sll r2
        br .n
.done:  ret

; Open the link: its RAM cleared, a sample playing stops (Timer0 is the UART's now), the
; UART on at LK_RATE with its handler, our DTR and RTS low, and the search begins at once.
lk_open:
        di
        movw rr0, #lk_clr
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #lk_end
        br nz, .clr
        clr r0
        mov smp_state, r0       ; a sample playing stops: the music has the chip again
        mov SGDA, r0
        mov SGC, r0
        mov URTC, #URTC_OFF     ; both directions off while the rate changes
        mov TM0D, #LK_RATE      ; Timer0 is the baud clock
        mov TM0C, #LK_TM0_ON
        mov r0, #IE0_LINK       ; the UART's interrupt, not Timer0's
        mov lk_ie0, r0
        mov IE0, r0
        movw rr0, #uart_irq
        movw UART_VECTOR, rr0
        mov UART_BANK, #bank(uart_irq)
        bclr IR0, #3
        mov URTC, #URTC_ON
        and P3, #~P3_LINES      ; here, and ready
        or P3C, #P3C_LINES
        ei
        movw rr0, tick_count    ; our number: the tick we began (never 0)
        or r0, #$80
        movw lk_num, rr0
        mov r0, #LK_SEARCH
        mov lk_state, r0
        ret

; Close the link: the state goes to LK_OFF.
lk_close:
        call lk_close_hw
        clr r0
        mov lk_state, r0
        ret

; The UART and Timer0 off, our lines back to inputs (they read high, as with no cable), and
; the samples' interrupt back.
lk_close_hw:
        di
        mov URTC, #URTC_OFF
        mov TM0C, #0
        or P3, #P3_LINES
        and P3C, #~P3C_LINES
        bclr IR0, #3
        bclr IR0, #6            ; (Timer0 requested all along, unheeded)
        mov r0, #IE0_RUN
        mov lk_ie0, r0
        mov IE0, r0
        clr r0
        mov lk_mode, r0
        ei
        ret

; If the transmitter is idle, start it on the transmit ring (once it is going, each byte's
; interrupt sends the next).
lk_kick:
        di
        bbc URTS, #1, .busy
        call lk_next
.busy:  ei
        ret

; The link is a desync, or lost: closed, the state LK_DESYNC or LK_LOST, then the scene for
; that, if there is one.
lk_desync:
        movw rr0, lk_desyncs
        incw rr0
        movw lk_desyncs, rr0
        mov r0, #LK_DESYNC
        br lk_end_link
lk_lost_now:
        mov r0, #LK_LOST
lk_end_link:
        push r0
        call lk_close_hw
        pop r0
        mov lk_state, r0
        ; (on into lk_go_lost)
; If there is a scene to go to when the link is lost, go there next, the player where they
; are (as scene.change with no x and y), and forget it.
lk_go_lost:
        movw rr0, lk_lost
        cmpw rr0, #0
        br z, .none
        movw next_scene, rr0
        mov r0, actors + A_XH
        mov r1, actors + A_X
        movw next_x, rr0
        mov r0, actors + A_YH
        mov r1, actors + A_Y
        movw next_y, rr0
        mov r0, #$FF
        mov next_dir, r0
        clr r0
        mov r1, r0
        movw lk_lost, rr0
.none:  ret

; ---------------------------------------------------------------- the gate
; Before each logic tick, from the main loop: what has arrived, the search, joining, and
; whether this tick can run. Carry set: not now (the main loop keeps the tick due, and
; starts next_scene if one is set: joining's start, or the lost scene). Uses r0-r9; keeps
; r6 and rr10-rr14.
lk_gate:
        mov r0, lk_state
        cmp r0, #LK_SEARCH
        br c, .run              ; LK_OFF
        cmp r0, #LK_LOST
        br nc, .run             ; lost: closed
        push r6
        call lk_poll
        call lk_step
        pop r6
        push PS1                ; (lk_kick's ei keeps the flags; keep the carry anyway)
        call lk_kick
        pop PS1
        ret
.run:   clrc
        ret

; The gate's work, once the packets are in: carry set if this tick waits.
lk_step:
        mov r0, lk_state
        cmp r0, #LK_ON
        br z, .linked
        cmp r0, #LK_LOST        ; lost by a packet
        br nc, .hold
        mov r0, pad2_new        ; searching: B gives up
        bbc r0, #PAD2_B, .hello
        call lk_lost_now
.hold:  setc
        ret
.hello: call lk_timer_out       ; Z: time for a HELLO
        br nz, .go
        mov r0, #LK_HELLO_EVERY
        mov lk_timer, r0
        call lk_hello
.go:    clrc
        ret
.linked:
        mov r0, lk_quiet
        inc r0
        cmp r0, #LK_QUIET
        br z, .lose
        mov lk_quiet, r0
        mov r0, lk_mode
        cmp r0, #LM_PLAY
        br nz, .join
        mov r0, lk_fresh        ; START: its scene starts before tick 0
        cmp r0, #0
        br z, lk_play_gate
        clr r0
        mov lk_fresh, r0
        setc
        ret
.join:  mov r0, P3              ; joining: the other console's DTR high loses it at once
        bbs r0, #P3_CTS, .lose
        call lk_copy_step
        setc                    ; the logic holds still while joining
        ret
.lose:  call lk_lost_now
        setc
        ret

; Z set if lk_timer has run out; otherwise it counts down. Uses r0.
lk_timer_out:
        mov r0, lk_timer
        cmp r0, #0
        br z, .out
        dec r0
        mov lk_timer, r0
        cmp r0, #$FF            ; (Z clear)
.out:   ret

; Playing: carry clear if both inputs for tick lk_t are in. Otherwise the tick waits: the
; other console's DTR high now loses the link; every LK_WAIT_RESEND ticks of waiting asks
; for the input again.
lk_play_gate:
        mov r5, lk_t + 1        ; the tick's low byte, and its slot
        clr r6
        mov r7, r5
        and r7, #LK_SLOTS - 1
        mov r0, lk_otag(rr6)
        cmp r0, r5
        br nz, .wait
        mov r0, lk_ftag(rr6)
        cmp r0, r5
        br nz, .wait
        clr r0
        mov lk_wrun, r0
        clrc
        ret
.wait:  mov r0, P3
        bbs r0, #P3_CTS, .lose
        movw rr0, lk_waits
        incw rr0
        movw lk_waits, rr0
        mov r0, lk_wrun
        inc r0
        cmp r0, #LK_WAIT_RESEND
        br nz, .count
        movw rr0, lk_resends
        incw rr0
        movw lk_resends, rr0
        movw rr8, #lk_out
        mov r0, #T_RESEND
        mov (rr8)+, r0
        mov (rr8)+, r5
        mov r6, #RESEND_SIZE
        call lk_send
        clr r0
.count: mov lk_wrun, r0
        setc
        ret
.lose:  call lk_lost_now
        setc
        ret

; Joining, each tick: an ALIVE every LK_ALIVE_EVERY ticks, and player 1 sends the next DATA
; (or START, once every chunk is acknowledged) every LK_RESEND_EVERY ticks until it hears
; back; player 2 acknowledges its last chunk again as often, so a lost ACK or START is sent
; again.
lk_copy_step:
        call lk_timer_out
        br nz, .copy
        mov r0, #LK_ALIVE_EVERY
        mov lk_timer, r0
        call lk_alive
.copy:  mov r0, lk_ctimer
        cmp r0, #0
        br z, .send
        dec r0
        mov lk_ctimer, r0
        ret
.send:  mov r0, #LK_RESEND_EVERY
        mov lk_ctimer, r0
        mov r0, lk_chunk
        mov r1, lk_seat
        cmp r1, #0
        br nz, .p2
        cmp r0, #LK_CHUNKS
        jmp z, lk_send_start
        jmp lk_send_chunk
.p2:    cmp r0, #0
        br z, .none
        dec r0
        jmp lk_send_ack
.none:  ret

; ---------------------------------------------------------------- packets out
lk_alive:
        mov r0, #T_ALIVE
        mov lk_out, r0
        mov r6, #ALIVE_SIZE
        br lk_send

; Queue a HELLO: `heard` set once we have heard the other console.
lk_hello:
        movw rr2, #lk_out
        mov r0, #T_HELLO
        mov (rr2)+, r0
        mov r0, #LK_VERSION
        mov (rr2)+, r0
        mov r0, #LK_PID >> 8
        mov (rr2)+, r0
        mov r0, #LK_PID & $FF
        mov (rr2)+, r0
        mov r0, #LK_HASH >> 8
        mov (rr2)+, r0
        mov r0, #LK_HASH & $FF
        mov (rr2)+, r0
        mov r0, lk_num
        mov (rr2)+, r0
        mov r0, lk_num + 1
        mov (rr2)+, r0
        mov r0, lk_heard
        mov (rr2)+, r0
        mov r6, #HELLO_SIZE
        ; (on into lk_send)
; Queue the r6-byte packet at lk_out, its checksum added. A packet that doesn't fit in the
; transmit ring is dropped whole (counted in lk_over; a lost one is asked for again).
lk_send:
        movw rr2, #lk_out
        mov r4, r6
        dec r4
        call lk_sum             ; r0
        mov @rr2, r0            ; (rr2: just after the r4 bytes)
        mov r0, lk_txt          ; the room left
        mov r1, lk_txh
        sub r0, r1
        dec r0
        and r0, #LK_BUF - 1
        cmp r0, r6
        br nc, .fits
        movw rr0, lk_over
        incw rr0
        movw lk_over, rr0
        ret
.fits:  movw rr8, #lk_out
.b:     mov r0, (rr8)+
        mov r1, lk_txh
        movw rr2, #lk_tx
        add r3, r1
        adc r2, #0
        mov @rr2, r0
        inc r1
        and r1, #LK_BUF - 1
        mov lk_txh, r1
        dbnz r6, .b
        ret

; r0 = the checksum of the r4 bytes at rr2; rr2 ends just after them. Uses r1.
lk_sum: clr r0
.s:     mov r1, (rr2)+
        add r0, r1
        dbnz r4, .s
        xor r0, #LK_KEY
        ret

; rr4 = the address of byte rr4 of the copy.
lk_addr:
        cmpw rr4, #COPY_A_LEN
        br nc, .b
        addw rr4, #COPY_A
        ret
.b:     addw rr4, #COPY_B - COPY_A_LEN
        ret

; Player 1: DATA, chunk r0 of the copy.
lk_send_chunk:
        movw rr8, #lk_out
        mov r1, #T_DATA
        mov (rr8)+, r1
        mov (rr8)+, r0
        clr r2                  ; rr2 = its first byte's place in the copy
        mov r3, r0
        mult rr2, #LK_CHUNK
        mov r7, #LK_CHUNK
.b:     movw rr4, rr2
        call lk_addr
        mov r1, @rr4
        mov (rr8)+, r1
        incw rr2
        dbnz r7, .b
        mov r6, #DATA_SIZE
        jmp lk_send

; Player 2: ACK, chunk r0.
lk_send_ack:
        movw rr8, #lk_out
        mov r1, #T_ACK
        mov (rr8)+, r1
        mov (rr8)+, r0
        mov r6, #ACK_SIZE
        jmp lk_send

; Player 1, every chunk acknowledged: START, and (the first time) begin.
lk_send_start:
        movw rr8, #lk_out
        mov r0, #T_START
        mov (rr8)+, r0
        movw rr0, lk_num        ; the seed: both numbers XORed
        movw rr2, lk_peer
        xor r0, r2
        xor r1, r3
        mov (rr8)+, r0
        mov (rr8)+, r1
        mov r0, #LK_DELAY
        mov (rr8)+, r0
        movw rr0, cur_scene
        mov (rr8)+, r0
        mov (rr8)+, r1
        mov r0, actors + A_XH
        mov (rr8)+, r0
        mov r0, actors + A_X
        mov (rr8)+, r0
        mov r0, actors + A_YH
        mov (rr8)+, r0
        mov r0, actors + A_Y
        mov (rr8)+, r0
        movw rr0, tick_count
        mov (rr8)+, r0
        mov (rr8)+, r1
        mov r6, #START_SIZE
        call lk_send
        mov r0, lk_mode
        cmp r0, #LM_PLAY
        br z, .done
        movw rr8, #lk_out
        jmp lk_begin
.done:  ret

; Begin playing from the START at rr8: the seed, the tick count and the scene to start (both
; consoles start it before their first tick in lockstep, link tick 0).
lk_begin:
        movw rr0, 1(rr8)
        movw rng, rr0
        movw rr0, 4(rr8)
        movw next_scene, rr0
        movw rr0, 6(rr8)
        movw next_x, rr0
        movw rr0, 8(rr8)
        movw next_y, rr0
        mov r0, #$FF
        mov next_dir, r0
        movw rr0, 10(rr8)
        movw tick_count, rr0
        clr r0
        mov r1, r0
        movw lk_t, rr0
        mov lk_wrun, r0
        mov r0, #LM_PLAY
        mov lk_mode, r0
        mov lk_fresh, r0
        ret

; Linked: joining begins. The input slots for ticks 0 to LK_DELAY - 1 are there already, with
; no buttons, on both consoles; the rest wait for their ticks.
lk_linked:
        mov r0, #LM_COPY
        mov lk_mode, r0
        clr r0
        mov lk_chunk, r0
        mov lk_ctimer, r0
        mov r0, #LK_ALIVE_EVERY
        mov lk_timer, r0
        clr r6
        clr r7
.s:     mov r0, #$FF            ; (no tick's tag: tick 255 comes long after these are
        cmp r7, #LK_DELAY       ;   written over)
        br nc, .tag
        mov r0, r7
.tag:   mov lk_otag(rr6), r0
        mov lk_ftag(rr6), r0
        clr r0
        mov lk_opad(rr6), r0
        mov lk_opad2(rr6), r0
        mov lk_ocell(rr6), r0
        mov lk_fpad(rr6), r0
        mov lk_fpad2(rr6), r0
        mov lk_fcell(rr6), r0
        inc r7
        cmp r7, #LK_SLOTS
        br nz, .s
        ret

; ---------------------------------------------------------------- packets in
; Take every byte the handler has put in the receive ring, and act on whole packets.
lk_poll:
        mov r1, lk_rxt
        mov r2, lk_rxh
        cmp r1, r2
        br z, .done
        movw rr4, #lk_rx
        add r5, r1
        adc r4, #0
        mov r0, @rr4
        inc r1
        and r1, #LK_BUF - 1
        mov lk_rxt, r1
        call lk_byte
        br lk_poll
.done:  ret

; Add byte r0 to the packet being received. A packet starts with a type byte; one whose
; checksum is wrong is counted (lk_bad), and the search for the next starts at its second
; byte.
lk_byte:
        mov r1, lk_pkn
        cmp r1, #0
        br nz, .add
        call lk_size            ; not a type byte: dropped
        br nz, .done
.add:   movw rr2, #lk_pk
        add r3, r1
        adc r2, #0
        mov @rr2, r0
        inc r1
        mov lk_pkn, r1
        mov r0, lk_pk
        call lk_size            ; r6: the packet's size
        cmp r1, r6
        br nz, .done
        movw rr2, #lk_pk
        mov r4, r6
        dec r4
        call lk_sum
        mov r1, @rr2
        cmp r0, r1
        jmp z, lk_packet
        movw rr0, lk_bad
        incw rr0
        movw lk_bad, rr0
        jmp lk_resync
.done:  ret

; r0 a packet's type byte: Z set and r6 its size; Z clear if it isn't one. Uses r7, rr8.
lk_size:
        movw rr8, #sizes
.n:     cmp r0, 1(rr8)          ; (a table: size, type; ends in 0)
        br z, .yes
        mov r7, @rr8
        cmp r7, #0
        br z, .no
        addw rr8, #2
        br .n
.yes:   mov r6, @rr8
        cmp r0, r0              ; Z
        ret
.no:    cmp r7, #1              ; Z clear
        ret
; Each packet's size, then its type byte.
sizes:  .db HELLO_SIZE, T_HELLO, START_SIZE, T_START, RESEND_SIZE, T_RESEND
        .db ALIVE_SIZE, T_ALIVE, DATA_SIZE, T_DATA, ACK_SIZE, T_ACK, INPUT_SIZE, T_INPUT, 0, 0

; Drop the packet's first byte, and more until it starts with a type byte.
lk_resync:
        mov r1, lk_pkn
        dec r1
        mov lk_pkn, r1
        br z, .done
        movw rr2, #lk_pk
        mov r4, r1
.shift: mov r0, 1(rr2)
        mov (rr2)+, r0
        dbnz r4, .shift
        mov r0, lk_pk
        call lk_size
        br nz, lk_resync
.done:  ret

; A whole packet at lk_pk.
lk_packet:
        clr r0
        mov lk_pkn, r0
        mov lk_quiet, r0        ; something was heard
        mov r0, lk_pk
        cmp r0, #T_HELLO
        jmp z, lk_on_hello
        mov r1, lk_state        ; the rest only once linked
        cmp r1, #LK_ON
        br nz, .done
        cmp r0, #T_INPUT
        br z, .input
        cmp r0, #T_RESEND
        br z, .resend
        cmp r0, #T_DATA
        jmp z, lk_on_data
        cmp r0, #T_ACK
        jmp z, lk_on_ack
        cmp r0, #T_START
        br z, .start
.done:  ret                     ; ALIVE: heard is all it says
.input: mov r5, lk_pk + 1       ; its tick, and its slot
        clr r6
        mov r7, r5
        and r7, #LK_SLOTS - 1
        mov lk_ftag(rr6), r5
        mov r0, lk_pk + 2
        mov lk_fpad(rr6), r0
        mov r0, lk_pk + 3
        mov lk_fpad2(rr6), r0
        mov r0, lk_pk + 4
        mov lk_fcell(rr6), r0
        mov r0, lk_pk + 5
        mov lk_fhash(rr6), r0
        ret
.resend:                        ; the other console asks for our input for a tick again:
        mov r5, lk_pk + 1       ;   it goes again, with those after it we have
        mov r4, #LK_DELAY + 1
.again: clr r6
        mov r7, r5
        and r7, #LK_SLOTS - 1
        mov r0, lk_otag(rr6)
        cmp r0, r5
        br nz, .done            ; not one we have (yet)
        push r4
        push r5
        call lk_send_input
        pop r5
        pop r4
        inc r5
        dbnz r4, .again
        ret
.start: mov r0, lk_mode         ; player 2, with every chunk: begin
        cmp r0, #LM_COPY
        br nz, .done
        mov r0, lk_seat
        cmp r0, #0
        br z, .done
        mov r0, lk_chunk
        cmp r0, #LK_CHUNKS
        br nz, .done
        movw rr8, #lk_pk
        jmp lk_begin

; DATA: player 2 takes the next chunk into its copy and acknowledges it; one it has already
; is acknowledged again.
lk_on_data:
        mov r0, lk_seat
        cmp r0, #0
        br z, .done
        mov r0, lk_pk + 1
        mov r1, lk_chunk
        cmp r0, r1
        br z, .take
        br c, .ack              ; an earlier one: our ACK was lost
.done:  ret
.take:  clr r2                  ; rr2 = its first byte's place in the copy
        mov r3, r0
        mult rr2, #LK_CHUNK
        movw rr8, #lk_pk + 2
        mov r7, #LK_CHUNK
.b:     cmpw rr2, #COPY_LEN
        br nc, .end
        movw rr4, rr2
        call lk_addr
        mov r1, (rr8)+
        mov @rr4, r1
        incw rr2
        dbnz r7, .b
.end:   mov r0, lk_chunk
        inc r0
        mov lk_chunk, r0
        mov r0, lk_pk + 1
.ack:   jmp lk_send_ack

; ACK: player 1 sends the next chunk at once, or START after the last. The last chunk's ACK
; again, while playing, means START was lost: it goes again.
lk_on_ack:
        mov r0, lk_seat
        cmp r0, #0
        br nz, .done
        mov r0, lk_pk + 1
        mov r1, lk_chunk
        cmp r0, r1
        br z, .next
        mov r1, lk_mode
        cmp r1, #LM_PLAY
        br nz, .done
        cmp r0, #LK_CHUNKS - 1
        jmp z, lk_send_start
.done:  ret
.next:  inc r0
        mov lk_chunk, r0
        mov r1, #LK_RESEND_EVERY
        mov lk_ctimer, r1
        cmp r0, #LK_CHUNKS
        jmp z, lk_send_start
        jmp lk_send_chunk

; A HELLO.
lk_on_hello:
        mov r0, lk_state        ; a game other than this one, or another build of it
        cmp r0, #LK_ON
        jmp z, .on
        mov r0, lk_pk + 1
        cmp r0, #LK_VERSION
        br nz, .other
        movw rr0, lk_pk + 2
        cmpw rr0, #LK_PID
        br nz, .other
        movw rr0, lk_pk + 4
        cmpw rr0, #LK_HASH
        br z, .same
        mov r0, #LK_BUILD
        mov lk_state, r0
        ret
.other: mov r0, #LK_OTHER
        mov lk_state, r0
        ret
.same:  movw rr0, lk_pk + 6     ; its number
        movw rr2, lk_num
        cmpw rr0, rr2
        br nz, .differ
        movw rr0, tick_count    ; the same as ours: ours moves on (theirs will too, unless it
        addw rr2, rr0           ;   is a twin started on the same tick)
        or r2, #$80
        movw lk_num, rr2
        ret
.differ:
        movw lk_peer, rr0
        mov r0, #LK_SEARCH      ; (from LK_OTHER or LK_BUILD: a console of ours answered)
        mov lk_state, r0
        mov r0, lk_heard
        cmp r0, #0
        br nz, .heard
        mov r0, #1              ; heard: say so at once
        mov lk_heard, r0
        call lk_hello
.heard: mov r0, lk_pk + 8       ; it has heard us too: linked
        cmp r0, #0
        br z, .wait
        mov r0, #LK_ON
        mov lk_state, r0
        clr r0                  ; the lower number is player 1
        movw rr2, lk_num
        movw rr4, lk_peer
        cmpw rr2, rr4
        br c, .seat
        inc r0
.seat:  mov lk_seat, r0
        call lk_hello           ; so it hears that we heard it (if it hasn't yet)
        jmp lk_linked
.wait:  ret
.on:    mov r0, lk_pk + 8       ; linked, a HELLO that hasn't heard us: it started again
        cmp r0, #0
        br nz, .wait
        jmp lk_lost_now

; ---------------------------------------------------------------- playing
; From update, after read_input, while playing: our input (as read_input left it) goes out
; for tick lk_t + LK_DELAY; the state's hash is compared with the other console's; and the
; engine's input becomes player 1's for this tick, player 2's kept for lk_p2 - or, while a
; text box, choice, menu, number or password of a script of player 2's is open, player 2's.
lk_input:
        push r6                 ; (the main loop's count of ticks)
        call .in
        pop r6
        ret
.in:    mov r0, lk_state
        cmp r0, #LK_ON
        br nz, .no
        mov r0, lk_mode
        cmp r0, #LM_PLAY
        br z, .go
.no:    ret
.go:    call lk_hash            ; r0: the state at the start of this tick
        mov r5, lk_t + 1
        clr r6
        mov r7, r5
        and r7, #LK_SLOTS - 1
        mov lk_ohash(rr6), r0
        mov r1, lk_t            ; from tick LK_DELAY, the other's hash came with this tick's
        cmp r1, #0              ;   input: its state at the start of tick lk_t - LK_DELAY
        br nz, .check
        cmp r5, #LK_DELAY
        br c, .own
.check: mov r0, lk_fhash(rr6)
        mov r7, r5
        sub r7, #LK_DELAY
        and r7, #LK_SLOTS - 1
        mov r1, lk_ohash(rr6)
        cmp r0, r1
        jmp nz, lk_desync
.own:   mov r5, lk_t + 1        ; our input for lk_t + LK_DELAY
        mov r1, r5
        add r5, #LK_DELAY
        mov r7, r5
        and r7, #LK_SLOTS - 1
        mov lk_otag(rr6), r5
        mov r0, pad
        mov lk_opad(rr6), r0
        mov r0, pad2
        and r0, #~(1 << PAD2_UP) & $FF
        mov lk_opad2(rr6), r0
        mov r0, touch_col
        swap r0
        mov r2, touch_row
        or r0, r2
        mov r2, pad2            ; not touching: the cell we last sent (touch_col is player
        bbs r2, #PAD2_TAP, .cell ;  1's or player 2's by now), for a let-go
        push r7
        dec r7
        and r7, #LK_SLOTS - 1
        mov r0, lk_ocell(rr6)
        pop r7
.cell:  mov lk_ocell(rr6), r0
        clr r2                  ; with our hash at the start of this tick
        mov r3, r1
        and r3, #LK_SLOTS - 1
        mov r0, lk_ohash(rr2)
        mov lk_osh(rr6), r0
        call lk_send_input
        call lk_kick
        ; This tick's inputs: ours and the other's, player 1's first.
        mov r5, lk_t + 1
        clr r6
        mov r7, r5
        and r7, #LK_SLOTS - 1
        movw rr8, #lk_p2in      ; player 1's into the engine's, by way of lk_p2in (the
        movw rr2, #lk_prev1     ;   engine's touched cell isn't beside its pad)
        mov r0, lk_seat
        cmp r0, #0
        br nz, .p1far
        call lk_own_in
        br .p2
.p1far: call lk_far_in
.p2:    call lk_xinput
        movw rr8, #lk_p2in      ; player 2's into lk_p2in
        movw rr2, #lk_prev2
        mov r0, lk_seat
        cmp r0, #0
        br z, .p2far
        call lk_own_in
        br .ui
.p2far: call lk_far_in
.ui:    call lk_ui_owner        ; Z: a script of player 2's has a text box or the like open
        br nz, .next
        call lk_xinput          ; then its buttons are the engine's
.next:  movw rr0, lk_t
        incw rr0
        movw lk_t, rr0
        ret

; Queue INPUT for tick r5 (slot rr6) from our slot.
lk_send_input:
        movw rr8, #lk_out
        mov r0, #T_INPUT
        mov (rr8)+, r0
        mov (rr8)+, r5
        mov r0, lk_opad(rr6)
        mov (rr8)+, r0
        mov r0, lk_opad2(rr6)
        mov (rr8)+, r0
        mov r0, lk_ocell(rr6)
        mov (rr8)+, r0
        mov r0, lk_osh(rr6)
        mov (rr8)+, r0
        mov r6, #INPUT_SIZE
        jmp lk_send

; A player's input for this tick, from our slot (lk_own_in) or the other's (lk_far_in) at
; rr6, into the six bytes at rr8, in lk_p2in's order (pad, pad2, pad_new, pad2_new, the
; touched column and row), with what was new since the tick before (that player's pad and
; pad2 held then, at rr2, kept).
lk_own_in:
        mov r0, lk_opad(rr6)
        mov r1, lk_opad2(rr6)
        mov r4, lk_ocell(rr6)
        br lk_in
lk_far_in:
        mov r0, lk_fpad(rr6)
        mov r1, lk_fpad2(rr6)
        mov r4, lk_fcell(rr6)
lk_in:  push r7
        mov (rr8)+, r0          ; pad, pad2
        mov (rr8)+, r1
        mov r5, @rr2            ; pad_new: pressed since the tick before
        com r5
        and r5, r0
        mov (rr8)+, r5
        mov r5, 1(rr2)          ; pad2_new, and PAD2_UP: the stylus let go
        mov r7, r5
        com r5
        and r5, r1
        bbc r7, #PAD2_TAP, .held
        bbs r1, #PAD2_TAP, .held
        or r5, #1 << PAD2_UP
.held:  mov (rr8)+, r5
        mov @rr2, r0
        mov 1(rr2), r1
        mov r0, r4              ; the cell: column, row
        swap r0
        and r0, #$0F
        mov (rr8)+, r0
        and r4, #$0F
        mov (rr8)+, r4
        pop r7
        ret

; Swap the engine's input (pad to pad2_new; touch_col, touch_row) with lk_p2in. Uses r0-r6;
; r6 = 0 after.
lk_xinput:
        movw rr2, #pad
        movw rr4, #lk_p2in
        mov r6, #4
        call lk_xchg
        movw rr2, #touch_col
        movw rr4, #lk_p2in + 4
        mov r6, #2
        ; (on into lk_xchg)
; Swap r6 bytes at rr2 with r6 at rr4. Uses r0, r1.
lk_xchg:
        mov r0, @rr2
        mov r1, @rr4
        mov (rr2)+, r1
        mov (rr4)+, r0
        dbnz r6, lk_xchg
        ret

; r0 = a hash of the state: the random number, the tick count, both players' positions,
; and a fortieth of the variables and flags (which, by lk_t: every 16 ticks, all of them).
lk_hash:
        clr r0
        movw rr2, #rng
        mov r6, #2
        call .add
        movw rr2, #tick_count
        mov r6, #2
        call .add
        movw rr2, #actors + A_X
        mov r6, #4
        call .add
        movw rr2, #LK_P2 + A_X
        mov r6, #4
        call .add
        clr r2
        mov r3, lk_t + 1
        and r3, #15
        mult rr2, #40
        addw rr2, #vars
        mov r6, #40
.add:   rl r0
        mov r1, (rr2)+
        add r0, r1
        dbnz r6, .add
        ret

; Z set if a thread of player 2's is waiting on a button, a text box, choice, password,
; number or menu. Uses r0-r4, rr8.
lk_ui_owner:
        movw rr8, #threads
        mov r2, lk_thr2
        mov r4, #MAX_THREADS
.t:     srl r2
        br nc, .next
        mov r0, T_STATE(rr8)
        cmp r0, #TS_BUTTON
        br c, .next
        cmp r0, #TS_NUMBER + 1
        br c, .yes
        cmp r0, #TS_MENU
        br z, .yes
.next:  addw rr8, #THREAD_SIZE
        dbnz r4, .t
        cmp r4, #1              ; Z clear
        ret
.yes:   cmp r0, r0
        ret

; r0 = bit n set if thread n is free. Uses r1, r4, r5, rr8.
lk_free:
        movw rr8, #threads
        clr r0
        mov r1, #1
        mov r4, #MAX_THREADS
.t:     mov r5, T_STATE(rr8)
        cmp r5, #TS_FREE
        br nz, .busy
        or r0, r1
.busy:  sll r1
        addw rr8, #THREAD_SIZE
        dbnz r4, .t
        ret

; From update, after the actors' moves and the checks, while playing: player 2's turn. Its
; actor (LK_P2_SLOT) comes into the scene beside player 1's when a scene with a player
; starts, a shade darker. lk_p2_in swaps it into slot 0 with its buttons, its trigger bits
; and its fraction of a pixel (carry set, r0 = 1; clear: not playing); the engine then
; moves it as the player and checks the triggers, talking, tapping and buttons for it
; (lk_pass, engine.s, with its own bank mapped: the tables are there); lk_p2_out swaps it
; back, and marks the scripts that started meanwhile as player 2's (lk_thr2). In a scene
; with no player (or a shmup's), only the buttons are swapped (r0 = 0): the touch regions
; and button scripts are checked for player 2.
; Threads that have ended are forgotten. Both keep r6 (the main loop's count of ticks).
lk_p2_in:
        push r6
        mov r0, lk_state
        cmp r0, #LK_ON
        br nz, .no
        mov r0, lk_mode
        cmp r0, #LM_PLAY
        br nz, .no
        clr r0                  ; lk_p2mode: no actor (its buttons and taps only)
        mov r1, actors + A_FLAGS
        and r1, #F_ACTIVE | F_PLAYER | F_SHMUP
        cmp r1, #F_ACTIVE | F_PLAYER
        br nz, .mode            ; no player in this scene (or a shmup's: one player)
        mov r0, LK_P2 + A_FLAGS
        bbs r0, #0, .there
        call lk_spawn
.there: mov r0, #1              ; its actor too
.mode:  mov lk_p2mode, r0
        call lk_free
        mov lk_tfree, r0
        call lk_swap
        mov r0, lk_p2mode
        pop r6
        setc
        ret
.no:    call lk_forget
        pop r6
        clrc
        ret

lk_p2_out:
        push r6
        call lk_swap
        call lk_free            ; started meanwhile: free before, not now
        mov r1, lk_tfree
        com r0
        and r0, r1
        mov r1, lk_thr2
        or r0, r1
        mov lk_thr2, r0
        call lk_forget
        pop r6
        ret

; Forget player 2's threads that have ended.
lk_forget:
        call lk_free
        com r0
        mov r1, lk_thr2
        and r0, r1
        mov lk_thr2, r0
        ret

; Player 2's actor and player 1's change places (slot 0 is the player to the engine), and so
; do their buttons, their trigger bits and their fractions of a pixel. Slot 0 is the player
; while it's there (F_PLAYER); player 2's own record never is.
lk_swap:
        call lk_xinput
        mov r0, lk_p2mode
        cmp r0, #0
        br z, .done
        movw rr2, #actors
        movw rr4, #LK_P2
        mov r6, #ACTOR_SIZE
        call lk_xchg
        movw rr2, #actors + A_EXT
        movw rr4, #LK_P2 + A_EXT
        mov r6, #ACTOR_SIZE
        call lk_xchg
        movw rr2, #trig_in
        movw rr4, #lk_trig2
        mov r6, #2
        call lk_xchg
        movw rr2, #speed_acc
        movw rr4, #lk_acc2
        mov r6, #1
        call lk_xchg
        mov r0, actors + A_FLAGS
        xor r0, #F_PLAYER
        mov actors + A_FLAGS, r0
        mov r0, LK_P2 + A_FLAGS
        xor r0, #F_PLAYER
        mov LK_P2 + A_FLAGS, r0
.done:  ret

; Player 2's actor: player 1's, 16 pixels to the right, not the player, drawn a shade darker,
; nothing drawn yet.
lk_spawn:
        movw rr2, #actors
        movw rr4, #LK_P2
        mov r6, #ACTOR_SIZE
.b:     mov r0, (rr2)+
        mov (rr4)+, r0
        dbnz r6, .b
        movw rr2, #actors + A_EXT
        movw rr4, #LK_P2 + A_EXT
        mov r6, #ACTOR_SIZE
.e:     mov r0, (rr2)+
        mov (rr4)+, r0
        dbnz r6, .e
        mov r0, LK_P2 + A_FLAGS
        and r0, #~F_PLAYER & $FF
        mov LK_P2 + A_FLAGS, r0
        mov r0, #LK_P2_SHADES
        mov LK_P2 + A_PAL, r0
        clr r0
        mov LK_P2 + 8, r0       ; w of the rectangles last drawn: none
        mov LK_P2 + 12, r0
        mov r0, LK_P2 + A_X
        add r0, #16
        mov LK_P2 + A_X, r0
        mov r0, LK_P2 + A_XH
        adc r0, #0
        mov LK_P2 + A_XH, r0
        clr r0
        mov r1, r0
        movw lk_trig2, rr0
        mov lk_acc2, r0
        ret

link_end:
