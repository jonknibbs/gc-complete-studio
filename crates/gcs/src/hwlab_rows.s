; HW LAB's rows: the routines, then `tests`, the table that names them (docs/hwlab.md says what
; each settles). Included by hwlab.s. A row's result is r10, r8, r9; its argument comes in rr2.

; ================================================================= clocks
wait_edge:                      ; wait for the RTC second to change; r6 = the new one
        mov r6, SECONDS
.w:     cmp r6, SECONDS
        br z, .w
        mov r6, SECONDS
        ret

; calib.s's polling loop, so the two ROMs' numbers compare.
t_cpu_dark:
        call wait_edge
        bclr LCDC, #7
t_cpu:  call wait_edge
        clr r10
        movw rr8, #0
.l:     incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .l
        ret

; LCD timing registers other than the BIOS's: r2 = LCDC, r3 = LCV; or r2 = LCH, r3 = LCV.
t_lcd:  mov LCDC, r2
        br t_lcd2.set_v
t_lcd2: mov LCH, r2
.set_v: mov LCV, r3
        call t_vblank
        mov LCH, #BIOS_LCH
        mov LCV, #BIOS_LCV
        ret

t_vblank:                       ; LCDC requests in four seconds, polled
        call wait_edge
        clr r10
        movw rr8, #0
        mov r5, #4
        bclr IR0, #0
.l:     bbc IR0, #0, .n
        bclr IR0, #0
        incw rr8
.n:     cmp r6, SECONDS
        br z, .l
        mov r6, SECONDS
        dbnz r5, .l
        ret

t_timer1:                       ; Timer1 overflows: TM1C = r2, TM1D = r3
        mov TM1D, r3            ; the limit first: writing TM1C restarts the count
        mov TM1C, r2
        call wait_edge
        bclr IR1, #6
        clr r10
        movw rr8, #0
.l:     bbc IR1, #6, .n
        bclr IR1, #6
        incw rr8
.n:     cmp r6, SECONDS
        br z, .l
        ret

t_timer0:
        mov TM0D, r3
        mov TM0C, r2
        call wait_edge
        bclr IR0, #6
        clr r10
        movw rr8, #0
.l:     bbc IR0, #6, .n
        bclr IR0, #6
        incw rr8
.n:     cmp r6, SECONDS
        br z, .l
        ret

t_t1_reads:                     ; does TM1D read as the count? How often it changes
        mov TM1D, #$FF
        mov TM1C, #$87
        call wait_edge
        clr r10
        movw rr8, #0
        mov r0, TM1D
.l:     mov r1, TM1D
        cmp r0, r1
        br z, .n
        mov r0, r1
        incw rr8
.n:     cmp r6, SECONDS
        br z, .l
        ret

; ================================================================= interrupts and registers
; IR1 inside a Timer1 handler, IR1 afterwards, and how many times the handler ran.
t_irq_accept:
        call hook_t1
        bclr IR1, #6
        mov IE1, #$50
        mov TM1D, #$20          ; 6.5 ms
        mov TM1C, #$81
        call delay
        clr TM1C
        mov r0, IR1
        mov r8, r0
        mov r0, irq_ir1
        mov r10, r0
        mov r0, irqs + 1
        mov r9, r0
        ret

; IR1 after overflows while masked; interrupts taken once unmasked, the timer stopped; IR1.
t_irq_masked:
        call hook_t1
        bclr IR1, #6
        mov TM1D, #4
        mov TM1C, #$81
        call delay
        clr TM1C
        mov r0, IR1
        mov r10, r0
        mov IE1, #$50
        call delay
        mov r0, irqs + 1
        mov r8, r0
        mov r0, IR1
        mov r9, r0
        ret

; IR1 read back after writing 40, then 00, masked; interrupts taken when software sets it.
t_irq_soft:
        call hook_t1
        mov IR1, #$40
        mov r0, IR1
        mov r10, r0
        mov IR1, #$00
        mov r0, IR1
        mov r8, r0
        mov IE1, #$50
        bset IR1, #6
        call delay
        mov r0, irqs + 1
        mov r9, r0
        ret

t_readback:                     ; write, then read
        mov TM1D, #$5A          ; the limit back, or the count?
        mov r10, TM1D
        mov DMBR, #$FF
        mov r8, DMBR
        mov r9, LCDC
        ret

t_vram_read:
        movw rr2, #VRAM1
        mov r0, #$5A
        mov @rr2, r0
        nop
        mov r1, @rr2
        mov r10, r1
        movw rr2, #VRAM0 + 480  ; under the page's heading
        mov r1, @rr2
        mov r8, r1
        mov r1, VRAM_END - 1
        mov r9, r1
        ret
