; Particles (phase 24; docs/engine.md, Particles): sparks, smoke, dust and weather, drawn by
; the engine without spending actors, in a game built with PARTICLES.
;
; Assembled on its own at 6000 in a memory bank of its own (the particle bank), which the
; engine maps at MMU3 to run it: through the farcalls of pa_boot (boot), pa_scene (a scene's
; start), pa_tick (update, each tick), pa_forget, pa_restore and pa_draw (draw_page) and pa_op
; (op_part). From here, call only engine routines below $6000 (bank $20), and name no engine
; table: the effects (pa_fx) and their frames (pa_frames) follow this file in the bank, made
; by the compiler. crates/gc-studio/tests/layout.rs checks it.
;
; A particle is a record in the pool (ram.s, P_*): where it is (8.8 on a 16-bit world), its
; speed, its life and frame. Each tick (pa_tick) it loses a tick of life, its speed loses a
; share to drag, gravity is added to its speed down, and it moves; it ends when its life does
; or it leaves the scene. It is drawn as the actors are (pa_draw): a blit onto the back page,
; its rectangle kept for that page and restored from the background (pa_restore) before
; anything is drawn there again. The arithmetic is gc_studio::particles' too, step for step,
; so the editor's preview shows what the console does.

; An effect (pa_fx, PE_SIZE bytes):
PE_COUNT = 0                    ; particles a burst makes
PE_DX = 1                       ; where they start, from the point or the actor's middle (signed)
PE_DY = 2
PE_DIR = 3                      ; the direction (0-31: 0 up, 8 right, 16 down, 24 left)
PE_SPREAD = 4                   ; directions either side picked from (0-32)
PE_SPEED = 5                    ; the slowest speed, 8.8 pixels a tick (word)
PE_SPAN = 7                     ; the fastest less the slowest (word)
PE_GRAV = 9                     ; added to the speed down each tick, 8.8 signed (word)
PE_DRAG = 11                    ; 0: none, else the speed loses itself >> this each tick
PE_LIFE = 12                    ; the shortest life in ticks (1-255)
PE_LSPAN = 13                   ; the longest less the shortest (0-254)
PE_FLAGS = 14                   ; PF_*
PE_NFR = 15                     ; its frames (1-255)
PE_FT = 16                      ; ticks each frame shows (1-255)
PE_FR = 17                      ; its first frame in pa_frames
PE_SIZE = 18
PF_WALLS = $03                  ; at walls: 0 pass, 1 stop, 2 bounce (milestone 2)
PF_BEHIND = $04                 ; drawn behind the actors, not above them
PF_RUN = $08                    ; moves while the game is paused or the text box is open
; A frame (pa_frames, 8 bytes): its image bank, or 0 for a square, then x and y in the sheet
; (a square's: its pen map, then 0), w, h (1-8), and the offset from the particle's place to
; its top-left (signed), and a byte of padding.

; At boot (F400 is battery RAM: whatever was left there).
pa_boot:
        movw rr0, #pa_ram
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #pa_end
        br nz, .clr
        ret

; At a scene's start (the screen is drawn afresh): no particles, and the generator from its seed.
; Keeps every register (scene_start goes on with its own).
pa_scene:
        pushw rr0
        push r2
        movw rr0, #pa_pool
        clr r2
.clr:   mov (rr0)+, r2
        cmpw rr0, #pa_pool + P_SIZE * PA_MAX
        br nz, .clr
        mov pa_alive, r2
        movw rr0, #PA_SEED
        movw pa_rng, rr0
        pop r2
        popw rr0
        ret

; PART (op_part, engine.s): r7 = which, r9 = the effect, rr0 and rr2 = the place in the world
; (0 and 1: a burst there). Keeps r5, r6, rr12 and rr14.
pa_op:
        cmp r7, #2
        br nc, .out
        call pa_burst
.out:   ret

; A burst of effect r9 at world rr0, rr2: its PE_COUNT particles, each in a free record; with
; none free, the rest are dropped (pa_drop).
pa_burst:
        pushw rr10
        pushw rr12
        mov r4, r9
        mov pa_fxn, r4
        call fx_ptr
        movw pa_y, rr2          ; (add_signed uses r3)
        mov r4, PE_DX(rr12)
        call add_signed
        movw pa_x, rr0
        movw rr0, pa_y
        mov r4, PE_DY(rr12)
        call add_signed
        movw pa_y, rr0
        mov r0, PE_COUNT(rr12)
        mov pa_n, r0
.p:     mov r0, pa_n
        cmp r0, #0
        br z, .done
        dec r0
        mov pa_n, r0
        call pa_free
        br nc, .make
        movw rr0, pa_drop       ; the pool is full: dropped
        incw rr0
        movw pa_drop, rr0
        br .p
.make:  call pa_make
        mov r0, pa_alive
        inc r0
        mov pa_alive, r0
        br .p
.done:  popw rr12
        popw rr10
        ret

; rr10 = a free record, carry clear; or carry set if there is none.
pa_free:
        movw rr10, #pa_pool
        mov r2, #PA_MAX
.f:     mov r0, P_LIFE(rr10)
        cmp r0, #0
        br z, .yes
        addw rr10, #P_SIZE
        dbnz r2, .f
        setc
        ret
.yes:   clrc
        ret

; A particle of the effect at rr12 (pa_fxn) at pa_x, pa_y, in the record at rr10 (its
; rectangles are left for pa_restore). Three random bytes, in this order: its life, its
; direction, its speed.
pa_make:
        call pa_rand            ; life = PE_LIFE + (rnd * (PE_LSPAN + 1)) >> 8
        mov r0, PE_LSPAN(rr12)
        inc r0
        clr r8
        mov r9, r1
        mult rr8, r0
        mov r0, PE_LIFE(rr12)
        add r0, r8
        mov P_LIFE(rr10), r0
        mov r0, pa_fxn
        mov P_FX(rr10), r0
        clr r0
        mov P_FRAME(rr10), r0
        mov P_XF(rr10), r0
        mov P_YF(rr10), r0
        mov r0, PE_FT(rr12)
        mov P_FT(rr10), r0
        movw rr0, pa_x
        mov P_XH(rr10), r0
        mov P_XL(rr10), r1
        movw rr0, pa_y
        mov P_YH(rr10), r0
        mov P_YL(rr10), r1
        call pa_rand            ; direction = PE_DIR + (rnd * (2 * PE_SPREAD + 1)) >> 8 - PE_SPREAD
        mov r0, PE_SPREAD(rr12)
        mov r2, r0
        sll r0
        inc r0
        clr r8
        mov r9, r1
        mult rr8, r0
        mov r0, PE_DIR(rr12)
        add r0, r8
        sub r0, r2
        and r0, #31
        mov pa_t, r0
        call pa_rand            ; speed = PE_SPEED + (rnd * PE_SPAN) >> 8
        mov r2, r1
        clr r8
        mov r9, r2
        mov r0, PE_SPAN+1(rr12)
        mult rr8, r0
        mov r4, r8
        clr r8
        mov r9, r2
        mov r0, PE_SPAN(rr12)
        mult rr8, r0
        add r9, r4
        adc r8, #0
        movw rr2, PE_SPEED(rr12)
        addw rr2, rr8
        mov r0, pa_t            ; the speed in that direction, each way
        clr r8
        mov r9, r0
        mov r4, pa_vx(rr8)
        call pa_scale
        movw P_VX(rr10), rr0
        mov r4, pa_vy(rr8)
        call pa_scale
        movw P_VY(rr10), rr0
        ret

; rr0 = rr2 (unsigned) * r4 (signed) >> 7. Keeps rr2 and rr8. Uses r4 and r7.
pa_scale:
        pushw rr8
        mov r7, r4
        bbc r4, #7, .p
        neg r4
.p:     clr r0                  ; the low byte's product
        mov r1, r3
        mult rr0, r4
        clr r8                  ; the high byte's, a byte up
        mov r9, r2
        mult rr8, r4
        add r9, r0              ; r8:r9:r1, the 24-bit product
        adc r8, #0
        sll r1                  ; >> 7
        rlc r9
        rlc r8
        movw rr0, rr8
        bbc r7, #7, .done
        com r0
        com r1
        incw rr0
.done:  popw rr8
        ret

; r1 = the next random byte: the particles' generator, a 16-bit Galois LFSR (taps $B400, as
; the engine's random), its low byte. Uses r0.
pa_rand:
        movw rr0, pa_rng
        srl r0
        rrc r1
        br nc, .k
        xor r0, #$B4
.k:     movw pa_rng, rr0
        ret

; rr12 = effect r9's entry.
fx_ptr: clr r12
        mov r13, r9
        mult rr12, #PE_SIZE
        addw rr12, #pa_fx
        ret

; One tick (update): every particle alive moves, unless the game is paused or the text box is
; open and its effect doesn't run through them. pa_alive counts them again.
pa_tick:
        push r5
        push r6
        pushw rr10
        pushw rr12
        clr r6
        movw rr10, #pa_pool
        mov r5, #PA_MAX
.p:     mov r0, P_LIFE(rr10)
        cmp r0, #0
        br z, .next
        mov r0, P_FX(rr10)
        mov r9, r0
        call fx_ptr
        mov r0, PE_FLAGS(rr12)
        bbs r0, #3, .run        ; PF_RUN
        mov r0, menu_open
        cmp r0, #2
        br z, .alive
        mov r0, text_open
        cmp r0, #0
        br nz, .alive
.run:   mov r0, P_LIFE(rr10)
        dec r0
        mov P_LIFE(rr10), r0
        br z, .next             ; its life is over
        call pa_move
        mov r0, P_LIFE(rr10)
        cmp r0, #0
        br z, .next             ; it left the scene
.alive: inc r6
.next:  addw rr10, #P_SIZE
        dec r5
        br nz, .p
        mov pa_alive, r6
        popw rr12
        popw rr10
        pop r6
        pop r5
        ret

; Move the particle at rr10 (its effect at rr12) a tick: drag, gravity, the move, its frame.
pa_move:
        mov r4, PE_DRAG(rr12)
        cmp r4, #0
        br z, .grav
        movw rr0, P_VX(rr10)
        call pa_drag
        movw P_VX(rr10), rr0
        movw rr0, P_VY(rr10)
        call pa_drag
        movw P_VY(rr10), rr0
.grav:  movw rr0, P_VY(rr10)
        movw rr2, PE_GRAV(rr12)
        addw rr0, rr2
        movw P_VY(rr10), rr0
        movw rr0, P_VX(rr10)    ; across: x (24 bits) + vx
        clr r2
        bbc r0, #7, .xs
        com r2
.xs:    mov r3, P_XF(rr10)
        add r3, r1
        mov P_XF(rr10), r3
        mov r3, P_XL(rr10)
        adc r3, r0
        mov P_XL(rr10), r3
        mov r3, P_XH(rr10)
        adc r3, r2
        mov P_XH(rr10), r3
        movw rr0, P_VY(rr10)    ; down
        clr r2
        bbc r0, #7, .ys
        com r2
.ys:    mov r3, P_YF(rr10)
        add r3, r1
        mov P_YF(rr10), r3
        mov r3, P_YL(rr10)
        adc r3, r0
        mov P_YL(rr10), r3
        mov r3, P_YH(rr10)
        adc r3, r2
        mov P_YH(rr10), r3
        mov r0, P_XH(rr10)      ; out of the scene (left or above it too: unsigned): it ends
        mov r1, P_XL(rr10)
        movw rr2, scene_w
        cmpw rr0, rr2
        br nc, .out
        mov r0, P_YH(rr10)
        mov r1, P_YL(rr10)
        movw rr2, scene_h
        cmpw rr0, rr2
        br nc, .out
        mov r0, P_FT(rr10)      ; its frame: the next after PE_FT ticks, the last kept
        dec r0
        br nz, .ft
        mov r1, P_FRAME(rr10)
        inc r1
        mov r2, PE_NFR(rr12)
        cmp r1, r2
        br nc, .last
        mov P_FRAME(rr10), r1
.last:  mov r0, PE_FT(rr12)
.ft:    mov P_FT(rr10), r0
        ret
.out:   clr r0
        mov P_LIFE(rr10), r0
        ret

; rr0 -= rr0 >> r4 (arithmetic). Uses rr2 and r7.
pa_drag:
        movw rr2, rr0
        mov r7, r4
.s:     sra r2
        rrc r3
        dbnz r7, .s
        subw rr0, rr2
        ret

; rr12 = the rectangle of the record at rr10 for the back page. Uses r4.
pa_rect:
        movw rr12, rr10
        addw rr12, #P_R0
        mov r4, back_page
        cmp r4, #0
        br z, .p0
        addw rr12, #P_R1 - P_R0
.p0:    ret

; draw_page, the page drawn afresh: the particles' rectangles on it are forgotten.
pa_forget:
        push r5
        pushw rr10
        pushw rr12
        movw rr10, #pa_pool
        mov r5, #PA_MAX
        clr r0
.f:     call pa_rect
        mov 2(rr12), r0
        addw rr10, #P_SIZE
        dbnz r5, .f
        popw rr12
        popw rr10
        pop r5
        ret

; draw_page, after the actors' restores: each rectangle a particle left on this page, the
; background again (not under the text box, which keeps it), with the printed text there
; marked to be drawn again.
pa_restore:
        push r5
        pushw rr10
        pushw rr12
        movw rr10, #pa_pool
        mov r5, #PA_MAX
.r:     call pa_rect
        mov r2, 2(rr12)
        cmp r2, #0
        br z, .next
        mov r0, 0(rr12)
        mov r1, 1(rr12)
        mov r3, r2
        and r3, #$0F
        swap r2
        and r2, #$0F
        mov r4, r3
        call under_box
        cmp r4, #0
        br nz, .next
        clr r4
        mov 2(rr12), r4
        call pt_mark
        call bg_blit
.next:  addw rr10, #P_SIZE
        dec r5
        br nz, .r
        popw rr12
        popw rr10
        pop r5
        ret

; draw_page: the particles alive of one layer (r0: 0 above the actors, PF_BEHIND behind them)
; on the back page, each cut at the screen's edges and the view's, its rectangle kept.
pa_draw:
        push r5
        push r6
        pushw rr10
        pushw rr12
        mov r6, r0
        movw rr10, #pa_pool
        mov r5, #PA_MAX
.p:     mov r0, P_LIFE(rr10)
        cmp r0, #0
        jmp z, .next
        mov r0, P_FX(rr10)
        mov r9, r0
        call fx_ptr
        mov r0, PE_FLAGS(rr12)
        and r0, #PF_BEHIND
        cmp r0, r6
        jmp nz, .next
        mov r0, PE_FR(rr12)     ; its frame: pa_frames + 8 * (PE_FR + P_FRAME)
        mov r1, P_FRAME(rr10)
        add r0, r1
        clr r8
        mov r9, r0
        sll r9
        rlc r8
        sll r9
        rlc r8
        sll r9
        rlc r8
        addw rr8, #pa_frames
        movw rr12, rr8
        mov r0, P_XH(rr10)      ; across: x + dx - the camera's x
        mov r1, P_XL(rr10)
        mov r4, 5(rr12)
        call add_signed
        sub r1, cam_x+1
        sbc r0, cam_x
        mov r2, 3(rr12)
        mov r3, #SCREEN_W
        call clip
        cmp r2, #0
        jmp z, .next
        mov pa_dr, r0
        mov pa_dr+2, r2
        mov r4, 1(rr12)
        add r4, r1
        mov pa_dr+4, r4
        mov r0, P_YH(rr10)      ; down: in the view, cut at its top and bottom
        mov r1, P_YL(rr10)
        mov r4, 6(rr12)
        call add_signed
        sub r1, view_cy+1
        sbc r0, view_cy
        mov r2, 4(rr12)
        mov r3, view_h
        call clip
        cmp r2, #0
        jmp z, .next
        add r0, view_y0
        mov pa_dr+1, r0
        mov pa_dr+3, r2
        mov r4, 2(rr12)
        add r4, r1
        mov pa_dr+5, r4
        pushw rr12              ; the frame
        call pa_rect
        mov r0, 2(rr12)         ; its old rectangle wasn't restored: leave it
        cmp r0, #0
        jmp nz, .skip
        mov r1, pa_dr+1
        mov r4, pa_dr+3
        call under_box
        cmp r4, #0
        jmp nz, .skip
        mov r0, pa_dr
        mov 0(rr12), r0
        mov r0, pa_dr+1
        mov 1(rr12), r0
        mov r0, pa_dr+2
        swap r0
        mov r1, pa_dr+3
        or r0, r1
        mov 2(rr12), r0
        mov r1, pa_dr+1         ; printed text there is drawn again, over it
        mov r3, pa_dr+3
        call pt_mark
        popw rr12
        mov r0, 0(rr12)         ; its image bank, or 0: a square
        cmp r0, #0
        br nz, .pic
        mov r0, bg_bank         ; any picture, every pen mapped to the square's shade
        mov DMBR, r0
        clr r0
        mov DMY1, r0
        mov DMX1, r0
        mov r4, 1(rr12)
        mov r7, #DMC_OPAQUE
        br .blit
.pic:   mov DMBR, r0
        mov r0, pa_dr+4
        mov DMY1, r0
        mov r0, pa_dr+5
        mov DMX1, r0
        mov r4, #PALETTE
        mov r7, #DMC_TRANSPARENT
.blit:  call pal_fx
        mov DMPL, r4
        mov r0, pa_dr+2
        dec r0
        mov DMDY, r0
        mov r0, pa_dr+3
        dec r0
        mov DMDX, r0
        mov r0, pa_dr
        mov DMY2, r0
        mov r0, pa_dr+1
        mov DMX2, r0
        mov r0, bl_page
        mov DMVP, r0
        call dma_go
        br .next
.skip:  popw rr12
.next:  addw rr10, #P_SIZE
        dec r5
        jmp nz, .p
        popw rr12
        popw rr10
        pop r6
        pop r5
        ret

; The 32 directions (0 up, clockwise): the speed across and down, in 1/127ths.
pa_vx:  .db 0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49, 25
        .db 0, -25, -49, -71, -90, -106, -117, -125, -127, -125, -117, -106, -90, -71, -49, -25
pa_vy:  .db -127, -125, -117, -106, -90, -71, -49, -25, 0, 25, 49, 71, 90, 106, 117, 125
        .db 127, 125, 117, 106, 90, 71, 49, 25, 0, -25, -49, -71, -90, -106, -117, -125

particles_end:
