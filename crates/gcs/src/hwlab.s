; HW LAB: one cart that asks a real Game.com the questions the emulators can't answer
; (docs/hwlab.md: what each test settles, how to run it, how to read the numbers).
;
; Most tests are rows: a routine leaves three bytes in r10, r8, r9 and the row shows them in
; hex for a phone photo. The same cart run in an emulator gives the numbers to compare with.
; The rest (sound, screen, buttons, link pins) need an ear, an eye or a meter and are
; screens of their own.
;
; It is built for hardware whose answers are unknown, so:
;   - Results are kept in battery RAM. The test being run is noted there first: if it hangs
;     the console, switch off and on, launch again, and that row reads HUNG and is skipped.
;   - It writes nothing in battery RAM outside F400-F7FF, the game's own part. The BIOS's
;     store at E000 is signed, and damaging it makes the BIOS clear every save.
; Rows wait for the BIOS's clock and for DMA to finish; if either never comes, that is a hang.
;
; Times are counts in one second of the BIOS's real-time clock, as in calib.s.
;
; Registers: a row routine gets its argument in rr2 and may change everything but SP. The
; timed loops keep the count in r10:rr8 and the clock's second in r6. The text routines use
; r0-r6 and r11, with rr12 = the screen cell and rr14 = the string.

        .title "HW LAB"
        .program_id 0           ; no BIOS save record
        .chip 256K

VRAM0 = $A000
VRAM1 = $C000
SECONDS = $0129                 ; BIOS RTC seconds (0-59), kept by its clock-timer handler
TIMER1_VECTOR = $0102
TIMER1_BANK = $A6
IRQ_TAIL = $2142
CLOCK_ONLY = $10                ; IE1: the clock timer, which the RTC needs
BIOS_LCDC = $B0                 ; what the BIOS sets
BIOS_LCH = $07
BIOS_LCV = $27
NOT_RUN = $F0                   ; three of these: the row has no result yet
HUNG = $EE                      ; three of these: the console hung in it
PAGE_ROWS = 16
MAX_ROWS = 160                  ; 10 pages
VALUE_COL = 27
XBUF = $F700                    ; 256 bytes for the DMA tests and for code run from RAM: ext RAM line 92
XBUF_LINE = ($F700 - $E000) / 64

        .macro at col, line     ; the text cell at a column (of 33) and line (of 20)
        movw rr12, #VRAM0 + (\col) * 240 + (\line) * 2
        .endm
        .macro say text
        movw rr14, #\text
        call print
        .endm

; ================================================================= battery RAM
        .org $F400
magic:   .ds 4                  ; "HWL1" once the results are ours
current: .ds 1                  ; the row being run, $FF between rows
        .org $F420
results: .ds 3 * MAX_ROWS            ; r10, r8, r9 of each row
snap:    .ds 112                ; registers 10-7F as the BIOS left them
row:     .ds 1
row_end: .ds 1
page:    .ds 1                  ; the results page shown, $FF: none
cursor:  .ds 1
pad:     .ds 2                  ; buttons held: U D L R Menu Pause Sound A, then B C Power D
pad_new: .ds 2                  ; and those just pressed
shown_s: .ds 1                  ; the second last printed
line_at: .ds 2                  ; print's line start
irqs:    .ds 2                  ; Timer1 interrupts taken
irq_ir1: .ds 1                  ; IR1 inside the handler
old_t1:  .ds 3                  ; the BIOS's Timer1 vector and bank
sp_save: .ds 2
stub:    .ds 2                  ; the undocumented opcode's stub
regs:    .ds 16                 ; registers after it
flags:   .ds 1
diffs:   .ds 1
new_ps0: .ds 1
first_ps1: .ds 1
step:    .ds 1
units:   .ds 1
dac_on:  .ds 1
ram_end:
        .if ram_end > XBUF
        .error "RAM runs into XBUF"
        .endif

; ================================================================= bank $20: entry
        .bank $20
        .org $4020
entry:  cmp r2, #0              ; BIOS message 0 = run; the others must return
        br z, .run
        ret
.run:   movw rr2, #$0010        ; the registers first, before anything changes them
        movw rr4, #snap
        mov r1, #112
.snap:  mov r0, (rr2)+
        mov (rr4)+, r0
        dbnz r1, .snap
        mov MMU3, #$21          ; the rest of the code
        movw rr0, TIMER1_VECTOR
        movw old_t1, rr0
        mov r0, TIMER1_BANK
        mov old_t1 + 2, r0
        call quiet
        movw rr0, magic
        cmpw rr0, #$4857        ; "HW"
        br nz, .new
        movw rr0, magic + 2
        cmpw rr0, #$4C31        ; "L1"
        br z, .old
.new:   call clear_results
.old:   mov r0, current         ; still set: the console hung in that row last time
        cmp r0, #$FF
        br z, .ok
        mov row, r0
        mov r10, #HUNG
        mov r8, #HUNG
        mov r9, #HUNG
        call store
        mov r0, #$FF
        mov current, r0
.ok:    clr r0
        mov cursor, r0

; ----------------------------------------------------------------- the menu
MENU_LINE = 3
MENU_ITEMS = 11
menu:   call quiet
        call cls
        at 1, 0
        say s_menu
        mov r0, #$FF
        mov shown_s, r0
.redraw:
        clr r7                  ; the cursor column
.mark:  mov r0, r7
        call menu_cell
        mov r0, #' '
        mov r1, cursor
        cmp r1, r7
        br nz, .put
        mov r0, #'>'
.put:   call putc
        inc r7
        cmp r7, #MENU_ITEMS
        br nz, .mark
.wait:  mov r0, SECONDS         ; the clock, live, to film beside a stopwatch
        mov r1, shown_s
        cmp r0, r1
        br z, .pad
        mov shown_s, r0
        mov r11, r0
        at 17, 18
        call puthex
.pad:   call read_pad
        mov r0, pad_new
        mov r2, cursor
        bbs r0, #0, .up
        bbs r0, #1, .down
        bbs r0, #7, .go
        mov r0, pad_new + 1
        bbs r0, #2, .off
        br .wait
.off:   jmp power_off           ; the Power button: the BIOS isn't watching it
.up:    cmp r2, #0
        br z, .wait
        dec r2
        br .moved
.down:  cmp r2, #MENU_ITEMS - 1
        br z, .wait
        inc r2
.moved: mov cursor, r2
        br .redraw
.go:    movw rr0, #menu         ; the screens return to the menu
        pushw rr0
        clr r0
        mov r1, r2
        sll r1
        addw rr0, #menu_jumps
        movw rr2, rr0
        movw rr0, @rr2
        jmp rr0

menu_cell:                      ; rr12 = item r0's cursor
        at 0, MENU_LINE
        mov r3, r0
        clr r2
        sll r3
        addw rr12, rr2
        ret

menu_jumps:
        .dw run_safe, run_risky, run_touch, results_screen, regs_screen, input_screen
        .dw sound_screen, lcd_screen, link_screen, clear_results, off_item

; Power off through the BIOS, with what we changed put back. Power wakes it into its start-up.
off_item:
        popw rr0                ; the menu's return address
power_off:
        call cls
        di
        movw rr0, old_t1
        movw TIMER1_VECTOR, rr0
        mov r0, old_t1 + 2
        mov TIMER1_BANK, r0
        mov r0, snap + MMU4 - $10
        mov MMU4, r0
        mov TM1D, #$18          ; the BIOS tick: its limit can't be read back
        mov TM1C, #$81
        mov r0, snap
        mov IE0, r0
        mov r0, snap + 1
        mov IE1, r0
        mov r0, snap + MMU3 - $10
        mov MMU3, r0
        ei
        pushw rr6
        mov r7, #$6E            ; BIOS service: power off
        jmp $20F1

; ----------------------------------------------------------------- quiet
; The state every row and screen starts from: only the BIOS's clock interrupts; timers,
; UART and sound off; page 0 shown. Changes no registers.
quiet:  di
        clr IE0
        mov IE1, #CLOCK_ONLY
        clr TM0C
        clr TM1C
        clr URTC
        clr SGC
        clr DMC
        mov LCDC, #BIOS_LCDC
        mov DMPL, #$E4
        mov MMU4, #$20
        clr IR0
        bclr IR1, #6
        ei
        ret

; Our Timer1 handler: counts, and keeps IR1 as it is inside the handler. The BIOS calls it on
; register bank $38, whose r14 is its own.
t1_irq: mov r2, IR1
        mov irq_ir1, r2
        movw rr0, irqs
        incw rr0
        movw irqs, rr0
        jmp IRQ_TAIL
hook_t1:
        movw rr0, #t1_irq
        movw TIMER1_VECTOR, rr0
        mov TIMER1_BANK, #bank(t1_irq)
        movw rr0, #0
        movw irqs, rr0
        ret

; About 10 ms. Uses rr0.
delay:  movw rr0, #4000
.d:     decw rr0
        br nz, .d
        ret

; ----------------------------------------------------------------- results
clear_results:
        movw rr2, #results
        mov r0, #NOT_RUN
.c:     mov (rr2)+, r0
        cmpw rr2, #results + 3 * MAX_ROWS
        br nz, .c
        movw rr0, #$4857
        movw magic, rr0
        movw rr0, #$4C31
        movw magic + 2, rr0
        mov r0, #$FF
        mov current, r0
        ret

; rr2 = row r0's result.
result_at:
        mov r3, r0
        clr r2
        mult rr2, #3
        addw rr2, #results
        ret

store:  mov r0, row
        call result_at
        mov r0, r10
        mov (rr2)+, r0
        mov r0, r8
        mov (rr2)+, r0
        mov r0, r9
        mov @rr2, r0
        ret

; Z set if the result at rr2 is three bytes of r1. Uses r0.
is_all: mov r0, @rr2
        cmp r0, r1
        br nz, .no
        mov r0, 1(rr2)
        cmp r0, r1
        br nz, .no
        mov r0, 2(rr2)
        cmp r0, r1
.no:    ret

; rr14 = row r0's entry in `tests`: routine, argument, label. Uses r0, r1.
find_test:
        movw rr14, #tests
.n:     cmp r0, #0
        br z, .done
        addw rr14, #4
.skip:  mov r1, (rr14)+
        cmp r1, #0
        br nz, .skip
        dec r0
        br .n
.done:  ret

run_safe:
        clr r0
        mov r1, #ROWS_SAFE
        br run_rows
run_risky:
        call cls
        at 1, 2
        say s_risky
        call wait_a
        br c, .no
        mov r0, #ROWS_SAFE
        mov r1, #ROWS_RISKY
        br run_rows
.no:    ret
run_touch:
        mov r0, #ROWS_RISKY
        mov r1, #ROWS_ALL
; Run rows r0 to r1 - 1 that have no result yet, on their results pages. B stops between rows.
run_rows:
        mov row, r0
        mov row_end, r1
        mov r0, #$FF
        mov page, r0
.next:  mov r0, row
        mov r1, row_end
        cmp r0, r1
        br nc, .done
        call result_at
        mov r1, #NOT_RUN
        call is_all
        br nz, .skip
        call show_row_page
        mov r0, #'>'
        call mark_row
        call run_row
        mov r0, #' '
        call mark_row
        call show_value
        call read_pad
        mov r0, pad + 1
        bbs r0, #0, .done
.skip:  mov r0, row
        inc r0
        mov row, r0
        br .next
.done:  mov r0, row_end         ; then show the results, from the last page of these
        dec r0
        swap r0
        and r0, #$0F
        jmp browse

; Run the row in `row` and keep its result.
run_row:
        call quiet
        mov r0, row
        mov current, r0
        call find_test
        movw rr0, @rr14
        addw rr14, #2
        movw rr2, @rr14
        clr r10
        movw rr8, #0
        call rr0
        call quiet
        call store
        mov r0, #$FF
        mov current, r0
        ret

