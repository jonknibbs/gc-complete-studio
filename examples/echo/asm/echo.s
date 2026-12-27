; An echo of the player: it walks where the player was 30 ticks (half a second) ago.
STEPS = 30

        .data
path:   .ds STEPS * 2           ; where the player has been: across and down
now:    .ds 2                   ; this tick's place in path
        .program

; As the scene starts: the player has always been where they are now.
begin:  movw rr2, #0
        movw now, rr2
        movw rr2, #path
        movw rr10, #actors      ; the first actor's record is the player's
        mov r4, A_X(rr10)
        mov r5, A_Y(rr10)
        mov r6, #STEPS
.fill:  mov (rr2)+, r4
        mov (rr2)+, r5
        dbnz r6, .fill
        ret

; Every tick: the echo goes where the player was the last time round path, and the player's
; place now takes its place there.
follow: movw rr2, now
        addw rr2, #path
        movw rr10, #actors
        mov r4, A_X(rr10)
        mov r5, A_Y(rr10)
        mov r6, @rr2
        mov (rr2)+, r4
        mov r7, @rr2
        mov (rr2)+, r5
        subw rr2, #path
        cmpw rr2, #STEPS * 2
        br nz, .on
        movw rr2, #0            ; round again
.on:    movw now, rr2
        movw rr10, #actors + ACTOR_SIZE ; the next record: the scene's first actor
        mov A_X(rr10), r6
        mov A_Y(rr10), r7
        ret
