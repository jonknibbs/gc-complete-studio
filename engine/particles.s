; Particles (phase 24; docs/engine.md, Particles): sparks, smoke, dust and weather, drawn by
; the engine without spending actors, in a game built with PARTICLES.
;
; Assembled on its own at 6000 in a memory bank of its own (the particle bank), which the
; engine maps at MMU3 to run it: through the farcalls of pa_boot (boot), pa_scene (a scene's
; start), pa_tick (update, each tick), pa_forget, pa_restore and pa_draw (draw_page) and pa_op
; (op_part) and pa_gone (remove_actor). From here, call only engine routines below $6000 (bank $20), and name no engine
; table: the effects (pa_fx) and their frames (pa_frames) follow this file in the bank, made
; by the compiler. crates/gc-studio/tests/layout.rs checks it.
;
; A particle is a record in the pool (ram.s, P_*): where it is (8.8 on a 16-bit world), its
; speed, its life and frame. Each tick (pa_tick) it loses a tick of life, its speed loses a
; share to drag, gravity is added to its speed down, and it moves; it ends when its life does
; or it leaves the scene, or at a wall if its effect says so, or it turns back there. An
; emitter (ram.s, EM_*) makes a burst every so many ticks, where it is or where its actor is.
; A particle is drawn as the actors are (pa_draw): a blit onto the back page,
; its rectangle kept for that page and restored from the background (pa_restore) before
; anything is drawn there again. The arithmetic is gc_studio::particles' too, step for step,
; so the editor's preview shows what the console does.

; An effect (pa_fx, PE_SIZE bytes):
PE_COUNT = 0                    ; particles a burst makes
PE_DIR = 1                      ; the direction (0-31: 0 up, 8 right, 16 down, 24 left)
PE_SPREAD = 2                   ; directions either side picked from (0-32)
PE_SPEED = 3                    ; the slowest speed, 8.8 pixels a tick (word)
PE_SPAN = 5                     ; the fastest less the slowest (word)
PE_GRAV = 7                     ; added to the speed down each tick, 8.8 signed (word)
PE_DRAG = 9                     ; 0: none, else the speed loses itself >> this each tick
PE_LIFE = 10                    ; the shortest life in ticks (1-255)
PE_LSPAN = 11                   ; the longest less the shortest (0-254)
PE_FLAGS = 12                   ; PF_*
PE_NFR = 13                     ; its frames (1-255)
PE_FT = 14                      ; ticks each frame shows (1-255)
PE_FR = 15                      ; its first frame in pa_frames
PE_DX = 16                      ; where they start: the top-left (signed words, from the point,
PE_DY = 18                      ;   the actor's middle or the view's) of a box PE_W by PE_H
PE_W = 20                       ;   (both 0: all of them right there)
PE_H = 21
PE_EVERY = 22                   ; an emitter's: ticks from a burst to the next (1-255)
PE_TOTAL = 23                   ;   and its bursts in all (word, 0: for ever)
PE_SIZE = 25
PF_STOP = $01                   ; it ends in a wall
PF_BOUNCE = $02                 ; it turns back at a wall
PF_BEHIND = $04                 ; drawn behind the actors, not above them
PF_RUN = $08                    ; moves while the game is paused or the text box is open
PF_TOP = $10                    ; weather: they start along the view's top, stay in the view
                                ;   across (round from one side to the other as the camera
                                ;   moves) and end below it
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

; At a scene's start (the screen is drawn afresh): no particles or emitters, and the generator
; from its seed.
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
        movw rr0, #pa_em
.clre:  mov (rr0)+, r2          ; and no landing (pa_land, pa_air)
        cmpw rr0, #pa_end
        br nz, .clre
        movw rr0, #PA_SEED
        movw pa_rng, rr0
        pop r2
        popw rr0
        ret

; PART (op_part, engine.s; vm.s, OP_PART): r7 = which, r9 = the effect, rr0 and rr2 = the
; place in the world (0, 1, 3 and 4), rr10 = the actor (1, 4 and 6). Keeps r5, r6, rr12, rr14.
pa_op:
        cmp r7, #2
        jmp c, pa_burst
        br z, .touch
        cmp r7, #5
        br z, pa_stop
        cmp r7, #6
        br z, pa_stop
        cmp r7, #8
        br z, .land
        cmp r7, #7
        jmp nz, pa_emit
        movw rr0, #0            ; weather: its effect starts at the view's top, wherever it is
        movw rr2, #0
        jmp pa_emit
.land:  inc r9
        mov r0, r9
        mov pa_land, r0
        ret