; Draw the page of `row` if it isn't the one shown.
show_row_page:
        mov r0, row
        swap r0
        and r0, #$0F
        mov r1, page
        cmp r0, r1
        br nz, show_page
        ret

; Draw results page r0.
show_page:
        mov page, r0
        call cls
        at 0, 0
        say s_page
        mov r0, page
        mov r11, r0
        call puthex
        mov r7, page
        swap r7
.row:   cmp r7, #ROWS_ALL
        br nc, .sum
        mov r0, r7
        call row_cell
        mov r11, r7
        call puthex
        addw rr12, #240
        mov r0, r7
        call find_test
        addw rr14, #4
        call print
        mov r0, r7
        call value_of
        inc r7
        mov r0, r7
        and r0, #PAGE_ROWS - 1
        br nz, .row
; A checksum of the page's 48 bytes, to check numbers read off a photo.
.sum:   at 0, 19
        say s_sum
        mov r0, page
        swap r0
        call result_at
        mov r1, #48
        clr r4                  ; r4 = sum of the bytes, r5 = sum of those sums
        clr r5
.add:   mov r0, (rr2)+
        add r4, r0
        add r5, r4
        dbnz r1, .add
        mov r7, r5
        mov r11, r4
        call puthex
        mov r11, r7
        jmp puthex

; rr12 = the line of row r0 on its page, at its left edge + 1.
row_cell:
        and r0, #PAGE_ROWS - 1
        mov r3, r0
        clr r2
        sll r3
        at 1, 2
        addw rr12, rr2
        ret
mark_row:                       ; r0 at the left of `row`
        push r0
        mov r0, row
        call row_cell
        subw rr12, #240
        pop r0
        jmp putc

show_value:                     ; the row in `row`, after a screen of its own drew over it
        call show_row_page
        mov r0, row
; Print row r0's result in its cell. Keeps r7.
value_of:
        push r0
        call row_cell
        addw rr12, #(VALUE_COL - 1) * 240
        pop r0
        call result_at
        movw rr14, #s_none
        mov r1, #NOT_RUN
        call is_all
        br z, .text
        movw rr14, #s_hung
        mov r1, #HUNG
        call is_all
        br z, .text
        mov r0, 1(rr2)
        mov r8, r0
        mov r0, 2(rr2)
        mov r9, r0
        mov r0, @rr2
        mov r11, r0
        call puthex
        mov r11, r8
        call puthex
        mov r11, r9
        jmp puthex
.text:  jmp print

results_screen:
        clr r0
; Page through the results from page r0: left and right, B to leave.
browse: call show_page
.wait:  call read_pad
        mov r0, pad_new
        mov r1, pad_new + 1
        bbs r1, #0, .leave
        bbs r0, #2, .left
        bbs r0, #3, .right
        br .wait
.left:  mov r0, page
        cmp r0, #0
        br z, .wait
        dec r0
        br browse
.right: mov r0, page
        cmp r0, #(ROWS_ALL - 1) / PAGE_ROWS
        br z, .wait
        inc r0
        br browse
.leave: ret

; ----------------------------------------------------------------- text
cls:    movw rr2, #VRAM0
        call .page
        movw rr2, #VRAM1
.page:  movw rr4, #8000
        clr r0
.c:     mov (rr2)+, r0
        decw rr4
        br nz, .c
        ret

; Print the string at rr14 (0 ends it, \n starts a new line) at rr12.
print:  movw rr0, rr12
        movw line_at, rr0
.c:     mov r0, (rr14)+
        cmp r0, #0
        br z, .done
        cmp r0, #10
        br z, .line
        call putc
        br .c
.line:  movw rr0, line_at
        addw rr0, #2
        movw line_at, rr0
        movw rr12, rr0
        br .c
.done:  ret

puthex: mov r0, r11             ; r11 as two digits
        swap r0
        call .digit
        mov r0, r11
.digit: and r0, #$0F
        add r0, #'0'
        cmp r0, #'9' + 1
        br c, putc
        add r0, #'A' - '9' - 1
; Draw character r0 at rr12, which moves on a cell. Uses r1-r6.
putc:   mov r3, r0
        sub r3, #' '
        clr r2
        mult rr2, #12
        addw rr2, #font
        movw rr4, rr12
        mov r1, #6
.c:     mov r6, (rr2)+
        mov (rr4)+, r6
        mov r6, (rr2)+
        mov @rr4, r6
        addw rr4, #39
        dbnz r1, .c
        addw rr12, #240
        ret

; ----------------------------------------------------------------- buttons and touch
; pad = the buttons held, pad_new = those just pressed. Waits out contact bounce. Uses r0-r5.
read_pad:
        mov P1, #$FF
        mov P2, #$7F
        mov r2, P0
        com r2
        mov r3, P1
        com r3
        and r3, #3
        mov P2, #$FF
        mov r0, P0
        com r0
        and r0, #3
        sll r0
        sll r0
        or r3, r0
        movw rr4, pad
        cmpw rr2, rr4
        br z, .same
        movw pad, rr2
        com r4
        com r5
        and r4, r2
        and r5, r3
        movw pad_new, rr4
        jmp delay
.same:  movw rr4, #0
        movw pad_new, rr4
        ret

; Wait for A (C clear) or B (C set).
wait_a: call read_pad
        mov r0, pad_new
        bbs r0, #7, .a
        mov r0, pad_new + 1
        bbc r0, #0, wait_a
        setc
        ret
.a:     clrc
        ret

; Scan the 13 touch columns: r10, r8 = the first column and row touched, r9 = how many
; crossings read as touched. No touch: r10 = $FF. Uses r0-r7.
scan_touch:
        mov r10, #$FF
        mov r8, #$FF
        clr r9
        movw rr2, #touch_cols
        clr r7
.col:   mov r0, (rr2)+
        mov P1, r0
        mov r0, (rr2)+
        mov P2, r0
        nop                     ; let the lines settle
        nop
        nop
        nop
        mov r5, P0
        com r5
        mov r4, P1
        com r4
        and r4, #3
        clr r0                  ; the row
.row:   srl r4                  ; r4:r5 = the rows not looked at yet, row 0 lowest
        rrc r5
        br nc, .up
        inc r9
        cmp r10, #$FF
        br nz, .up
        mov r10, r7
        mov r8, r0
.up:    inc r0
        cmp r0, #10
        br nz, .row
        inc r7
        cmp r7, #13
        br nz, .col
        mov P2, #$FF            ; deselect, P2 first
        mov P1, #$FF
        ret
touch_cols:
        .db $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF, $FF, $7F, $FF
        .db $FF, $FE, $FF, $FD, $FF, $FB, $FF, $F7, $FF, $EF, $FF, $DF, $FF, $BF

; Row: tap a cross at x = r2, y = r3 (a multiple of 4, 8 to 148).
t_touch:
        pushw rr2
        call cls
        at 1, 16                ; clear of every cross
        say s_tap
        popw rr2
        mov r0, #$FF            ; the page must be drawn again
        mov page, r0
        mov r5, r2              ; rr4 = VRAM0 + 40 * x + y / 4
        clr r4
        mult rr4, #40
        srl r3
        srl r3
        clr r2
        addw rr4, rr2
        addw rr4, #VRAM0
        movw rr2, rr4
        subw rr2, #8 * 40       ; across: 17 columns, the top pixel of a byte
        mov r1, #17
        mov r0, #$C0
.h:     mov @rr2, r0
        addw rr2, #40
        dbnz r1, .h
        subw rr4, #2            ; down: 5 bytes of column x
        mov r1, #5
        mov r0, #$FF
.v:     mov (rr4)+, r0
        dbnz r1, .v
.wait:  call read_pad
        mov r0, pad_new + 1
        bbs r0, #0, .skip
        call scan_touch
        cmp r10, #$FF
        br z, .wait
        call delay              ; the pen is still landing: read it again
        call delay
        call scan_touch
        cmp r10, #$FF
        br z, .wait
        mov r11, #20            ; until it has been up for 200 ms
.up:    push r8
        push r9
        push r10
        call delay
        call scan_touch
        mov r7, r10
        pop r10
        pop r9
        pop r8
        cmp r7, #$FF
        br nz, .down
        dec r11
        br nz, .up
        ret
.down:  mov r11, #20
        br .up
.skip:  mov r10, #NOT_RUN
        mov r8, #NOT_RUN
        mov r9, #NOT_RUN
        ret

; ----------------------------------------------------------------- registers at launch
regs_screen:
        call cls
        at 1, 0
        say s_regs
        clr r7                  ; the register, less $10: eight to a line
.reg:   mov r0, r7
        and r0, #7
        br nz, .value
        mov r3, r7              ; the line's address, on line 3 + r7 / 8
        srl r3
        srl r3
        and r3, #$FE
        clr r2
        at 1, 3
        addw rr12, rr2
        mov r11, r7
        add r11, #$10
        call puthex
.value: addw rr12, #240
        movw rr2, #snap
        clr r4
        mov r5, r7
        addw rr2, rr4
        mov r0, @rr2
        mov r11, r0
        call puthex
        inc r7
        cmp r7, #112
        br nz, .reg

wait_leave:                     ; until B
        call wait_a
        br nc, wait_leave
        ret

; ----------------------------------------------------------------- buttons and touch, live
        .macro show_at col, line, reg
        at \col, \line
        mov r11, \reg
        call puthex
        .endm

input_screen:
        call cls
        at 1, 0
        say s_input
.loop:  mov P1, #$FF
        mov P2, #$7F
        nop
        nop
        mov r8, P0
        mov r9, P1
        mov P2, #$FF
        nop
        nop
        mov r14, P0
        mov r15, P1
        show_at 20, 3, r8
        show_at 24, 3, r9
        show_at 20, 4, r14
        show_at 24, 4, r15
        call scan_touch
        show_at 20, 6, r10
        show_at 24, 6, r8
        show_at 28, 6, r9
        mov r11, P3
        at 20, 8
        call puthex
        show_at 20, 10, CLKT
        mov P1, #$FF            ; Menu leaves
        mov P2, #$7F
        nop
        nop
        mov r0, P0
        bbs r0, #4, .loop
        mov P2, #$FF
        call delay
        jmp delay

; ================================================================= sound
; Each step sets the generators from sound_steps and holds for a while. Timer1, polled, is the
; clock: 4,882 ticks a second in the emulator's model (row "T1 S1 D=01").
STEP_BYTES = 13
sound_screen:
        call cls
        at 0, 0
        say s_sound
        call wait_a
        br c, .leave
        clr r0
        mov step, r0
        mov dac_on, r0
        call cls
.next:  mov r0, step
        cmp r0, #SOUND_STEPS
        br z, .end
        clr SGC
        mov r7, #5              ; a gap of a quarter of a second
        call hold
        call sound_step
        call read_pad
        mov r0, pad + 1
        bbs r0, #0, .leave
        mov r0, step
        inc r0
        mov step, r0
        br .next
.end:   clr SGC
        call quiet
        jmp wait_leave
.leave: ret

sound_step:
        movw rr14, #sound_steps ; rr14 = the step's entry
        mov r0, step
.find:  cmp r0, #0
        br z, .found
        addw rr14, #STEP_BYTES
.skip:  mov r1, (rr14)+
        cmp r1, #0
        br nz, .skip
        dec r0
        br .find
.found: pushw rr14
        addw rr14, #STEP_BYTES
        at 0, 0                 ; its name, on line `step`
        mov r3, step
        clr r2
        sll r3
        addw rr12, rr2
        call print
        popw rr14
        mov r0, (rr14)+         ; the waveform, for both tone channels
        mov r3, r0
        swap r3
        clr r2
        addw rr2, #waves
        mov r4, #SG0W0
        mov r5, #16
.wave:  mov r0, (rr2)+
        mov @r4, r0
        add r4, #16
        mov @r4, r0
        sub r4, #15
        dbnz r5, .wave
        mov r0, (rr14)+
        mov SG0TH, r0
        mov r0, (rr14)+
        mov SG0TL, r0
        mov r0, (rr14)+
        mov SG0L, r0
        mov r0, (rr14)+
        mov SG1TH, r0
        mov r0, (rr14)+
        mov SG1TL, r0
        mov r0, (rr14)+
        mov SG1L, r0
        mov r0, (rr14)+
        mov SG2TH, r0
        mov r0, (rr14)+
        mov SG2TL, r0
        mov r0, (rr14)+
        mov SG2L, r0
        mov SGDA, #$80
        mov r0, (rr14)+
        mov dac_on, r0
        mov r0, (rr14)+
        mov r7, r0
        mov r0, (rr14)+
        mov SGC, r0
; Hold for r7 units of 256 ticks (52 ms), with a square wave on the DAC if dac_on is set:
; 00 and FF, 4 ticks each, 610 Hz.
hold:   mov TM1D, #1
        mov TM1C, #$81
        clr r1
        mov r2, dac_on
.t:     bbc IR1, #6, .t
        bclr IR1, #6
        cmp r2, #0
        br z, .n
        mov r0, r1
        and r0, #3
        br nz, .n
        mov r3, SGDA_COPY
        com r3
        mov SGDA_COPY, r3
        mov SGDA, r3
.n:     inc r1
        br nz, .t
        dbnz r7, .t
        clr r0
        mov dac_on, r0
        mov SGDA_COPY, r0
        ret
SGDA_COPY = units

; ================================================================= the screen
; A shows the next pattern, B leaves.
lcd_screen:
        clr r0
        mov step, r0
.next:  call quiet
        call cls
        at 1, 0
        say s_lcd
        call bars
        mov r0, step
        cmp r0, #5
        br c, .palette
        br z, .blink
        cmp r0, #6
        br z, .flip
        cmp r0, #7
        br z, .off
        clr r0                  ; round again
        mov step, r0
        br .next

.palette:                       ; LCDC palettes 80 90 A0 B0, then B1 (LCC bit 0: inverted?)
        mov r3, r0
        clr r2
        addw rr2, #lcdc_values
        mov r0, @rr2
        mov LCDC, r0
        pushw rr0
        at 1, 2
        say s_lcdc
        popw rr0
        mov r11, r0
        call puthex
.wait:  call wait_a
        br c, .leave
.on:    mov r0, step
        inc r0
        mov step, r0
        jmp .next

.blink: at 1, 2                 ; the whole block light, then dark, half a second each: the
        say s_blink             ; LCD's response time, for a slow-motion video
        call dark_page
.b1:    xor LCDC, #$40
        mov r7, #50
.b2:    call delay
        call pad_step
        br nz, .stop
        dbnz r7, .b2
        br .b1

.flip:  at 1, 2                 ; light and dark on alternate vblanks: does it look grey?
        say s_flip
        call dark_page
.f1:    movw rr2, #6000         ; no vblank request within about 30 ms: flip anyway
.f2:    bbs IR0, #0, .f3
        decw rr2
        br nz, .f2
.f3:    bclr IR0, #0
        xor LCDC, #$40
        call pad_step
        br z, .f1
.stop:  mov LCDC, #BIOS_LCDC
        bbs r0, #0, .leave
        jmp .on

.off:   at 1, 2                 ; LCDC bit 7 clear: is the screen light or dark?
        say s_off
        mov r7, #100
.o1:    call delay
        dbnz r7, .o1
        mov LCDC, #BIOS_LCDC & $7F
        mov r7, #200
        call wait_10ms
        mov r7, #200
        call wait_10ms
        mov LCDC, #BIOS_LCDC
        jmp .wait
.leave: ret

wait_10ms:
        call delay
        dbnz r7, wait_10ms
        ret
; Z clear, and r0 bit 0 set for B, once A or B is pressed. Keeps r7.
pad_step:
        call read_pad
        mov r0, pad_new + 1
        and r0, #1
        mov r1, pad_new
        and r1, #$80
        or r1, r0
        ret

; Four bars, pens 0 to 3, with a frame round them.
bars:   movw rr2, #VRAM0 + 20 * 40 + 11
        mov r7, #160
.x:     mov r0, #160
        sub r0, r7
        clr r1                  ; the bar: 0-3, 40 columns each
.w:     cmp r0, #40
        br c, .in
        sub r0, #40
        inc r1
        br .w
.in:    clr r0                  ; four pixels of that pen
        cmp r1, #0
        br z, .fill
.pen:   add r0, #$55
        dbnz r1, .pen
.fill:  mov r4, #$03            ; the frame's top line
        mov (rr2)+, r4
        mov r1, #20
.y:     mov (rr2)+, r0
        dbnz r1, .y
        mov r4, #$C0
        mov (rr2)+, r4
        addw rr2, #40 - 22
        dbnz r7, .x
        ret
; Page 1: the block all pen 3. Page 0's block becomes pen 0.
dark_page:
        movw rr2, #VRAM0 + 20 * 40 + 12
        clr r0
        call .block
        movw rr2, #VRAM1 + 20 * 40 + 12
        mov r0, #$FF
.block: mov r7, #160
.x:     mov r1, #20
.y:     mov (rr2)+, r0
        dbnz r1, .y
        addw rr2, #20
        dbnz r7, .x
        ret
lcdc_values: .db $80, $90, $A0, $B0, $B1

; ================================================================= the link port's pins
; Each step holds one line in one state for a meter; A moves on, B leaves.
link_screen:
        clr r0
        mov step, r0
        call cls
        at 1, 0
        say s_link
.next:  clr URTC
        bset P3, #0             ; both handshake lines high unless the step lowers one
        bset P3, #1
        at 1, 5
        say s_blank
        mov r0, step
        cmp r0, #1
        br z, .dtr
        cmp r0, #2
        br z, .rts
        cmp r0, #3
        br z, .slow
        cmp r0, #4
        br z, .fast
        movw rr14, #s_idle
        br .show
.dtr:   bclr P3, #0
        movw rr14, #s_dtr
        br .show
.rts:   bclr P3, #1
        movw rr14, #s_rts
        br .show
.slow:  mov TM0D, #4            ; bits slow enough to see on a meter
        mov TM0C, #$81
        movw rr14, #s_slow
        br .send
.fast:  mov TM0D, #$FF
        mov TM0C, #$80
        movw rr14, #s_fast
.send:  mov URTC, #$14          ; transmit on, 8 bits, no parity
.show:  at 1, 5
        call print
.loop:  mov r11, P3             ; and what comes in
        at 10, 7
        call puthex
        mov r0, step
        cmp r0, #3
        br c, .pad
        bbc URTS, #1, .pad
        mov URTT, #$00          ; the slow step: nine bits low, one high
        cmp r0, #3
        br z, .pad
        mov URTT, #$55
.pad:   call pad_step
        br z, .loop
        bbs r0, #0, .leave
        mov r0, step
        inc r0
        cmp r0, #5
        br c, .set
        clr r0
.set:   mov step, r0
        jmp .next
.leave: mov r0, snap + P3 - $10 ; the BIOS's value, cartridge slot included
        mov P3, r0
        ret

        .include "hwlab_rows.s"
        .include "hwlab_text.s"

; ================================================================= DMA sources, never mapped
        .bank $24
        .org $4000
pattern: .ds $4000, $1B         ; pens 0 1 2 3, everywhere
        .bank $26
        .org $4000
blank:  .ds $4000, $00
        .bank $28
        .org $4000
solid:  .ds $4000, $FF
        .bank $2A
        .org $4000
lines:  .ds 64, $00             ; four lines, a pen each
        .ds 64, $55
        .ds 64, $AA
        .ds 64, $FF