VRAM_END = $E000

t_unmapped:
        mov r0, $0400
        mov r10, r0
        mov r0, $0800
        mov r8, r0
        mov r0, $0FFF
        mov r9, r0
        ret

t_internal:                     ; the internal ROM as the CPU reads it: which console is it?
        movw rr2, #$1000
        mov r0, @rr2
        mov r10, r0
        clr r4
.s:     mov r5, (rr2)+
        addw rr8, rr4
        cmpw rr2, #$2000
        br nz, .s
        ret

t_kernel:                       ; the 24-bit sum of the kernel's 256 KiB
        clr r7
        clr r4
.bank:  di                      ; the BIOS's clock handler may change MMU4
        mov MMU4, r7
        movw rr2, #$8000
.s:     mov r5, (rr2)+
        addw rr8, rr4
        br nc, .n
        inc r10
.n:     cmpw rr2, #$A000
        br nz, .s
        ei
        nop
        inc r7
        cmp r7, #$20
        br nz, .bank
        ret

; ================================================================= DMA
; Load the DMA registers from the ten bytes at rr2; r7 = the last, DMC, not yet written.
dma_setup:
        mov r4, #DMX1
        mov r5, #9
.cp:    mov r6, (rr2)+
        mov (r4)+, r6
        dbnz r5, .cp
        mov r7, @rr2
        ret

t_dma_dark:
        pushw rr2
        call wait_edge
        popw rr2
        bclr LCDC, #7
; Transfers finished in a second. Each masks all but DMA and halts, as the BIOS does.
t_dma:  call dma_setup
        call wait_edge
        clr r10
        movw rr8, #0
.blit:  di
        mov IE0, #$80
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        mov IE1, #CLOCK_ONLY
        clr IE0
        ei
        incw rr8
        br nz, .n
        inc r10
.n:     cmp r6, SECONDS
        br z, .blit
        ret

; Start a full-screen transfer and don't halt: DMC afterwards, and how often this loop ran
; before DMC bit 7 cleared. FFFF: it never did (the emulator waits for a halt); 0001: the CPU
; was stopped.
t_dma_cpu:
        call dma_setup
        di
        clr IE1
        mov DMC, r7
.l:     incw rr8
        br z, .never
        bbs DMC, #7, .l
        br .end
.never: decw rr8
.end:   mov r10, DMC
        clr DMC
        clr IR0
        ei
        ret

; Timer1 interrupts taken in a second (4,882 due) while full-screen transfers run back to
; back with interrupts on. Fewer: requests are lost behind a transfer.
t_dma_irq:
        call dma_setup
        call hook_t1
        mov TM1D, #1
        mov TM1C, #$81
        call wait_edge
        bclr IR1, #6
        mov IE0, #$80
        mov IE1, #$50
.blit:  mov DMC, r7
.h:     halt                    ; any interrupt wakes it; Timer1's always comes
        bbs DMC, #7, .h
        cmp r6, SECONDS
        br z, .blit
        mov IE1, #CLOCK_ONLY
        movw rr0, irqs
        movw rr8, rr0
        ret

; Run the transfer at rr2 once, onto the hidden page, whose first lines read r0 before; then
; copy four of its lines to XBUF, 64 bytes apart, where the CPU can read them.
blit_one:
        push r0
        call dma_setup
        pop r0
        movw rr2, #VRAM1
        mov r1, #160
.fill:  mov (rr2)+, r0
        dbnz r1, .fill
blit_go:
        call dma_once
        movw rr2, #b_read
        call dma_setup
dma_once:
        di
        mov IE0, #$80
        clr IE1
        mov DMC, r7
        halt
        bclr IR0, #7
        clr IE0
        mov IE1, #CLOCK_ONLY
        ei
        ret

        .macro take a, b, c
        mov r0, \a
        mov r10, r0
        mov r0, \b
        mov r8, r0
        mov r0, \c
        mov r9, r0
        ret
        .endm
t_blit1:                        ; the first three bytes of line 0
        mov r0, #$55
        call blit_one
        take XBUF, XBUF + 1, XBUF + 2
t_blit_down:                    ; the first byte of lines 0, 1 and 2
        mov r0, #$55
        call blit_one
        take XBUF, XBUF + 64, XBUF + 128
t_blit_wrap:                    ; line 0's last byte, line 1's first, line 0's first
        mov r0, #$55
        call blit_one
        take XBUF + 39, XBUF + 64, XBUF
t_blit_over:                    ; pens 0 1 2 3 at the start, copied four pixels along
        call dma_setup
        movw rr2, #VRAM1
        mov r0, #$1B
        mov (rr2)+, r0
        mov r0, #$FF
        mov (rr2)+, r0
        clr r0
        mov (rr2)+, r0
        mov (rr2)+, r0
        call blit_go
        take XBUF + 1, XBUF + 2, XBUF + 3

; ================================================================= the UART
; Bytes sent in a second, TM0C = r2 and TM0D = r3: no cable needed, since URTS says when each
; has gone. 10 bits a byte.
t_uart2:
        mov r7, #1              ; write each byte twice: is the second one queued?
        br t_uart.go
t_uart: clr r7
.go:    clr URTC
        mov TM0D, r3
        mov TM0C, r2
        mov URTC, #$14
        mov r5, #$55
        call wait_edge
        clr r10
        movw rr8, #0
.send:  mov URTT, r5
        cmp r7, #0
        br z, .w
        mov URTT, r5
.w:     cmp r6, SECONDS
        br nz, .done
        bbc URTS, #1, .w
        incw rr8
        br .send
.done:  ret

t_uart_pins:                    ; send A5 with the receiver on: URTS, URTR, P3 (TXD joined to RXD?)
        mov TM0D, #7
        mov TM0C, #$80
        mov URTC, #$1C
        mov r5, #$A5
        mov URTT, r5
        call delay
        mov r10, URTS
        mov r8, URTR
        mov r9, P3
        ret

; ================================================================= instruction timing
; Loops of sixteen of an instruction. rr2 = the loop. What it finds: rr0 = 0102, rr2 = where to
; read or write, rr4 = 0003, r7 = 1.
op_vram_dark:
        movw rr4, rr2
        call wait_edge
        bclr LCDC, #7
        movw rr2, #VRAM1
        br op_go
op_vram:
        movw rr4, rr2
        movw rr2, #VRAM1
        br op_go
op_kernel:
        mov MMU4, #0
op_cart:
        movw rr4, rr2
        movw rr2, #$8000
        br op_go
op_iram:                        ; the stack's far end. The write loop puts back what was there
        movw rr4, rr2
        movw rr2, #$0300
        br op_go
op_ram_cart:
        call to_ram
        movw rr2, #$8000
        br op_go
op_ram: call to_ram
        movw rr2, #XBUF
        br op_go
op_run: movw rr4, rr2
        movw rr2, #XBUF
op_go:  movw rr12, rr4
        call wait_edge
        movw rr0, #$0102
        cmpw rr2, #$0300
        br nz, .r
        mov r0, @rr2
.r:     movw rr4, #$0003
        mov r7, #1
        clr r10
        movw rr8, #0
        jmp rr12

to_ram: movw rr4, #XBUF      ; copy the loop at rr2; rr4 = where it is now
        mov r1, #112
.c:     mov r0, (rr2)+
        mov (rr4)+, r0
        dbnz r1, .c
        movw rr4, #XBUF
        ret

        .macro i0 m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        \m
        .endm
        .macro i1 m, a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        \m \a
        .endm
        .macro i2 m, a, b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        \m \a, \b
        .endm
        .macro i3 m, a, b, c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        \m \a, \b, \c
        .endm
        .macro pair0 m, n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        \m
        \n
        .endm
        .macro pair2 m, a, n, b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        \m \a
        \n \b
        .endm
        .macro tail             ; count, and go round until the second changes
        incw rr8
        br nz, .n\@
        inc r10
.n\@:  cmp r6, SECONDS
        br z, .l
        ret
        .endm

just_ret: ret
o_empty:
.l:
        tail
o_nop:
.l:
        i0 nop
        tail
o_movi:
.l:
        i2 mov, r0, #$55
        tail
o_movwi:
.l:
        i2 movw, rr0, #$1234
        tail
o_read:
.l:
        i2 mov, r0, @rr2
        tail
o_write:
.l:
        i2 mov, @rr2, r0
        tail
o_mov:
.l:
        i2 mov, r0, r1
        tail
o_movhi:
.l:
        i2 mov, r14, r15
        tail
o_moviz:
.l:
        i2 mov, r14, #1
        tail
o_movabs:
.l:
        i2 mov, r0, XBUF
        tail
o_movidx:
.l:
        i2 mov, r0, 16(rr2)
        tail
o_movr:
.l:
        i2 mov, r0, @r5
        tail
o_inc:
.l:
        movw rr2, #XBUF
        i2 mov, r0, (rr2)+
        tail
o_movw:
.l:
        i2 movw, rr0, rr2
        tail
o_movwm:
.l:
        i2 movw, rr0, @rr2
        tail
o_movws:
.l:
        i2 movw, @rr2, rr0
        tail
o_add:
.l:
        i2 add, r0, r1
        tail
o_addhi:
.l:
        i2 add, r14, r15
        tail
o_addi:
.l:
        i2 add, r0, #1
        tail
o_addm:
.l:
        i2 add, r0, @rr2
        tail
o_addw:
.l:
        i2 addw, rr0, rr2
        tail
o_addwi:
.l:
        i2 addw, rr0, #1
        tail
o_andw:
.l:
        i2 andw, rr0, rr2
        tail
o_incr:
.l:
        i1 inc, r0
        tail
o_incw:
.l:
        i1 incw, rr0
        tail
o_sll:
.l:
        i1 sll, r0
        tail
o_swap:
.l:
        i1 swap, r0
        tail
o_da:
.l:
        i1 da, r0
        tail
o_mult:
.l:
        i2 mult, rr0, r5
        tail
o_div:
.l:
        i2 div, rr0, rr4
        tail
o_divi:
.l:
        i2 div, rr0, #3
        tail
o_bset:
.l:
        i2 bset, r0, #3
        tail
o_bmov:
.l:
        i3 bmov, BF, r0, #3
        tail
o_movm:
.l:
        i3 movm, r0, #$F0, #1
        tail
o_br:
.l:
        i1 br, $+2
        tail
o_brn:
.l:
        i2 br, f, $+2
        tail
o_jmp:
.l:
        i1 jmp, $+3
        tail
o_jmpn:
.l:
        i2 jmp, f, $+3
        tail
o_dbnz:
.l:
        i2 dbnz, r7, $+2
        tail
o_bbs:
.l:
        i3 bbs, r5, #0, $+3
        tail
o_bbsn:
.l:
        i3 bbs, r5, #7, $+3
        tail
o_call:
.l:
        i1 call, just_ret
        tail
o_push:
.l:
        pair2 push, r0, pop, r0
        tail
o_pushw:
.l:
        pair2 pushw, rr0, popw, rr0
        tail
o_eidi:
.l:
        pair0 di, ei
        tail

; ================================================================= what instructions do
; r10:r8 = the result (r8 alone for a byte), r9 = PS1: C Z S V D H B I. PS1 is set
; first, and loading the operands changes no flags. Interrupts are off until `quiet`.
result8:
        mov r9, PS1
        clr r10
        mov r8, r0
        ret
result16:
        mov r9, PS1
        mov r10, r0
        mov r8, r1
        ret
c_0:
        di
        mov PS1, #$00
        mov r0, #$7F
        adc r0, #1
        jmp result8
c_1:
        di
        mov PS1, #$00
        mov r0, #$80
        adc r0, #$80
        jmp result8
c_2:
        di
        mov PS1, #$00
        movw rr0, #$7FFF
        addw rr0, #1
        jmp result16
c_3:
        di
        mov PS1, #$00
        movw rr0, #$0FFF
        addw rr0, #1
        jmp result16
c_4:
        di
        mov PS1, #$00
        movw rr0, #$000F
        addw rr0, #1
        jmp result16
c_5:
        di
        mov PS1, #$00
        movw rr0, #$FFFF
        andw rr0, #$8000
        jmp result16
c_6:
        di
        mov PS1, #$0C
        mov r0, #$10
        cmp r0, #1
        jmp result8
c_7:
        di
        mov PS1, #$00
        mov r0, #$10
        sub r0, #1
        jmp result8
c_8:
        di
        mov PS1, #$00
        mov r0, #0
        neg r0
        jmp result8
c_9:
        di
        mov PS1, #$00
        mov r0, #$80
        neg r0
        jmp result8
c_10:
        di
        mov PS1, #$00
        mov r0, #$7F
        inc r0
        jmp result8
c_11:
        di
        mov PS1, #$00
        mov r0, #$FF
        inc r0
        jmp result8
c_12:
        di
        mov PS1, #$00
        mov r0, #$80
        dec r0
        jmp result8
c_13:
        di
        mov PS1, #$00
        mov r0, #0
        dec r0
        jmp result8
c_14:
        di
        mov PS1, #$00
        movw rr0, #$7FFF
        incw rr0
        jmp result16
c_15:
        di
        mov PS1, #$00
        mov r0, #$9A
        da r0
        jmp result8
c_16:
        di
        mov PS1, #$00
        mov r0, #$42
        sub r0, #$15
        da r0
        jmp result8
c_17:
        di
        mov PS1, #$00
        mov r0, #$0F
        swap r0
        jmp result8
c_18:
        di
        mov PS1, #$00
        movw rr0, #$0080
        exts rr0
        jmp result16
c_19:
        di
        mov PS1, #$FE
        movw rr0, #$12FF
        mult rr0, #$FF
        jmp result16
c_20:
        di
        mov PS1, #$00
        movw rr0, #$0205
        .db $4D, 3, 1
        jmp result16
c_21:
        di
        mov PS1, #$00
        movw rr0, #$1234
        div rr0, #7
        jmp result16
c_22:
        di
        mov PS1, #$00
        movw rr0, #$1234
        div rr0, #0
        jmp result16
c_23:
        di
        mov PS1, #$00
        movw rr0, #$1234
        movw rr4, #$0007
        div rr0, rr4
        movw rr0, rr4
        jmp result16
c_24:
        di
        mov PS1, #$00
        movw rr4, #$1122
        mov r2, #5
        mov r0, -(r2)
        mov r1, r2
        jmp result16
c_25:
        di
        mov PS1, #$00
        movw rr4, #$0600
        movw rr6, #0
        mov r2, #4
        mov @r2, #$77
        mov r0, r4
        mov r1, r6
        jmp result16
c_26:
        di
        mov PS1, #$00
        mov r0, #$80
        bmov BF, r0, #7
        jmp result8
c_27:
        di
        mov PS1, #$90
        mov r0, #$0F
        btst r0, #$F0
        jmp result8
c_28:
        di
        mov PS1, #$00
        mov r0, #$FE
        push r0
        pop PS1
        jmp result8

; ================================================================= undocumented opcodes
; Each stub holds the opcode and three bytes, one of them `setc`, the rest `nop`; there are
; three stubs, with `setc` in each place, so the carries say how many bytes the opcode took:
; r10 bits 0-2 = `setc` ran at +1, +2, +3 (7: one byte long; 6: two; 4: three). Bit 3: SP
; moved. Bit 4: PS0 changed. r8: how many registers changed (high digit) and the last of them
; (low digit). r9: PS1 after the first stub. rr2 = the stubs.
t_unknown:
        clr r11                 ; the stub
        clr r15                 ; the carries, the latest in bit 7
unk_next:
        movw rr0, rr2
        movw stub, rr0
        push r11
        push r15
        pushw rr2
        di
        movw rr0, SPH
        movw sp_save, rr0
        movw rr14, #$EEFF       ; r0-r15 = 00 11 22 ... FF
        movw rr12, #$CCDD
        movw rr10, #$AABB
        movw rr8, #$8899
        movw rr6, #$6677
        movw rr4, #$4455
        movw rr2, #$2233
        movw rr0, #$0011
        mov PS1, #0
        jmp @stub
unk_back:
        mov regs, r0
        mov r0, PS1
        mov flags, r0
        mov r0, PS0             ; other registers from here, if the opcode changed the bank
        mov PS0, #0
        mov new_ps0, r0
        mov r0, r1
        mov regs + 1, r0
        movw rr0, rr2
        movw regs + 2, rr0
        movw rr0, rr4
        movw regs + 4, rr0
        movw rr0, rr6
        movw regs + 6, rr0
        movw rr0, rr8
        movw regs + 8, rr0
        movw rr0, rr10
        movw regs + 10, rr0
        movw rr0, rr12
        movw regs + 12, rr0
        movw rr0, rr14
        movw regs + 14, rr0
        movw rr4, SPH           ; where the opcode left SP
        movw rr0, sp_save
        movw SPH, rr0
        ei
        popw rr2
        pop r15
        pop r11
        mov r7, flags
        clr r6
        srl r15
        sll r7
        rrc r6
        or r15, r6
        cmp r11, #0
        br nz, .more
        clr r7                  ; the first stub: SP, PS0 and the registers
        cmpw rr0, rr4
        br z, .sp
        bset r7, #3
.sp:    mov r0, new_ps0
        and r0, #$F8
        br z, .ps0
        bset r7, #4
.ps0:   mov diffs, r7
        mov r0, flags
        mov first_ps1, r0
        movw rr4, #regs
        clr r0                  ; the value expected
        clr r1                  ; its number
        clr r7
.cmp:   mov r6, (rr4)+
        cmp r6, r0
        br z, .eq
        add r7, #$10
        and r7, #$F0
        or r7, r1
.eq:    add r0, #$11
        inc r1
        cmp r1, #16
        br nz, .cmp
        mov new_ps0, r7
.more:  addw rr2, #UNK_BYTES
        inc r11
        cmp r11, #3
        jmp nz, unk_next
        swap r15                ; bits 5-7 to 0-2
        srl r15
        and r15, #7
        mov r0, diffs
        or r0, r15
        mov r10, r0
        mov r0, new_ps0
        mov r8, r0
        mov r0, first_ps1
        mov r9, r0
        ret
UNK_BYTES = 7
        .macro unk op
        .db \op, $FC, $FF, $FF
        jmp unk_back
        .db \op, $FF, $FC, $FF
        jmp unk_back
        .db \op, $FF, $FF, $FC
        jmp unk_back
        .endm
u_2D:   unk $2D
u_3D:   unk $3D
u_59:   unk $59
u_F2:   unk $F2
u_F3:   unk $F3
u_F4:   unk $F4
u_F5:   unk $F5
u_F6:   unk $F6
u_F7:   unk $F7

; ================================================================= tables
; Ten bytes each: DMX1 DMY1 DMDX DMDY DMX2 DMY2 DMPL DMBR DMVP DMC. X runs down the screen, so
; a size here is height x width. Everything lands on the hidden page, or in XBUF.
d_8: .db 0, 0, 7, 7, 0, 0, $E4, $12, 2, $83
d_32: .db 0, 0, 31, 31, 0, 0, $E4, $12, 2, $83
d_64: .db 0, 0, 63, 63, 0, 0, $E4, $12, 2, $83
d_full: .db 0, 0, 159, 199, 0, 0, $E4, $12, 2, $83
d_tall: .db 0, 0, 159, 3, 0, 0, $E4, $12, 2, $83
d_wide: .db 0, 0, 3, 159, 0, 0, $E4, $12, 2, $83
d_trans: .db 0, 0, 63, 63, 0, 0, $E4, $12, 2, $82
d_blank: .db 0, 0, 63, 63, 0, 0, $E4, $13, 2, $82
d_sx: .db 1, 0, 63, 63, 0, 0, $E4, $12, 2, $83
d_dx: .db 0, 0, 63, 63, 1, 0, $E4, $12, 2, $83
d_sdx: .db 1, 0, 63, 63, 1, 0, $E4, $12, 2, $83
d_mir: .db 63, 0, 63, 63, 0, 0, $E4, $12, 2, $8B
d_kern: .db 0, 0, 63, 63, 0, 0, $E4, 0, 2, $83
d_vv: .db 0, 0, 159, 199, 0, 0, $E4, 0, 2, $81
d_ev: .db 0, XBUF_LINE, 159, 3, 0, 0, $E4, 0, 2, $85
d_ve: .db 0, 0, 159, 3, 0, XBUF_LINE, $E4, 0, 0, $87
b_trans: .db 0, 0, 7, 0, 0, 0, $1B, $12, 2, $82
b_mir: .db 7, 0, 7, 0, 0, 0, $E4, $12, 2, $8B
b_up: .db 0, 2, 3, 2, 0, 0, $E4, $15, 2, $93
b_dwrap: .db 0, 0, 7, 0, 156, 0, $E4, $14, 2, $83
b_swrap: .db 252, 0, 7, 0, 0, 0, $E4, $15, 2, $83
b_over: .db 0, 0, 11, 0, 4, 0, $E4, 0, 3, $81
b_read: .db 0, 0, 159, 3, 0, XBUF_LINE, $E4, 0, 1, $87    ; the hidden page's lines 0-3 to XBUF

        .macro test fn, arg, label
        .dw \fn, \arg
        .db \label, 0
        .endm
tests:
        test t_cpu, 0, "CPU LOOPS"
        test t_cpu_dark, 0, "CPU LOOPS LCD OFF"
        test t_vblank, 0, "VBLANKS IN 4 S"
        test t_timer1, $80FF, "T1 S0 D=FF"
        test t_timer1, $8101, "T1 S1 D=01"
        test t_timer1, $8110, "T1 S1 D=10"
        test t_timer1, $8100, "T1 S1 D=00"
        test t_timer1, $8201, "T1 S2 D=01"
        test t_timer1, $8701, "T1 S7 D=01"
        test t_timer0, $8110, "T0 S1 D=10"
        test t_t1_reads, 0, "T1 S7 TM1D CHANGES"
        test t_irq_accept, 0, "IR1 IN,AFTER,COUNT"
        test t_irq_masked, 0, "IR1 MASKED,TAKEN,IR1"
        test t_irq_soft, 0, "IR1 W40,W00,SET TAKEN"
        test t_readback, 0, "TM1D DMBR LCDC READ"
        test t_vram_read, 0, "VRAM READ C000 A000"
        test t_unmapped, 0, "READ 0400 0800 0FFF"
        test t_internal, 0, "INT ROM 1ST,SUM"
        test t_kernel, 0, "KERNEL SUM"
        test op_run, o_empty, "LOOP ALONE"
        test op_run, o_nop, "NOP"
        test op_run, o_movi, "MOV R,#N"
        test op_run, o_movwi, "MOVW RR,#NN"
        test op_cart, o_read, "READ CART ROM"
        test op_kernel, o_read, "READ KERNEL ROM"
        test op_run, o_read, "READ EXT RAM"
        test op_iram, o_read, "READ ON-CHIP RAM"
        test op_run, o_write, "WRITE EXT RAM"
        test op_iram, o_write, "WRITE ON-CHIP RAM"
        test op_vram, o_write, "WRITE VRAM"
        test op_vram_dark, o_write, "WRITE VRAM LCD OFF"
        test op_ram, o_empty, "LOOP, CODE IN RAM"
        test op_ram, o_nop, "NOP, CODE IN RAM"
        test op_ram, o_movwi, "MOVW, CODE IN RAM"
        test op_ram_cart, o_read, "RD CART, CODE IN RAM"
        test t_dma, d_8, "DMA ROM 8X8"
        test t_dma, d_32, "DMA ROM 32X32"
        test t_dma, d_64, "DMA ROM 64X64"
        test t_dma, d_full, "DMA ROM 160X200"
        test t_dma_dark, d_full, "  SAME, LCD OFF"
        test t_dma, d_tall, "DMA ROM 160X4"
        test t_dma, d_wide, "DMA ROM 4X160"
        test t_dma, d_trans, "DMA 64X64 TRANSP"
        test t_dma, d_blank, "DMA 64X64 ALL TRANSP"
        test t_dma, d_sx, "DMA 64X64 SRC X+1"
        test t_dma, d_dx, "DMA 64X64 DEST X+1"
        test t_dma, d_sdx, "DMA 64X64 BOTH X+1"
        test t_dma, d_mir, "DMA 64X64 MIRRORED"
        test t_dma, d_kern, "DMA KERNEL 64X64"
        test t_dma, d_vv, "DMA VRAM 160X200"
        test t_dma, d_ev, "DMA EXT>VRAM 160X4"
        test t_dma, d_ve, "DMA VRAM>EXT 160X4"
        test t_dma_cpu, d_full, "CPU LOOPS DURING DMA"
        test t_dma_irq, d_full, "T1 IRQS WHILE DMAING"
        test t_blit1, b_trans, "DMA TRANSP+PALETTE"
        test t_blit1, b_mir, "DMA MIRROR X"
        test t_blit_down, b_up, "DMA SOURCE Y DOWN"
        test t_blit_wrap, b_dwrap, "DMA DEST X PAST 160"
        test t_blit1, b_swrap, "DMA SRC X PAST 256"
        test t_blit_over, b_over, "DMA ONTO ITSELF"
        test t_uart, $8007, "UART BYTES S0 D=07"
        test t_uart, $8010, "UART BYTES S0 D=10"
        test t_uart2, $8007, "UART 2 WRITES D=07"
        test t_uart_pins, 0, "UART URTS URTR P3"
        test op_run, o_mov, "MOV R0,R1"
        test op_run, o_movhi, "MOV R14,R15"
        test op_run, o_moviz, "MOV R14,#N"
        test op_run, o_movabs, "MOV R0,NNNN"
        test op_run, o_movidx, "MOV R0,NNNN(RR2)"
        test op_run, o_movr, "MOV R0,@R5"
        test op_run, o_inc, "MOV R0,(RR2)+ *"
        test op_run, o_movw, "MOVW RR0,RR2"
        test op_run, o_movwm, "MOVW RR0,@RR2"
        test op_run, o_movws, "MOVW @RR2,RR0"
        test op_run, o_add, "ADD R0,R1"
        test op_run, o_addhi, "ADD R14,R15"
        test op_run, o_addi, "ADD R0,#N"
        test op_run, o_addm, "ADD R0,@RR2"
        test op_run, o_addw, "ADDW RR0,RR2"
        test op_run, o_addwi, "ADDW RR0,#NN"
        test op_run, o_andw, "ANDW RR0,RR2"
        test op_run, o_incr, "INC R0"
        test op_run, o_incw, "INCW RR0"
        test op_run, o_sll, "SLL R0"
        test op_run, o_swap, "SWAP R0"
        test op_run, o_da, "DA R0"
        test op_run, o_mult, "MULT RR0,R5"
        test op_run, o_div, "DIV RR0,RR4"
        test op_run, o_divi, "DIV RR0,#3"
        test op_run, o_bset, "BSET R0,#3"
        test op_run, o_bmov, "BMOV BF,R0,#3"
        test op_run, o_movm, "MOVM R0,#M,#N"
        test op_run, o_br, "BR TAKEN"
        test op_run, o_brn, "BR NOT TAKEN"
        test op_run, o_jmp, "JMP TAKEN"
        test op_run, o_jmpn, "JMP NOT TAKEN"
        test op_run, o_dbnz, "DBNZ TAKEN"
        test op_run, o_bbs, "BBS TAKEN"
        test op_run, o_bbsn, "BBS NOT TAKEN"
        test op_run, o_call, "CALL+RET"
        test op_run, o_push, "PUSH+POP"
        test op_run, o_pushw, "PUSHW+POPW"
        test op_run, o_eidi, "DI+EI"
        test c_0, 0, "ADC 7F+01"
        test c_1, 0, "ADC 80+80"
        test c_2, 0, "ADDW 7FFF+0001"
        test c_3, 0, "ADDW 0FFF+0001"
        test c_4, 0, "ADDW 000F+0001"
        test c_5, 0, "ANDW FFFF,8000"
        test c_6, 0, "CMP 10,01 D+H SET"
        test c_7, 0, "SUB 10,01"
        test c_8, 0, "NEG 00"
        test c_9, 0, "NEG 80"
        test c_10, 0, "INC 7F"
        test c_11, 0, "INC FF"
        test c_12, 0, "DEC 80"
        test c_13, 0, "DEC 00"
        test c_14, 0, "INCW 7FFF"
        test c_15, 0, "DA 9A"
        test c_16, 0, "DA AFTER 42-15"
        test c_17, 0, "SWAP 0F"
        test c_18, 0, "EXTS 0080"
        test c_19, 0, "MULT RR0,FF ALL FLAGS"
        test c_20, 0, "MULT R1 (ODD),3"
        test c_21, 0, "DIV 1234/7"
        test c_22, 0, "DIV 1234/0"
        test c_23, 0, "DIV REM IN R4,R5"
        test c_24, 0, "BYTE -(R2)"
        test c_25, 0, "MOV @R2,#77: R4,R6"
        test c_26, 0, "BMOV BF,R0,#7"
        test c_27, 0, "BTST 0F,F0 V+C SET"
        test c_28, 0, "POP TO PS1 BITS"
        test t_lcd, $B02F, "VBL 4 S LCV=2F"
        test t_lcd2, $0F27, "VBL 4 S LCH=0F"
        test t_lcd, $B227, "VBL 4 S LCDC=B2"
        test t_unknown, u_2D, "OPCODE 2D L,REGS,PS1"
        test t_unknown, u_3D, "OPCODE 3D L,REGS,PS1"
        test t_unknown, u_59, "OPCODE 59 L,REGS,PS1"
        test t_unknown, u_F2, "OPCODE F2 L,REGS,PS1"
        test t_unknown, u_F3, "OPCODE F3 L,REGS,PS1"
        test t_unknown, u_F4, "OPCODE F4 L,REGS,PS1"
        test t_unknown, u_F5, "OPCODE F5 L,REGS,PS1"
        test t_unknown, u_F6, "OPCODE F6 L,REGS,PS1"
        test t_unknown, u_F7, "OPCODE F7 L,REGS,PS1"
        test t_touch, $0850, "TOUCH X=008 Y=080"
        test t_touch, $2850, "TOUCH X=040 Y=080"
        test t_touch, $4850, "TOUCH X=072 Y=080"
        test t_touch, $6450, "TOUCH X=100 Y=080"
        test t_touch, $8450, "TOUCH X=132 Y=080"
        test t_touch, $A450, "TOUCH X=164 Y=080"
        test t_touch, $C050, "TOUCH X=192 Y=080"
        test t_touch, $6408, "TOUCH X=100 Y=008"
        test t_touch, $6420, "TOUCH X=100 Y=032"
        test t_touch, $6438, "TOUCH X=100 Y=056"
        test t_touch, $6468, "TOUCH X=100 Y=104"
        test t_touch, $6480, "TOUCH X=100 Y=128"
        test t_touch, $6494, "TOUCH X=100 Y=148"
ROWS_SAFE = 132
ROWS_RISKY = ROWS_SAFE + 12
ROWS_ALL = ROWS_RISKY + 13
        .if ROWS_ALL > MAX_ROWS
        .error "more rows than results"
        .endif