.touch: movw rr2, #pa_tx        ; the middle of the cell last touched, moved by the camera
        mov r0, touch_col
        add r3, r0
        adc r2, #0
        mov r1, @rr2
        clr r0
        movw rr2, cam_x
        addw rr0, rr2
        pushw rr0
        mov r1, touch_row       ; rows of 16
        swap r1
        add r1, #8
        clr r0
        movw rr2, cam_y
        addw rr0, rr2
        movw rr2, rr0
        popw rr0
        jmp pa_burst

; Stop the emitters of effect r9 ($FF: of any), all of them or (r7 = 6) those following the
; actor at rr10. Uses rr0-rr2, r4, r9 and rr10.
pa_stop:
        movw rr2, rr10
        inc r9                  ; as EM_FX; 0: any
        movw rr10, #pa_em
        mov r4, #EM_MAX
.e:     cmp r9, #0
        br z, .any
        mov r0, EM_FX(rr10)
        cmp r0, r9
        br nz, .next
.any:   cmp r7, #6
        br nz, .stop
        movw rr0, EM_ACT(rr10)
        cmpw rr0, rr2
        br nz, .next
.stop:  clr r0
        mov EM_FX(rr10), r0
.next:  addw rr10, #EM_SIZE
        dbnz r4, .e
        ret

; remove_actor: the emitters following the actor at rr10 stop. Uses r4, r7 and r9.
pa_gone:
        pushw rr0
        pushw rr2
        pushw rr10
        mov r9, #$FF
        mov r7, #6
        call pa_stop
        popw rr10
        popw rr2
        popw rr0
        ret

; Start an emitter of effect r9 at world rr0, rr2; following the actor at rr10 if r7 is 4. One
; already there (the same effect, actor and place) starts again; with none free, nothing.
pa_emit:
        push r6
        movw pa_y, rr2
        movw pa_x, rr0
        movw rr2, #0
        cmp r7, #4
        br nz, .act
        mov r2, A_XH(rr10)      ; its place from the actor's
        mov r3, A_X(rr10)
        subw rr0, rr2
        movw pa_x, rr0
        movw rr0, pa_y
        mov r2, A_YH(rr10)
        mov r3, A_Y(rr10)
        subw rr0, rr2
        movw pa_y, rr0
        movw rr2, rr10
.act:   movw pa_dr, rr2
        inc r9
        movw rr6, #0            ; a free one, if there is
        movw rr10, #pa_em
        mov r4, #EM_MAX
.s:     mov r0, EM_FX(rr10)
        cmp r0, #0
        br z, .free
        cmp r0, r9
        br nz, .n
        movw rr0, EM_ACT(rr10)
        movw rr2, pa_dr
        cmpw rr0, rr2
        br nz, .n
        movw rr0, EM_X(rr10)
        movw rr2, pa_x
        cmpw rr0, rr2
        br nz, .n
        movw rr0, EM_Y(rr10)
        movw rr2, pa_y
        cmpw rr0, rr2
        br z, .have
        br .n
.free:  cmpw rr6, #0
        br nz, .n
        movw rr6, rr10
.n:     addw rr10, #EM_SIZE
        dbnz r4, .s
        movw rr10, rr6
        cmpw rr10, #0
        br z, .out
.have:  mov r0, r9
        mov EM_FX(rr10), r0
        movw rr0, pa_dr
        movw EM_ACT(rr10), rr0
        movw rr0, pa_x
        movw EM_X(rr10), rr0
        movw rr0, pa_y
        movw EM_Y(rr10), rr0
        mov r0, #1              ; its first burst at the next tick
        mov EM_T(rr10), r0
        pushw rr12
        dec r9
        call fx_ptr
        movw rr0, PE_TOTAL(rr12)
        movw EM_LEFT(rr10), rr0
        popw rr12
.out:   pop r6
        ret

; A burst of effect r9 at world rr0, rr2: its PE_COUNT particles, each in a free record; with
; none free, the rest are dropped (pa_drop).
pa_burst:
        pushw rr10
        pushw rr12
        mov r4, r9
        mov pa_fxn, r4
        call fx_ptr
        mov r4, PE_FLAGS(rr12)
        bbc r4, #4, .at         ; PF_TOP: from the view's top-left
        call pa_top
        movw rr2, rr0
        movw rr0, cam_x
.at:    movw pa_y, rr2
        movw rr2, PE_DX(rr12)
        addw rr0, rr2
        movw pa_x, rr0
        movw rr0, pa_y
        movw rr2, PE_DY(rr12)
        addw rr0, rr2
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

