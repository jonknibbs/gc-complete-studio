; Link play (phase 26; docs/link.md): the link port's handshake, in a game built with LINK.
;
; Assembled on its own at 6000 in a memory bank of its own (the link bank), which the engine
; maps at MMU3 to run it: through boot's farcall of lk_boot, update's of lk_tick and op_link's
; of lk_op (engine.s). From here, call only engine routines below $6000 (bank $20: lk_next),
; and name no engine table. crates/gc-studio/tests/layout.rs checks it.
;
; The UART's interrupt handler (uart_irq) and lk_next are in engine.s, below $6000: the
; BIOS's stub maps the handler's bank at MMU2 only. They move bytes between the UART and
; two rings (lk_rx, lk_tx, in the link's RAM at F700, ram.s); everything else is here.
;
; Packets: a type byte, its bytes, and a checksum (the bytes before it added up, XOR
; LK_KEY). The receiver lines a packet up by its type byte and drops bytes until one comes.
;   HELLO  F0 version  program id (2)  build hash (2)  number (2)  heard  sum   (10 bytes)
;   ALIVE  F4 sum                                                               (2 bytes)
; Searching, a console sends a HELLO every LK_HELLO_EVERY ticks with a number of its own
; (from the tick it began). Hearing a HELLO of the same game and build, it notes it and
; answers at once with `heard` set; a HELLO with `heard` set, from a console it has heard,
; links them: the lower number is player 1. Linked, it sends an ALIVE every LK_ALIVE_EVERY
; ticks; LK_QUIET ticks with nothing heard, or the other console's DTR (our CTS, P3.2) going
; high (the cable pulled, or it closed its link), lose the link.

LK_VERSION = 1                  ; the protocol's version, in HELLO
LK_KEY = $5A                    ; a packet's checksum: its bytes added up, XOR this
T_HELLO = $F0
T_ALIVE = $F4
HELLO_SIZE = 10
ALIVE_SIZE = 2
LK_HELLO_EVERY = 30             ; ticks between HELLOs while searching
LK_ALIVE_EVERY = 20             ; ticks between ALIVEs while linked
LK_QUIET = 120                  ; ticks with nothing heard that lose the link
LK_RATE = $07                   ; TM0D: the BIOS rate table's fastest entry, 22 kbaud
LK_TM0_ON = $80                 ; Timer0 on, selection 0
URTC_OFF = $04                  ; 8 data bits, no parity, one stop bit; both directions off
URTC_ON = $1C                   ; the same, transmit and receive on
P3_LINES = $03                  ; P3.0 (DTR, "here") and P3.1 (RTS)
P3C_LINES = $02                 ; P3C: P3.0-1 are outputs
P3_CTS = 2                      ; the other console's DTR
UART_VECTOR = $0100
UART_BANK = $A5

; At boot, from engine.s: the link closed, its RAM cleared (F700 is battery RAM: whatever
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
;   1 (wait): carry set while searching (op_link runs it again next tick: rr12 is put back
;     to the op), clear once linked or not (B gave up, or it was lost). Not linked, and with
;     a scene for that, that scene is next.
;   2 (close): closes the link, and goes back to one player.
; Keeps rr14 (the thread).
lk_op:  mov r3, (rr12)+
        cmp r3, #1
        br z, .wait
        br c, .open
        call lk_close
        clrc
        ret
.wait:  mov r0, lk_state
        cmp r0, #LK_ON
        br z, .done
        cmp r0, #LK_OFF
        br z, .done
        cmp r0, #LK_LOST
        br z, .lost
        subw rr12, #2           ; still searching: this op again next tick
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

; Open the link: a sample playing stops (Timer0 is the UART's now), the UART on at
; LK_RATE with its handler, our DTR and RTS low, and the search begins at once.
lk_open:
        di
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
        clr r0
        mov lk_rxh, r0          ; the rings empty
        mov lk_rxt, r0
        mov lk_txh, r0
        mov lk_txt, r0
        mov lk_pkn, r0
        mov lk_heard, r0
        mov lk_timer, r0        ; a HELLO at the next tick
        mov lk_quiet, r0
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

; Close the link: the UART and Timer0 off, our lines back to inputs (they read high, as with
; no cable), the samples' interrupt back. The state goes to LK_OFF.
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

; The link is lost: closed, and the state LK_LOST, then the scene for that, if there is one.
lk_lost_now:
        call lk_close_hw
        mov r0, #LK_LOST
        mov lk_state, r0
        ; (on into lk_go_lost)
; If there is a scene to go to when the link is lost, go there after this tick, the player
; where they are (as scene.change with no x and y), and forget it.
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

; Once a logic tick, from update (engine.s): what has arrived, the search or the keeping
; alive, and whether the link is lost. Uses r0-r9; keeps rr10-rr14.
lk_tick:
        mov r0, lk_state
        cmp r0, #LK_SEARCH
        br nc, .on              ; LK_OFF: nothing to do
        ret
.on:    cmp r0, #LK_LOST
        br c, .open
        ret
.open:  call lk_poll
        mov r0, lk_state
        cmp r0, #LK_ON
        br z, .linked
        cmp r0, #LK_LOST        ; (lk_poll can lose it: a HELLO from a console that forgot us)
        br nz, .search
        ret
.search:
        mov r0, pad2_new        ; B gives up
        bbc r0, #PAD2_B, .hello
        jmp lk_lost_now
.hello: mov r0, lk_timer
        cmp r0, #0
        br z, .send
        dec r0
        mov lk_timer, r0
        jmp lk_kick
.send:  mov r0, #LK_HELLO_EVERY
        mov lk_timer, r0
        call lk_hello
        jmp lk_kick
.linked:
        mov r0, P3              ; the other console's DTR high: it closed, or the cable is out
        bbs r0, #P3_CTS, .lose
        mov r0, lk_quiet
        inc r0
        cmp r0, #LK_QUIET
        br z, .lose
        mov lk_quiet, r0
        mov r0, lk_timer
        cmp r0, #0
        br z, .alive
        dec r0
        mov lk_timer, r0
        jmp lk_kick
.alive: mov r0, #LK_ALIVE_EVERY
        mov lk_timer, r0
        mov r0, #T_ALIVE
        mov lk_out, r0
        mov r6, #ALIVE_SIZE
        call lk_send
        jmp lk_kick
.lose:  jmp lk_lost_now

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
; transmit ring is dropped whole (counted in lk_over).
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
        br z, lk_packet
        movw rr0, lk_bad
        incw rr0
        movw lk_bad, rr0
        jmp lk_resync
.done:  ret

; r0 a packet's type byte: Z set and r6 its size; Z clear if it isn't one.
lk_size:
        mov r6, #HELLO_SIZE
        cmp r0, #T_HELLO
        br z, .yes
        mov r6, #ALIVE_SIZE
        cmp r0, #T_ALIVE
.yes:   ret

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
        br z, .hello
        ret                     ; ALIVE: heard is all it says
.hello: mov r0, lk_state        ; a game other than this one, or another build of it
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
        mov r0, #LK_ALIVE_EVERY
        mov lk_timer, r0
        clr r0                  ; the lower number is player 1
        movw rr2, lk_num
        movw rr4, lk_peer
        cmpw rr2, rr4
        br c, .seat
        inc r0
.seat:  mov lk_seat, r0
        jmp lk_hello            ; so it hears that we heard it (if it hasn't yet)
.wait:  ret
.on:    mov r0, lk_pk + 8       ; linked, a HELLO that hasn't heard us: it started again
        cmp r0, #0
        br nz, .wait
        jmp lk_lost_now

link_end:
