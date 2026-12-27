; The user bank (phase 15; docs/engine.md, The game's own assembly): how the engine runs the
; assembly in a studio project's asm/ folder. It sits at 6000 in a bank of its own, through
; MMU3, in place of bank $21; the compiler puts the hooks' tables and the project's files
; after this. Only in a game built with ASM.
;
; A routine is called with the engine's fixed bank ($20) at 4000 and the user bank at 6000. It
; may change every register, and MMU4 (the engine reads its data there), which are put back;
; not MMU2, MMU3, the register bank or the interrupts. It ends with ret.
UA_TICK = 0                     ; ua_hook: every tick, after the actors have moved
UA_START = 2                    ;   a scene has started, its player placed
UA_END = 4                      ;   a scene is about to end

; A routine's arguments, from the event that calls it (Call routine): signed words. What it
; leaves in rr0 is the event's result.
ARG0 = ua_args
ARG1 = ua_args + 2
ARG2 = ua_args + 4
ARG3 = ua_args + 6
ARG4 = ua_args + 8
ARG5 = ua_args + 10
ARG6 = ua_args + 12
ARG7 = ua_args + 14

; At boot: the game's RAM (and the few bytes above it that are ours) cleared.
ua_boot:
        movw rr0, #ua_ram
        clr r2
.c:     mov (rr0)+, r2
        cmpw rr0, #UA_TOP
        br nz, .c
        ret

; Call the routine in ua_fn (op_asm).
ua_run: movw rr2, ua_fn
; Call the routine at rr2, keeping everything but rr0-rr2.
ua_go:  push MMU4
        pushw rr4
        pushw rr6
        pushw rr8
        pushw rr10
        pushw rr12
        pushw rr14
        call rr2
        popw rr14
        popw rr12
        popw rr10
        popw rr8
        popw rr6
        popw rr4
        pop MMU4
        ret

; The hook r4 (UA_*): the game's routine for it, then the scene's own.
ua_hook:
        push r4
        movw rr2, #ua_hooks
        add r3, r4
        adc r2, #0
        movw rr2, @rr2
        cmpw rr2, #0
        br z, .scene
        call ua_go
.scene: pop r4
        .if UA_SCENES
        mov r0, cur_room        ; its row: 6 bytes, a word a hook
        clr r2
        mov r3, r0
        mult rr2, #6
        add r3, r4
        adc r2, #0
        addw rr2, #ua_scene_hooks
        movw rr2, @rr2
        cmpw rr2, #0
        br z, .out
        call ua_go
        .endif
.out:   ret