; rr0 = the world row at the view's top. Uses nothing else.
pa_top: movw rr0, cam_y
        add r1, view_y0
        adc r0, #0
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
; rectangles are left for pa_restore). Its random bytes, in this order: where in the box, across
; and down, if the effect has one; then its life, its direction, its speed.
pa_make:
        movw rr0, pa_x
        mov P_XH(rr10), r0
        mov P_XL(rr10), r1
        movw rr0, pa_y
        mov P_YH(rr10), r0
        mov P_YL(rr10), r1
        movw rr2, PE_W(rr12)    ; r2 = the box's w, r3 = its h
        cmpw rr2, #0
        br z, .life
        call pa_rand            ; x += (rnd * w) >> 8
        clr r8
        mov r9, r1
        mult rr8, r2
        mov r0, P_XL(rr10)
        add r0, r8
        mov P_XL(rr10), r0
        mov r0, P_XH(rr10)
        adc r0, #0
        mov P_XH(rr10), r0
        call pa_rand            ; y += (rnd * h) >> 8
        clr r8
        mov r9, r1
        mult rr8, r3
        mov r0, P_YL(rr10)
        add r0, r8
        mov P_YL(rr10), r0
        mov r0, P_YH(rr10)
        adc r0, #0
        mov P_YH(rr10), r0
.life:  call pa_rand            ; life = PE_LIFE + (rnd * (PE_LSPAN + 1)) >> 8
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
; open and its effect doesn't run through them. pa_alive counts them again. Then the emitters,
; held the same way. The collision grid is at MMU4 (update).
pa_tick:
        push r5
        push r6
        pushw rr10
        pushw rr12
        clr r1
        mov r0, menu_open
        cmp r0, #2
        br nz, .text
        inc r1
.text:  mov r0, text_open
        or r1, r0
        mov pa_held, r1
        clr r6
        movw rr10, #pa_pool
        mov r5, #PA_MAX
.p:     mov r0, P_LIFE(rr10)
        cmp r0, #0
        br z, .next
        mov r0, P_FX(rr10)
        mov r9, r0
        call fx_ptr
        mov r0, pa_held
        cmp r0, #0
        br z, .run
        mov r0, PE_FLAGS(rr12)
        bbc r0, #3, .alive      ; PF_RUN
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
        movw rr10, #pa_em
        mov r5, #EM_MAX
.e:     mov r0, EM_FX(rr10)
        cmp r0, #0
        br z, .enext
        call pa_emitter
.enext: addw rr10, #EM_SIZE
        dbnz r5, .e
        call pa_lands
        popw rr12
        popw rr10
        pop r6
        pop r5
        ret

; A platformer scene's landing effect (pa_land): a burst at the player's feet as they come
; down to something solid after LAND_AIR ticks or more in the air (a step down is no landing,
; nor is a ladder). Uses rr0-rr2, r4, r9 and rr10.
pa_lands:
        mov r0, pa_land
        cmp r0, #0
        br z, .ret
        mov r1, pa_air
        movw rr10, #actors      ; the player
        mov r2, A_CLIMB(rr10)
        cmp r2, #0
        br nz, .zero
        mov r2, A_GROUND(rr10)
        cmp r2, #0
        br nz, .down
        inc r1
        br z, .ret              ; 255 stays
        mov pa_air, r1
.ret:   ret
.down:  cmp r1, #LAND_AIR
        br c, .zero
        dec r0
        mov r9, r0
        mov r0, A_XH(rr10)
        mov r1, A_X(rr10)
        mov r2, A_YH(rr10)
        mov r3, A_Y(rr10)
        call pa_burst
.zero:  clr r0
        mov pa_air, r0
        ret

; A tick of the emitter at rr10: a burst when its time comes. It stops when its bursts run out
; or its actor is gone, and waits while its actor is hidden. Keeps r5 and rr10.
pa_emitter:
        mov r0, EM_FX(rr10)
        dec r0
        mov r9, r0
        call fx_ptr
        mov r0, pa_held
        cmp r0, #0
        br z, .run
        mov r0, PE_FLAGS(rr12)
        bbc r0, #3, .out        ; PF_RUN
.run:   movw rr8, EM_ACT(rr10)
        cmpw rr8, #0
        br z, .time
        mov r0, A_FLAGS(rr8)
        bbc r0, #0, .end        ; F_ACTIVE
        bbc r0, #1, .out        ; F_VISIBLE
.time:  mov r0, EM_T(rr10)
        dec r0
        mov EM_T(rr10), r0
        br nz, .out
        mov r0, PE_EVERY(rr12)
        mov EM_T(rr10), r0
        movw rr2, EM_X(rr10)
        cmpw rr8, #0
        br z, .x
        mov r0, A_XH(rr8)
        mov r1, A_X(rr8)
        addw rr2, rr0
.x:     pushw rr2
        movw rr2, EM_Y(rr10)
        cmpw rr8, #0
        br z, .y
        mov r0, A_YH(rr8)
        mov r1, A_Y(rr8)
        addw rr2, rr0
.y:     popw rr0
        mov r4, EM_FX(rr10)
        dec r4
        mov r9, r4
        call pa_burst
        movw rr0, EM_LEFT(rr10)
        cmpw rr0, #0            ; for ever
        br z, .out
        decw rr0
        movw EM_LEFT(rr10), rr0
        cmpw rr0, #0
        br nz, .out
.end:   clr r0
        mov EM_FX(rr10), r0
.out:   ret

; Move the particle at rr10 (its effect at rr12) a tick: drag, gravity, the move across, then
; down (turning back at a wall, each way of its own), and its frame.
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
        movw rr8, rr10          ; across
        addw rr8, #P_XH
        movw rr0, P_VX(rr10)
        call pa_add
        mov r4, PE_FLAGS(rr12)
        bbc r4, #1, .top        ; PF_BOUNCE
        call pa_solid
        br nz, .top
        movw rr0, P_VX(rr10)
        call pa_neg
        movw P_VX(rr10), rr0
        movw rr8, rr10
        addw rr8, #P_XH
        call pa_add             ; back where it was
.top:   mov r4, PE_FLAGS(rr12)
        bbc r4, #4, .down       ; PF_TOP: round the view's sides
        mov r0, P_XH(rr10)
        mov r1, P_XL(rr10)
        movw rr2, cam_x
        subw rr0, rr2
        movw rr2, #SCREEN_W
        bbs r0, #7, .round
        cmpw rr0, #SCREEN_W
        br c, .down
        movw rr2, #0 - SCREEN_W
.round: mov r0, P_XH(rr10)
        mov r1, P_XL(rr10)
        addw rr0, rr2
        mov P_XH(rr10), r0
        mov P_XL(rr10), r1
.down:  movw rr8, rr10
        addw rr8, #P_YH
        movw rr0, P_VY(rr10)
        call pa_add
        mov r4, PE_FLAGS(rr12)
        and r4, #PF_STOP | PF_BOUNCE
        br z, .low
        call pa_solid
        br nz, .low
        mov r4, PE_FLAGS(rr12)
        bbc r4, #0, .back
        jmp .gone               ; PF_STOP
.back:
        movw rr0, P_VY(rr10)
        call pa_neg
        movw P_VY(rr10), rr0
        movw rr8, rr10
        addw rr8, #P_YH
        call pa_add
.low:   mov r4, PE_FLAGS(rr12)
        bbc r4, #4, .in         ; PF_TOP: below the view it ends
        call pa_top
        movw rr2, rr0
        mov r0, P_YH(rr10)
        mov r1, P_YL(rr10)
        subw rr0, rr2
        bbs r0, #7, .in
        cmp r0, #0
        jmp nz, .gone
        mov r2, view_h
        cmp r1, r2
        jmp nc, .gone
.in:    mov r0, P_XH(rr10)      ; out of the scene (left or above it too: unsigned): it ends
        mov r1, P_XL(rr10)
        movw rr2, scene_w
        cmpw rr0, rr2
        jmp nc, .gone
        mov r0, P_YH(rr10)
        mov r1, P_YL(rr10)
        movw rr2, scene_h
        cmpw rr0, rr2
        jmp nc, .gone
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
.gone:  clr r0
        mov P_LIFE(rr10), r0
        ret

; The 24 bits at rr8 += rr0, signed. Uses r2 and r3.
pa_add: clr r2
        bbc r0, #7, .p
        com r2
.p:     mov r3, 2(rr8)
        add r3, r1
        mov 2(rr8), r3
        mov r3, 1(rr8)
        adc r3, r0
        mov 1(rr8), r3
        mov r3, 0(rr8)
        adc r3, r2
        mov 0(rr8), r3
        ret

; rr0 = -rr0.
pa_neg: com r0
        com r1
        incw rr0
        ret

; Z set if the particle at rr10 is in a solid cell of the scene. Uses rr0-rr2 and rr8.
pa_solid:
        mov r0, P_YH(rr10)
        mov r1, P_YL(rr10)
        movw rr2, scene_h
        cmpw rr0, rr2
        br nc, .no
        call div8
        push r1
        mov r0, P_XH(rr10)
        mov r1, P_XL(rr10)
        movw rr2, scene_w
        cmpw rr0, rr2
        br nc, .nox
        call div8
        mov r2, r1              ; the column
        pop r1                  ; and the row
        pushw rr12
        call cell_at
        popw rr12
        cmp r0, #CELL_SOLID
        ret
.nox:   pop r1
.no:    mov r0, #CELL_SOLID + 1
        cmp r0, #CELL_SOLID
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

; The touch columns' middles (menu.s, touch_x, are their left edges).
pa_tx:  .db 8, 23, 39, 54, 69, 85, 100, 116, 131, 146, 162, 177, 192

particles_end:
