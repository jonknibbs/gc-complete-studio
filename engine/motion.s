; Movement (phase 7; moved out of engine.s in phase 11's milestone 0): platformer players
; and actors that move themselves. docs/engine.md, Banks.
;
; Assembled on its own at 6000 in a memory bank of its own (the motion bank), which the
; engine maps at MMU3 to run it, in place of bank $21: only through update's farcall of
; mo_move_actor, and move_platform, launch and the actor ops' mo_op in engine.s. From here, call engine routines only through their
; m_ wrappers there, which map bank $21 back around the call (an engine routine may sit in
; $21, or read the game's tables there), and name no engine table. crates/gc-studio/tests/
; layout.rs checks both.

; ---------------------------------------------------------------- platformer
; A platformer's player (F_GRAVITY, at rr10). Left and Right walk at PLAYER_SPEED. A jumps
; from the ground at JUMP_VY (8.8, negative: up); letting go of A while rising halves the
; speed up each tick, so a tap jumps lower. Gravity adds GRAVITY to the speed each tick, up to
; MAX_FALL, and the player moves a pixel at a time, stopped by solid cells and actors, the
; screen's edges, and, falling, by one-way cells and ladder tops it comes down onto (from
; below it passes through them). Up in front of a ladder or Down above or on one climbs it at
; PLAYER_SPEED with no gravity, until the player leaves it, reaches solid ground going down, or
; jumps off with A. Down and A on a one-way cell drops through it. Holding the run button
; (RUN_MASK, pad2's bits; 0: none) walks at RUN_SPEED with the run animation (ANIM_RUN, the
; walk one if the sprite has none). While locked the buttons count as up, and gravity still
; pulls. JUMP_FIXED (an adventure's jump): a jump keeps the way Left or Right was held as it
; started (plat_jump), or none, until it lands, at the whole height, rolling (ANIM_ROLL); a
; wall stops its way across; walking off a ledge falls straight down.
mo_move_platform:
        clr r2                  ; the buttons that count
        clr r3
        mov plat_run, r2
        mov r4, lock
        or r4, text_open
        or r4, menu_open
        cmp r4, #0
        br nz, .in
        mov r2, pad2
        and r2, #RUN_MASK
        mov plat_run, r2
        mov r2, pad
        mov r3, pad_new
.in:    mov plat_pad, r2
        mov plat_new, r3
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .off
        bbs r3, #PAD_A, .off_l  ; on a ladder: A jumps off it
        jmp .walk
.off_l: clr r4
        mov A_CLIMB(rr10), r4
        br .jump
.off:   and r2, #1 << PAD_UP | 1 << PAD_DOWN
        br z, .ground
        clr r0                  ; Up: a ladder behind the player; Down: or below its feet
        mov r1, plat_pad
        bbc r1, #PAD_DOWN, .lad
        inc r0
.lad:   call ladder_in
        cmp r4, #0
        br z, .ground
        mov A_CLIMB(rr10), r4
        clr r0
        mov A_Y+1(rr10), r0
        mov A_GROUND(rr10), r0
        clr r1
        movw A_VY(rr10), rr0
        br .walk
.ground:
        mov r4, plat_new
        bbc r4, #PAD_A, .walk
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .walk
        mov r4, plat_pad        ; Down and A on a one-way cell: a pixel down into it, so it
        bbc r4, #PAD_DOWN, .jump ; no longer lands on it, and it falls
        call land_hit
        cmp r4, #0
        br z, .jump
        clr r0
        mov r1, #1
        call m_try_move
        cmp r4, #0
        br nz, .walk            ; something solid below too: it stays
        clr r0
        mov A_GROUND(rr10), r0
        br .walk
.jump:  movw rr0, #JUMP_VY
        movw A_VY(rr10), rr0
        clr r0
        mov A_GROUND(rr10), r0
        mov A_Y+1(rr10), r0
.if JUMP_FIXED
        mov r0, plat_pad        ; the way held now is kept until it lands
        and r0, #1 << PAD_LEFT | 1 << PAD_RIGHT
        or r0, #$80
        mov plat_jump, r0
.endif

.walk:  mov r4, plat_pad        ; the directions that move it: Left and Right, and on a
        and r4, #$0F            ; ladder Up and Down
.if JUMP_FIXED
        mov r0, A_CLIMB(rr10)   ; in the air: the way it jumped (none off a ledge)
        mov r1, A_GROUND(rr10)
        or r0, r1
        br nz, .held
        mov r4, plat_jump
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
        br .dirs
.held:  clr r0                  ; on the ground or a ladder: no jump
        mov plat_jump, r0
.endif
        mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br nz, .dirs
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
.dirs:  mov plat_dirs, r4
        cmp r4, #0
        jmp z, .fall
        mov r0, plat_run        ; running (not on a ladder): RUN_SPEED, else the player's
        cmp r0, #0
        br z, .pace
        mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br nz, .pace
        movw rr8, #RUN_SPEED    ; as player_steps, at RUN_SPEED
        clr r4
        mov r0, speed_acc
        add r0, r9
        adc r4, r8
        mov speed_acc, r0
        br .paced
.pace:  call m_player_steps
.paced: cmp r4, #0
        jmp z, .fall
        mov move_steps, r4
.step:  mov r4, plat_dirs
        bbc r4, #PAD_RIGHT, .s1
        mov r0, #1
        clr r1
        call m_try_move
.if JUMP_FIXED
        call wall_stop
.endif
.s1:    mov r4, plat_dirs
        bbc r4, #PAD_LEFT, .s2
        mov r0, #$FF
        clr r1
        call m_try_move
.if JUMP_FIXED
        call wall_stop
.endif
.s2:    mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .s4
        mov r4, plat_dirs
        bbc r4, #PAD_UP, .s3
        clr r0
        mov r1, #$FF
        call m_try_move
.s3:    mov r4, plat_dirs
        bbc r4, #PAD_DOWN, .s4
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call m_try_move
        mov r0, A_Y(rr10)       ; solid ground below: off the ladder
        cmp r0, plat_y
        br nz, .s4
        clr r0
        mov A_CLIMB(rr10), r0
.s4:    mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
        mov r4, A_CLIMB(rr10)   ; still on the ladder?
        cmp r4, #0
        jmp z, .fall
        mov r0, #1
        call ladder_in
        mov A_CLIMB(rr10), r4

.fall:  call fall

.anim:  mov r1, A_DIR(rr10)     ; facing: Left or Right, the way it moves
        mov r4, plat_dirs
        bbc r4, #PAD_RIGHT, .a1
        mov r1, #DIR_RIGHT
.a1:    bbc r4, #PAD_LEFT, .a2
        mov r1, #DIR_LEFT
.a2:    mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br z, .a3
        mov r0, #ANIM_CLIMB     ; climbing faces up (a sprite can draw its back)
        mov r1, #DIR_UP
        jmp m_auto_anim
.a3:    cmp r1, #DIR_RIGHT
        br nc, .a4
        mov r1, #DIR_RIGHT
.a4:    mov r4, A_GROUND(rr10)
        cmp r4, #0
        br nz, .a5
.if JUMP_FIXED
        mov r0, #ANIM_ROLL      ; a jump rolls all the way, up and down
        mov r4, plat_jump
        bbs r4, #7, .set
.endif
        mov r0, #ANIM_JUMP
        mov r4, A_VY(rr10)
        bbs r4, #7, .set
        mov r0, #ANIM_FALL
        br .set
.a5:    mov r0, #ANIM_IDLE
        mov r4, plat_pad
        and r4, #1 << PAD_LEFT | 1 << PAD_RIGHT
        br z, .set
        mov r0, #ANIM_WALK
        mov r4, plat_run
        cmp r4, #0
        br z, .set
        mov r0, #ANIM_RUN
.set:   jmp m_auto_anim

.if JUMP_FIXED
; After a step across (r4 from try_move): blocked, the jump keeps no way across.
wall_stop:
        cmp r4, #0
        br z, .r
        mov r0, plat_jump
        and r0, #$80
        mov plat_jump, r0
.r:     ret
.endif

; Gravity for the actor at rr10 (F_GRAVITY), unless it climbs: its speed down gains GRAVITY
; each tick, up to MAX_FALL (rising without A held in plat_pad, it first halves), and it
; moves a pixel at a time, stopped by solid cells and actors, the screen's edges, and, going
; down, by one-way cells and ladder tops. A_GROUND says whether it stands on something.
fall:   mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br z, .go
        ret
.go:    movw rr0, A_VY(rr10)
.if JUMP_FIXED == 0
        bbc r0, #7, .grav       ; rising without A held: half the speed up
        mov r4, plat_pad
        bbs r4, #PAD_A, .grav
        sra r0
        rrc r1
.endif
.grav:  addw rr0, #GRAVITY
        cmpw rr0, #MAX_FALL
        br le, .vy
        movw rr0, #MAX_FALL
.vy:    movw A_VY(rr10), rr0
        mov r2, A_Y(rr10)       ; y (8.8) + speed: the pixels to move
        mov r3, A_Y+1(rr10)
        addw rr2, rr0
        mov A_Y+1(rr10), r3
        sub r2, A_Y(rr10)
        br z, .settle
        bbc r2, #7, .down
        neg r2
        mov move_steps, r2
.up:    mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #$FF
        call m_try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop             ; its head hit something
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .up
        br .settle
.down:  mov move_steps, r2
.dn:    call stomp              ; the player landing on a stompable actor bounces off it
        cmp r4, #0
        br nz, .bounce
        call land_hit
        cmp r4, #0
        br nz, .stop
        mov r0, A_Y(rr10)
        mov plat_y, r0
        clr r0
        mov r1, #1
        call m_try_move
        mov r0, A_Y(rr10)
        cmp r0, plat_y
        br z, .stop
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .dn
        br .settle
.stop:  clr r0                  ; stopped: no speed, no fraction
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.settle:
        clr r4                  ; on the ground: only when not rising
        mov r0, A_VY(rr10)
        bbs r0, #7, .gset
        call on_ground
        cmp r4, #0
        br z, .gset
        clr r0                  ; standing: gravity starts again from 0 each tick
        clr r1
        movw A_VY(rr10), rr0
        mov A_Y+1(rr10), r0
.gset:  mov A_GROUND(rr10), r4
        ret
.bounce:
        movw rr0, #JUMP_VY      ; a jump's speed up: A held bounces as high as a jump
        movw A_VY(rr10), rr0
        clr r0
        mov A_Y+1(rr10), r0
        mov A_GROUND(rr10), r0
        ret

; r4 = 1 if the player at rr10, about to move down a pixel, lands on the top of a stompable
; actor (A_STOMP): active, visible, its hitbox's top on the row just below the player's feet
; and across from them. That actor's stomped script starts, owned by it (each landing on it
; is a stomp, so one that stays can be bounced on again); neither its touch of the player
; nor the player's of it counts as a hit (each one's A_TOUCH bit is set, as if they touched
; last tick). Not for other actors. Uses r0-r4, r7-r9 and rr12.
stomp:  clr r4
        mov r0, A_FLAGS(rr10)
        bbs r0, #2, .me         ; F_PLAYER
        ret
.me:    call feet_box
        movw rr12, #actors
        mov r7, #MAX_ACTORS
.a:     cmpw rr12, rr10
        br z, .next
        movw rr0, A_STOMP(rr12)
        cmpw rr0, #0
        br z, .next
        call on_top
        cmp r4, #0
        br nz, .hit
.next:  addw rr12, #ACTOR_SIZE
        dbnz r7, .a
        clr r4
        ret
.hit:   pushw rr10
        movw rr10, rr12
        call m_actor_index      ; r2: its index, the script's owner
        movw rr0, A_STOMP(rr10)
        push r2
        call m_thread_start
        pop r2
        mov r0, A_TOUCH+1(rr10) ; its touch of the player (actor 0)
        or r0, #1
        mov A_TOUCH+1(rr10), r0
        popw rr10
        mov r3, #1              ; the player's of it: bit r2 of the word
        mov r0, r2
        and r0, #7
        br z, .bit
.sh:    sll r3
        dbnz r0, .sh
.bit:   cmp r2, #8
        br nc, .high
        mov r0, A_TOUCH+1(rr10)
        or r0, r3
        mov A_TOUCH+1(rr10), r0
        br .done
.high:  mov r0, A_TOUCH(rr10)
        or r0, r3
        mov A_TOUCH(rr10), r0
.done:  mov r4, #1
        ret

; The box: the pixel row just below the feet of the actor at rr10, as wide as its hitbox.
; Uses r0, r1 (and what m_actor_box does).
feet_box:
        call m_actor_box
        mov r1, box_y+1
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        movw box_y, rr0
        mov r0, #1
        mov box_h, r0
        ret

; r4 = 1 if the actor at rr12 is active and visible and the top of its hitbox is the box's
; row (feet_box), across from it. Uses r0-r3, r8, r9.
on_top: clr r4
        mov r0, A_FLAGS(rr12)
        and r0, #F_ACTIVE | F_VISIBLE
        cmp r0, #F_ACTIVE | F_VISIBLE
        br nz, .no
        mov r0, A_YH(rr12)
        mov r1, A_Y(rr12)
        movw rr2, box_y
        cmpw rr0, rr2
        br nz, .no
        push r7
        call m_box_overlaps
        pop r7
.no:    ret

; r4 = 1 if the actor at rr10 stands on something: a solid cell or actor or the bottom of the
; scene right below it, or a one-way cell or ladder top it would land on.
on_ground:
        call land_hit
        cmp r4, #0
        br nz, .yes
        call m_actor_box          ; a pixel lower
        mov r1, box_y+1
        mov r0, box_y
        incw rr0
        movw box_y, rr0
        call m_box_in_scene
        cmp r4, #0
        br nz, .yes             ; the bottom of the scene
        call m_box_grid
        cmp r4, #0
        br nz, .yes
        jmp m_actor_hit
.yes:   mov r4, #1
        ret

; r4 = 1 if the actor at rr10, moving down a pixel, lands on a one-way cell or a ladder's top
; (a ladder cell with no ladder above it): its feet are just above such a cell. Not while it
; climbs. Uses r0-r3, r7-r9 and rr12.
land_hit:
        mov r4, A_CLIMB(rr10)
        cmp r4, #0
        br nz, .no
        call m_actor_box
        mov r1, box_y+1         ; the pixel row below its feet
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        mov r4, r1
        and r4, #7
        br nz, .no              ; not the top of a cell
        call m_div8
        cmp r1, grid_h
        br nc, .no
        push r1
        call box_cols           ; r2 .. r7: its cell columns
        pop r1
.col:   call m_cell_at
        cmp r0, #CELL_ONEWAY
        br z, .yes
        cmp r0, #CELL_LADDER
        br nz, .next
        cmp r1, #0
        br z, .yes
        dec r1                  ; a ladder's top: no ladder above
        call m_cell_at
        inc r1
        cmp r0, #CELL_LADDER
        br nz, .yes
.next:  cmp r2, r7
        br z, .no
        inc r2
        br .col
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; r2, r7 = the first and last cell columns the box covers. Uses r0, r1.
box_cols:
        mov r0, box_x
        mov r1, box_x+1
        add r1, box_w
        adc r0, #0
        decw rr0
        call m_div8
        mov r7, r1
        mov r0, box_x
        mov r1, box_x+1
        call m_div8
        mov r2, r1
        ret

; r4 = 1 if a ladder cell lies in the centre column of the actor at rr10, in the cell rows its
; hitbox covers, and with r0 = 1 the row below its feet too (rows past the grid hold none).
; Uses r0-r3, r7-r9 and rr12.
ladder_in:
        push r0
        call m_actor_box
        pop r4
        mov r1, box_y+1         ; r1 .. r7: the cell rows
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        cmp r4, #0
        br nz, .below
        decw rr0
.below: call m_div8
        mov r7, r1
        mov r0, box_y
        mov r1, box_y+1
        call m_div8
        push r1
        mov r1, box_x+1         ; the centre column
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        call m_div8
        mov r2, r1
        pop r1
.row:   cmp r1, grid_h
        br nc, .no
        call m_cell_at
        cmp r0, #CELL_LADDER
        br z, .yes
        cmp r1, r7
        br z, .no
        inc r1
        br .row
.yes:   mov r4, #1
        ret
.no:    clr r4
        ret

; ---------------------------------------------------------------- actors that move themselves
; An actor with a movement type (A_MOVE) moves A_SPEED pixels a tick, a pixel at a time:
; wander walks a random way (or stands) for 32-95 ticks at a time, follow walks towards the
; player until it touches it, flee walks away from it, patrol walks the way it faces and
; turns back when it is stopped (in a platformer also at a ledge) or, with a range (A_LIFE),
; at the range's ends, and a projectile flies the way it faces until it hits a wall or the
; screen's edge or its lifetime runs out, and is removed. In a platformer (F_GRAVITY) they
; walk left and right and fall. Nothing moves while the text box is open. An actor with
; MOVE_LOOKS (engine.s, update, calls this for any A_MOVE but 0) looks for the player first
; (look).
mo_move_actor:
        mov r4, text_open
        cmp r4, #0
        br z, .go
        ret
.go:    mov r4, A_MOVE(rr10)
        bbc r4, #7, .own        ; MOVE_LOOKS: noticing the player
        call look
        call s_at
        bbs r3, #S_BACK, .speed ; walking back where it noticed them (home_step)
.own:   mov r4, A_MOVE(rr10)
        and r4, #~MOVE_LOOKS & $FF
        cmp r4, #0
        br nz, .kind
        mov r0, A_FLAGS(rr10)   ; it doesn't move itself: in a platformer it falls
        bbs r0, #5, .fall
        ret
.kind:  cmp r4, #MOVE_PROJECTILE
        jmp z, move_projectile
        cmp r4, #MOVE_PLATFORM
        jmp z, move_ride
        cmp r4, #MOVE_FLEE
        br nc, .speed           ; flee, path
        cmp r4, #MOVE_FLY
        jmp nc, move_fly
        cmp r4, #MOVE_WANDER
        br nz, .speed
        call wander_choose
.speed: call m_speed_steps
        cmp r4, #0
        br z, .fall
        mov move_steps, r4
.step:  call actor_step         ; r4 = 0: it stops for this tick
        cmp r4, #0
        br z, .fall
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.fall:  mov r0, A_FLAGS(rr10)
        bbc r0, #5, .anim       ; F_GRAVITY
        clr r0
        mov plat_pad, r0
        call fall
        mov r4, A_GROUND(rr10)  ; in the air: falling
        cmp r4, #0
        br nz, .anim
        mov r0, #ANIM_FALL
        mov r1, A_DIR(rr10)
        jmp m_auto_anim
.anim:  mov r0, #ANIM_IDLE
        mov r4, A_MDIR(rr10)
        cmp r4, #$FF
        br z, .set
        mov r0, #ANIM_WALK
.set:   mov r1, A_DIR(rr10)
        jmp m_auto_anim

; One pixel of the actor's own movement (not a projectile's). r4 = 0 when it stops for this
; tick; A_MDIR = the way it walks, $FF when it stands.
actor_step:
        mov r4, A_MOVE(rr10)
        bbc r4, #7, .own        ; MOVE_LOOKS: it may be walking back (look)
        call s_at
        bbc r3, #S_BACK, .own
        jmp home_step
.own:   mov r4, A_MOVE(rr10)
        and r4, #~MOVE_LOOKS & $FF
        cmp r4, #MOVE_FOLLOW
        jmp z, follow_step
        cmp r4, #MOVE_PATROL
        jmp z, patrol_step
        cmp r4, #MOVE_FLEE
        jmp z, flee_step
        cmp r4, #MOVE_PATH
        jmp z, path_step
        mov r1, A_MDIR(rr10)    ; wander: the way it chose
        cmp r1, #$FF
        br z, .stop
        call dir_delta
        call m_try_move
        cmp r4, #0
        br z, .on
        mov r4, #$FF            ; stopped: it stands until it chooses again
        mov A_MDIR(rr10), r4
.stop:  clr r4
        ret
.on:    mov r4, #1
        ret

; Wander: when its timer runs out, choose a way to walk (or to stand) and how long for.
wander_choose:
        mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br z, .pick
        dec r4
        mov A_MTIMER(rr10), r4
        ret
.pick:  call m_random             ; rr0
        mov r4, r1
        and r4, #63
        add r4, #32
        mov A_MTIMER(rr10), r4
        mov r1, r0
        and r1, #7
        cmp r1, #4
        br c, .walk
        mov r1, #$FF            ; half the time it stands
        mov A_MDIR(rr10), r1
        ret
.walk:  mov r4, A_FLAGS(rr10)
        bbc r4, #5, .dir        ; F_GRAVITY: right or left only
        or r1, #DIR_RIGHT
.dir:   mov A_MDIR(rr10), r1
        jmp face

; Patrol: a pixel the way it faces; stopped (or at a ledge, standing in a platformer), it
; turns back and stops for this tick. With a range (A_LIFE pixels from where it started, the
; way it faced) it turns back at the range's ends too.
patrol_step:
        mov r1, A_DIR(rr10)
        push r1
        call dir_delta
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .try        ; F_GRAVITY: not off a ledge
        mov r4, A_GROUND(rr10)
        cmp r4, #0
        br z, .try
        push r0
        push r1
        call ground_ahead
        pop r1
        pop r0
        cmp r4, #0
        br z, .turn
.try:   call m_try_move
        cmp r4, #0
        br nz, .turn
        pop r1
        mov A_MDIR(rr10), r1
        mov r4, A_LIFE(rr10)    ; a range: A_MTIMER counts the pixels left to its end
        cmp r4, #0
        br z, .on
        mov r3, A_MTIMER(rr10)
        cmp r3, #0
        br nz, .count
        mov r3, r4              ; 0: a new leg, the whole range (the first, or after a turn)
.count: dec r3
        mov A_MTIMER(rr10), r3
        cmp r3, #0
        br nz, .on
        xor r1, #1              ; at its end: it turns back for the next step
        call face
.on:    mov r4, #1
        ret
.turn:  mov r4, A_LIFE(rr10)    ; stopped short of a range's end: back as far as it came
        cmp r4, #0
        br z, .back
        mov r3, A_MTIMER(rr10)
        cmp r3, #0
        br z, .back             ; at an end already: the whole range
        sub r4, r3
        mov A_MTIMER(rr10), r4
.back:  pop r1
        xor r1, #1              ; down/up, right/left
        call face
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        clr r4
        ret

; Follow: a pixel towards the player, across and up or down (across only in a platformer),
; comparing hitbox centres and facing the way it is further. It stands while it touches the
; player, or when there is no player.
follow_step:
        movw rr12, #actors
        mov r4, A_FLAGS(rr12)
        bbc r4, #0, .none
        call m_actor_box
        call m_box_grow
        call m_box_overlaps
        cmp r4, #0
        br z, .go
.none:  jmp walk_stand
.go:    call centres
        jmp walk_to

; Flee: a pixel away from the player, as follow walks towards it (across only in a
; platformer), facing the way it goes, while the player is within FLEE_NEAR pixels - or, for
; an actor that noticed the player, until it loses them (look). It stands when there is no
; player, or when it is right on the player's centre.
flee_step:
        movw rr12, #actors
        mov r4, A_FLAGS(rr12)
        bbs r4, #0, .away
        jmp walk_stand
.away:  mov r4, A_MOVE(rr10)
        bbc r4, #7, .near       ; MOVE_LOOKS
        call s_at
        bbs r3, #S_NOTICED, .run
.near:  push r5
        push r6
        push r7
        mov r5, #FLEE_NEAR
        clr r3                  ; (all round it)
        call near_player
        pop r7
        pop r6
        pop r5
        cmp r4, #0
        br nz, .run
        jmp walk_stand
.run:   call centres
        movw rr0, #0
        movw rr2, rect_x
        subw rr0, rr2
        movw rect_x, rr0
        movw rr0, #0
        movw rr2, rect_y
        subw rr0, rr2
        movw rect_y, rr0
        jmp walk_to

; Path: a pixel towards the point at A_LIFE (x, y: words, its hitbox's top-left, in the
; scene's data), as follow walks (across only in a platformer); there, or stopped, it goes
; on to the next point (4 bytes on). A point with x $8000 sends it to the point at y's
; address, so the compiler's paths go round for ever (compile.rs, path_points). An address
; outside the scene's data (APATH not given yet) and it stands.
path_step:
        mov r4, A_LIFE(rr10)
        cmp r4, #scene_ram >> 8
        br c, .stand
        cmp r4, #scene_ram_end >> 8
        br nc, .stand
        movw rr8, A_LIFE(rr10)
        movw rr0, @rr8
        cmpw rr0, #$8000
        br nz, .to
        movw rr8, 2(rr8)        ; the end: round again
        movw A_LIFE(rr10), rr8
        movw rr0, @rr8
.to:    mov r2, A_XH(rr10)
        mov r3, A_X(rr10)
        subw rr0, rr2
        movw rect_x, rr0
        movw rr0, 2(rr8)
        mov r2, A_YH(rr10)
        mov r3, A_Y(rr10)
        subw rr0, rr2
        movw rect_y, rr0
        call walk_to
        cmp r4, #0
        br nz, .on
        movw rr8, A_LIFE(rr10)  ; there: the next point, from the next tick
        addw rr8, #4
        movw A_LIFE(rr10), rr8
        clr r4
.on:    ret
.stand: jmp walk_stand

; rect_x, rect_y = the player's hitbox centre less the actor's at rr10 (16-bit, signed);
; box_w, box_h = the actor's hitbox size, r2, r3 = half the player's. rr12 = the player.
centres:
        movw rr12, #actors
        call m_actor_box          ; its centre, kept in rect_x, rect_y for the moment
        mov r1, box_x+1
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_x, rr0
        mov r1, box_y+1
        mov r0, box_y
        mov r4, box_h
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_y, rr0
        pushw rr10              ; the player's centre, less its: rect_x, rect_y = dx, dy
        movw rr10, rr12
        call m_hitbox           ; r2, r3 = the player's hitbox size
        popw rr10
        srl r2
        srl r3
        mov r0, A_XH(rr12)
        mov r1, A_X(rr12)
        add r1, r2
        adc r0, #0
        movw rr8, rect_x
        subw rr0, rr8
        movw rect_x, rr0
        mov r0, A_YH(rr12)
        mov r1, A_Y(rr12)
        add r1, r3
        adc r0, #0
        movw rr8, rect_y
        subw rr0, rr8
        movw rect_y, rr0
        ret

; A pixel of follow's or flee's walk: rect_x, rect_y = the way to go (16-bit, signed), one
; pixel across and one up or down towards it (across only in a platformer), facing the way
; it is further. r4 = 0 when it stands for this tick.
walk_to:
        mov r4, A_FLAGS(rr10)
        bbc r4, #5, .dy         ; F_GRAVITY: across only
        movw rr0, #0
        movw rect_y, rr0
.dy:
        movw rr0, rect_x        ; r7 = the step across, rr2 = how far
        call m_step_of
        mov r7, r4
        movw rr0, rect_y        ; r4 = the step down, rr8 = how far
        push r3
        push r2
        call m_step_of
        movw rr8, rr2
        pop r2
        pop r3
        mov r0, r7
        or r0, r4
        jmp z, .stand           ; there
        push r7
        push r4
        mov r1, #DIR_DOWN       ; facing: across if it is further across
        cmpw rr2, rr8
        br ugt, .side
        bbc r4, #7, .f
        mov r1, #DIR_UP
        br .f
.side:  mov r1, #DIR_RIGHT
        bbc r7, #7, .f
        mov r1, #DIR_LEFT
.f:     call face
        pop r1                  ; the step down
        pop r0                  ; the step across
        push r1
        clr r1
        clr r2                  ; r2 = 1 if any step moved it
        cmp r0, #0
        br z, .down
        call m_try_move
        mov r2, r4
        xor r2, #1
.down:  pop r1
        cmp r1, #0
        br z, .done
        push r2
        clr r0
        call m_try_move
        pop r2
        xor r4, #1
        or r2, r4
.done:  cmp r2, #0
        br z, .stand
        mov r4, A_DIR(rr10)
        mov A_MDIR(rr10), r4
        mov r4, #1
        ret
.stand:
walk_stand:
        mov r4, #$FF
        mov A_MDIR(rr10), r4
        clr r4
        ret

; ---------------------------------------------------------------- noticing the player
; Each tick, before it moves (mo_move_actor; not while a script walks it, F_MOVING), an actor
; with a distance (s_dist, set by ASENSE: mo_asense, with MOVE_LOOKS in A_MOVE) looks for the
; player: it notices them when they are near (near_player: the gap between their hitboxes at
; most that many pixels across and up or down; with S_AHEAD, the player's centre the way it
; faces). Then its movement becomes s_mv's low 4 bits (its own kept in the high 4), at twice
; its speed with S_FASTER, and its script (s_scr) starts, owned by it. It loses them with
; S_RETURN once the gap is more than S_LOSE pixels further, or when it gives up (s_give: its
; time, s_time, runs out while it has noticed them; then S_TIRED, and it won't notice them
; again until they are out of its distance). Either way its own movement and speed come
; back, and it walks back to where it noticed them (S_BACK, home_step), noticing the player
; again on the way. s_cur = its slot, always. Keeps r5-r7 (the actor loop's count, the main
; loop's ticks).
look:   call m_actor_index        ; r2
        mov s_cur, r2
        clr r8
        mov r9, r2
        mov r4, s_dist(rr8)
        cmp r4, #0
        br nz, .on
        ret
.on:    push r5
        push r6
        push r7
        mov r5, r4                ; r5 = the most gap it sees: more once it has noticed,
        mov r3, s_flags(rr8)      ;   and then all round
        bbc r3, #S_NOTICED, .near
        and r3, #~(1 << S_AHEAD) & $FF
        add r5, #S_LOSE
        br nc, .near
        mov r5, #255
.near:  call near_player          ; r4
        call s_at                 ; rr8, r3
        bbc r3, #S_NOTICED, .not
        mov r2, s_give(rr8)       ; noticed: its time runs down, once a beat
        cmp r2, #0
        br z, .kept
        mov r2, tick_count+1
        and r2, #S_BEAT
        br nz, .kept
        mov r2, s_time(rr8)
        dec r2
        mov s_time(rr8), r2
        cmp r2, #0
        br nz, .kept
        or r3, #1 << S_TIRED      ; it gives up
        br .lose
.kept:  cmp r4, #0
        br nz, .out
        bbc r3, #S_RETURN, .out
.lose:  and r3, #~(1 << S_NOTICED) & $FF ; it loses them
        or r3, #1 << S_BACK
        mov s_flags(rr8), r3
        mov r4, s_mv(rr8)
        swap r4
        and r4, #$0F
        or r4, #MOVE_LOOKS
        mov A_MOVE(rr10), r4
        mov r4, #$FF
        mov A_MDIR(rr10), r4
        bbc r3, #S_FASTER, .out
        movw rr0, A_SPEED(rr10)
        srl r0
        rrc r1
        movw A_SPEED(rr10), rr0
        br .out
.not:   cmp r4, #0
        br nz, .seen
        and r3, #~(1 << S_TIRED) & $FF ; out of its distance: it may notice them again
        mov s_flags(rr8), r3
        br .out
.seen:  bbc r3, #S_TIRED, .see
.out:   pop r7
        pop r6
        pop r5
        ret
.see:   mov r4, r3                ; it notices the player
        or r3, #1 << S_NOTICED
        and r3, #~(1 << S_BACK) & $FF
        mov s_flags(rr8), r3
        mov r2, s_give(rr8)
        mov s_time(rr8), r2
        bbs r4, #S_BACK, .back    ; walking back: where it first noticed them stands
        mov r4, A_XH(rr10)        ; where it noticed them, to walk back to
        mov A_TXH(rr10), r4
        mov r4, A_X(rr10)
        mov A_TX(rr10), r4
        mov r4, A_YH(rr10)
        mov A_TYH(rr10), r4
        mov r4, A_Y(rr10)
        mov A_TY(rr10), r4
        mov r4, A_MOVE(rr10)      ; its own movement, in s_mv's high 4 bits (MOVE_* < 16:
        and r4, #$0F              ;   MOVE_LOOKS goes)
        swap r4
        mov r2, s_mv(rr8)
        and r2, #$0F
        or r4, r2
        mov s_mv(rr8), r4
.back:  mov r4, s_mv(rr8)
        and r4, #$0F
        or r4, #MOVE_LOOKS
        mov A_MOVE(rr10), r4
        mov r4, #$FF              ; standing until it first steps
        mov A_MDIR(rr10), r4
        bbc r3, #S_FASTER, .scr
        movw rr0, A_SPEED(rr10)
        sll r1
        rlc r0
        movw A_SPEED(rr10), rr0
.scr:   mov r4, s_cur             ; its script, owned by it
        mov r9, r4
        sll r9
        movw rr0, s_scr(rr8)
        cmpw rr0, #0
        jmp z, .out
        mov r2, s_cur
        call m_thread_start
        jmp .out

; rr8 = the slot look is at (s_cur), r3 = its S_* bits. Keeps r4.
s_at:   clr r8
        mov r2, s_cur
        mov r9, r2
        mov r3, s_flags(rr8)
        ret

; r4 = 1 if the player's hitbox is within r5 pixels of the actor's at rr10, across and up or
; down (with r3's S_AHEAD, the player's centre also the way the actor faces: down, lower; up,
; higher; right, further right; left, further left), else 0 (with no player too). Uses
; r0-r3, r6-r9, rr12.
near_player:
        movw rr12, #actors
        mov r4, A_FLAGS(rr12)
        bbs r4, #0, .p
        clr r4
        ret
.p:     push r3
        call centres              ; rect_x, rect_y; box_w, box_h; r2, r3: half the player's
        mov r6, box_w             ; r6, r7 = half of both widths, of both heights
        srl r6
        add r6, r2
        mov r7, box_h
        srl r7
        add r7, r3
        pop r3
        movw rr0, rect_x          ; the gap across: |dx| less the half widths
        push r3
        call m_step_of
        clr r0
        mov r1, r6
        subw rr2, rr0
        br c, .gy                 ; overlapping across
        cmp r2, #0
        br nz, .far
        cmp r3, r5
        br ugt, .far
.gy:    movw rr0, rect_y          ; and up or down
        call m_step_of
        clr r0
        mov r1, r7
        subw rr2, rr0
        br c, .in
        cmp r2, #0
        br nz, .far
        cmp r3, r5
        br ugt, .far
.in:    pop r3
        bbc r3, #S_AHEAD, .yes
        mov r4, A_DIR(rr10)       ; ahead
        movw rr0, rect_y
        cmp r4, #DIR_RIGHT
        br c, .sign
        movw rr0, rect_x
.sign:  cmpw rr0, #0
        br z, .no                 ; level with it: not ahead
        bbs r4, #0, .neg
        bbc r0, #7, .yes
        br .no
.neg:   bbs r0, #7, .yes
.no:    clr r4
        ret
.far:   pop r3
        clr r4
        ret
.yes:   mov r4, #1
        ret

; Walking back where it noticed the player (S_BACK; A_TX, A_TY): a pixel towards it as follow
; walks (across only in a platformer). There, or stopped, it moves by itself again.
home_step:
        mov r0, A_TXH(rr10)
        mov r1, A_TX(rr10)
        mov r2, A_XH(rr10)
        mov r3, A_X(rr10)
        subw rr0, rr2
        movw rect_x, rr0
        mov r0, A_TYH(rr10)
        mov r1, A_TY(rr10)
        mov r2, A_YH(rr10)
        mov r3, A_Y(rr10)
        subw rr0, rr2
        movw rect_y, rr0
        call walk_to
        cmp r4, #0
        br nz, .on
        call s_at                 ; back
        and r3, #~(1 << S_BACK) & $FF
        mov s_flags(rr8), r3
.on:    ret

; ---------------------------------------------------------------- the actor ops
; AMOVET, ASENSE, APATH and ANEAR (engine.s, op_amovet): rr10 = the actor, rr12 at its other
; operands, r3 = 0, 1, 2 or 3 for which (kept). ANEAR's answer in rr0.
mo_op:  push r3
        call .op
        pop r3
        ret
.op:    cmp r3, #1
        jmp z, mo_asense
        jmp c, mo_amovet
        cmp r3, #2
        jmp z, mo_apath
; ANEAR: pixels, flags (S_AHEAD). rr0 = 1 if the player is near the actor (near_player; an
; actor no longer in the scene isn't), else 0.
mo_anear:
        mov r4, (rr12)+
        mov r3, (rr12)+
        clr r0
        clr r1
        mov r2, A_FLAGS(rr10)
        bbc r2, #0, .out          ; F_ACTIVE
        push r5
        push r6
        push r7
        pushw rr12
        mov r5, r4
        call near_player
        popw rr12
        pop r7
        pop r6
        pop r5
        clr r0
        mov r1, r4
.out:   ret

; AMOVET: type, speed (word; 0: as it was, or half a pixel a tick if it had none), width (a
; zigzag's sway, a patrol's or platform's range). It moves this way from now on, standing until its first step: still looking for
; the player (MOVE_LOOKS kept), and, if it has noticed them, it goes back to this way when it
; loses them. In a platformer (the player has F_GRAVITY) a walking movement falls (F_GRAVITY)
; and faces across. A path's points come after, with APATH.
mo_amovet:
        mov r0, (rr12)+
        mov r1, A_MOVE(rr10)
        and r1, #MOVE_LOOKS
        or r1, r0
        mov A_MOVE(rr10), r1
        bbc r1, #7, .speed
        call m_actor_index        ; looking: if it has noticed them, its own movement too
        clr r8
        mov r9, r2
        mov r1, s_flags(rr8)
        bbc r1, #S_NOTICED, .speed
        mov r2, r0
        swap r2
        mov r1, s_mv(rr8)
        and r1, #$0F
        or r1, r2
        mov s_mv(rr8), r1
.speed: mov r4, r0
        mov r0, (rr12)+
        mov r1, (rr12)+
        cmpw rr0, #0
        br nz, .set
        movw rr0, A_SPEED(rr10)   ; as it was; none (a static actor's): half a pixel a tick
        cmpw rr0, #0
        br nz, .width
        movw rr0, #$0080
.set:   movw A_SPEED(rr10), rr0
.width: mov r0, (rr12)+
        mov A_LIFE(rr10), r0
        clr r0
        mov A_MTIMER(rr10), r0    ; a wanderer chooses at once
        mov r0, #$FF              ; standing until it first steps
        mov A_MDIR(rr10), r0
        mov r0, actors            ; the player's A_FLAGS
        bbc r0, #5, .done         ; not a platformer
        cmp r4, #MOVE_PROJECTILE  ; walking: wander, follow, patrol (1-3), flee, path (8, 9)
        br c, .low
        cmp r4, #MOVE_FLEE
        br c, .done
        br .walks
.low:   cmp r4, #0
        br z, .done
.walks: mov r0, A_FLAGS(rr10)
        or r0, #F_GRAVITY
        mov A_FLAGS(rr10), r0
        mov r0, A_DIR(rr10)
        cmp r0, #DIR_RIGHT
        br nc, .done
        mov r0, #DIR_RIGHT
        mov A_DIR(rr10), r0
.done:  ret

; APATH: the address of its path's first point (path_step).
mo_apath:
        mov r0, (rr12)+
        mov r1, (rr12)+
        movw A_LIFE(rr10), rr0
        ret

; ASENSE: distance, flags, type, give up, script (word). It hasn't noticed the player; one
; that had gets its own movement back. MOVE_LOOKS in A_MOVE while the distance isn't 0
; (the compiler gives ASENSE after AMOVET).
mo_asense:
        call m_actor_index
        clr r8
        mov r9, r2
        mov r0, A_MOVE(rr10)    ; its tables hold only while it looks (MOVE_LOOKS)
        bbc r0, #7, .set
        mov r0, s_flags(rr8)
        bbc r0, #S_NOTICED, .set
        mov r0, s_mv(rr8)
        swap r0
        and r0, #$0F
        mov A_MOVE(rr10), r0
.set:   mov r1, A_MOVE(rr10)    ; MOVE_LOOKS with a distance, else not
        and r1, #~MOVE_LOOKS & $FF
        mov r0, (rr12)+
        mov s_dist(rr8), r0
        cmp r0, #0
        br z, .no
        or r1, #MOVE_LOOKS
.no:    mov A_MOVE(rr10), r1
        mov r0, (rr12)+
        and r0, #(1 << S_AHEAD) | (1 << S_RETURN) | (1 << S_FASTER)
        mov s_flags(rr8), r0
        mov r0, (rr12)+
        and r0, #$0F
        mov s_mv(rr8), r0
        mov r0, (rr12)+
        mov s_give(rr8), r0
        sll r9
        mov r0, (rr12)+
        mov r1, (rr12)+
        movw s_scr(rr8), rr0
        ret

; A projectile: its lifetime counts down, then it flies its speed's pixels its way (A_MDIR).
; It is removed when its lifetime ends or anything but an actor stops it.
move_projectile:
        mov r4, A_LIFE(rr10)
        cmp r4, #0
        br z, .fly
        dec r4
        mov A_LIFE(rr10), r4
        cmp r4, #0
        jmp z, m_remove_actor
.fly:   call m_speed_steps
        cmp r4, #0
        br z, .done
        mov move_steps, r4
.step:  mov r1, A_MDIR(rr10)
        call dir_delta
        call m_try_move
        cmp r4, #0
        jmp nz, m_remove_actor
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.done:  ret

; The actor at rr10 faces r1, walking (unless a script's animation plays).
face:   push r1
        mov r0, #ANIM_WALK
        call m_auto_anim
        pop r1
        mov A_DIR(rr10), r1
        ret

; r0, r1 = the step across and down (each -1, 0 or 1) for way r1 (DIR_*, diagonals too).
dir_delta:
        clr r8
        mov r9, r1
        sll r9
        addw rr8, #dir_deltas
        mov r0, (rr8)+
        mov r1, @rr8
        ret
dir_deltas:
        .db 0, 1, 0, $FF, 1, 0, $FF, 0  ; down, up, right, left
        .db $FF, 1, 1, 1, $FF, $FF, 1, $FF ; down-left, down-right, up-left, up-right

; A moving platform (MOVE_PLATFORM, at rr10): its speed's pixels the way it faces, through
; walls and actors, turning back every A_LIFE pixels (A_MTIMER counts them). The player
; standing on it goes with it, and a player it moves into is pushed, each a pixel at a time
; through try_move, so walls stop them. Going up, the rider moves first.
move_ride:
        call m_speed_steps
        cmp r4, #0
        jmp z, .anim
        mov move_steps, r4
.step:  mov r1, A_DIR(rr10)
        call dir_delta          ; r0, r1: its pixel
        push r1
        push r0
        call rider
        mov ride, r4
        pop r0
        pop r1
        cmp r4, #0
        br z, .self
        cmp r1, #$FF
        br nz, .self
        call carry              ; going up: the rider first
        mov r4, #2
        mov ride, r4
.self:  call shift              ; the platform
        mov r4, ride
        cmp r4, #1
        br z, .carry
        cmp r4, #2
        br z, .count
        push r1                 ; nobody on it: a player in its way is pushed
        push r0
        movw rr12, rr10
        pushw rr10
        movw rr10, #actors
        call m_actor_box
        call m_box_overlaps
        popw rr10
        pop r0
        pop r1
        cmp r4, #0
        br z, .count
.carry: call carry
.count: mov r4, A_MTIMER(rr10)  ; A_LIFE pixels, then back
        inc r4
        mov r3, A_LIFE(rr10)
        cmp r4, r3
        br c, .left
        mov r4, A_DIR(rr10)
        xor r4, #1              ; down and up, right and left
        mov A_DIR(rr10), r4
        clr r4
.left:  mov A_MTIMER(rr10), r4
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        jmp nz, .step
.anim:  mov r0, #ANIM_IDLE
        mov r1, A_DIR(rr10)
        jmp m_auto_anim

; r4 = 1 if the player stands on the actor at rr10: a platformer's player, on the ground and
; not climbing, its feet just above its top and across from it. Uses r0-r4, r7-r9, rr12.
rider:  movw rr12, rr10
        pushw rr10
        movw rr10, #actors
        clr r4
        mov r0, A_FLAGS(rr10)
        and r0, #F_ACTIVE | F_GRAVITY
        cmp r0, #F_ACTIVE | F_GRAVITY
        br nz, .out
        mov r0, A_GROUND(rr10)
        cmp r0, #0
        br z, .out
        mov r0, A_CLIMB(rr10)
        cmp r0, #0
        br nz, .out
        call feet_box
        call on_top
.out:   popw rr10
        ret

; Move the player by (r0, r1) through try_move; r0 and r1 are kept.
carry:  push r1
        push r0
        pushw rr10
        movw rr10, #actors
        call m_try_move
        popw rr10
        pop r0
        pop r1
        ret

; The actor at rr10 moves by (r0, r1), each -1, 0 or 1, whatever is there. Keeps r0, r1.
shift:  clr r4
        bbc r0, #7, .x
        mov r4, #$FF
.x:     mov r3, A_X(rr10)
        mov r2, A_XH(rr10)
        add r3, r0
        adc r2, r4
        mov A_X(rr10), r3
        mov A_XH(rr10), r2
        clr r4
        bbc r1, #7, .y
        mov r4, #$FF
.y:     mov r3, A_Y(rr10)
        mov r2, A_YH(rr10)
        add r3, r1
        adc r2, r4
        mov A_Y(rr10), r3
        mov A_YH(rr10), r2
        ret

; Fly and zigzag: its speed's pixels the way it faces, through walls and actors, coming back
; in at the other side past an edge of the screen. A zigzag also sways across its way,
; turning back every A_LIFE pixels.
move_fly:
        call m_speed_steps
        cmp r4, #0
        br z, .anim
        mov move_steps, r4
.step:  mov r1, A_DIR(rr10)
        call dir_delta
        mov r4, A_MOVE(rr10)
        and r4, #~MOVE_LOOKS & $FF
        cmp r4, #MOVE_ZIGZAG
        br nz, .go
        call sway
.go:    call wrap_move
        mov r4, move_steps
        dec r4
        mov move_steps, r4
        cmp r4, #0
        br nz, .step
.anim:  mov r0, #ANIM_WALK
        mov r1, A_DIR(rr10)
        jmp m_auto_anim

; A zigzag's step (r0, r1) gains a pixel across its way: the positive way, or the negative
; one while A_MDIR bit 0 is set, which flips every A_LIFE pixels.
sway:   mov r4, A_MTIMER(rr10)
        cmp r4, #0
        br nz, .on
        mov r4, A_MDIR(rr10)
        xor r4, #1
        mov A_MDIR(rr10), r4
        mov r4, A_LIFE(rr10)
.on:    dec r4
        mov A_MTIMER(rr10), r4
        mov r4, #1
        mov r7, A_MDIR(rr10)
        bbc r7, #0, .s
        mov r4, #$FF
.s:     cmp r0, #0
        br nz, .across
        mov r0, r4              ; flying up or down: it sways across
        ret
.across:
        mov r1, r4              ; flying across: up and down
        ret

; Move the actor at rr10 by (r0, r1), each -1, 0 or 1, through walls and actors; past an edge
; of the screen it comes back in at the other side.
wrap_move:
        push r1
        push r0
        call m_actor_box
        pop r0
        mov r3, scene_w+1       ; rr2 = the last x it can have
        mov r2, scene_w
        sub r3, box_w
        sbc r2, #0
        movw rr8, box_x         ; rr8 = x + r0 (signed)
        clr r4
        bbc r0, #7, .xa
        mov r4, #$FF
.xa:    add r9, r0
        adc r8, r4
        cmpw rr8, rr2
        br ugt, .xw
        br .xok
.xw:    movw rr8, #0            ; going right: in at the left
        bbc r0, #7, .xok
        movw rr8, rr2           ; going left: in at the right
.xok:   movw rr2, rr8
        mov A_XH(rr10), r2
        mov A_X(rr10), r3
        pop r1
        mov r3, scene_h+1       ; the same down
        mov r2, scene_h
        sub r3, box_h
        sbc r2, #0
        movw rr8, box_y
        clr r4
        bbc r1, #7, .ya
        mov r4, #$FF
.ya:    add r9, r1
        adc r8, r4
        cmpw rr8, rr2
        br ugt, .yw
        br .yok
.yw:    movw rr8, #0
        bbc r1, #7, .yok
        movw rr8, rr2
.yok:   movw rr2, rr8
        mov A_YH(rr10), r2
        mov A_Y(rr10), r3
        ret

; A projectile in a free actor slot (none free: nothing), its hitbox centred on the actor at
; rr10's, flying launch_dir (DIR_*, the diagonals too; $FF: the actor's facing) at launch_spd,
; in group launch_grp, for launch_life ticks (0: no limit). It faces the way it flies (down for
; the diagonals going down, up for those going up). The slot is cleared but for the rectangles
; it last drew, restored as usual, and no actor counts as touching it already. Keeps rr10,
; rr12, rr14, r5 and r6.
mo_launch:
        pushw rr10
        call m_actor_box          ; rect_x, rect_y = the launcher's centre
        mov r1, box_x+1
        mov r0, box_x
        mov r4, box_w
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_x, rr0
        mov r1, box_y+1
        mov r0, box_y
        mov r4, box_h
        srl r4
        add r1, r4
        adc r0, #0
        movw rect_y, rr0
        mov r1, launch_dir
        cmp r1, #$FF
        br nz, .find
        mov r1, A_DIR(rr10)
.find:  movw rr10, #actors + ACTOR_SIZE
        mov r7, #MAX_ACTORS - 1
.f:     mov r4, A_FLAGS(rr10)
        bbc r4, #0, .free
        addw rr10, #ACTOR_SIZE
        dbnz r7, .f
        popw rr10               ; no room
        ret
.free:  clr r4
        movw rr8, rr10
        addw rr8, #A_ANIM
        mov r7, #ACTOR_SIZE - A_ANIM
.c1:    mov (rr8)+, r4
        dbnz r7, .c1
        movw rr8, rr10
        addw rr8, #A_EXT
        mov r7, #ACTOR_SIZE
.c2:    mov (rr8)+, r4
        dbnz r7, .c2
        mov A_MDIR(rr10), r1
        cmp r1, #DIR_DOWN_LEFT
        br c, .face
        srl r1                  ; 4, 5: down (0); 6, 7: up (1)
        sub r1, #2
.face:  mov A_DIR(rr10), r1
        mov r0, launch_spr
        mov A_SPRITE(rr10), r0
        mov r0, #F_ACTIVE | F_VISIBLE
        mov A_FLAGS(rr10), r0
        mov r0, #MOVE_PROJECTILE
        mov A_MOVE(rr10), r0
        movw rr0, launch_spd
        movw A_SPEED(rr10), rr0
        mov r0, launch_grp
        mov A_GROUP(rr10), r0
        mov r0, launch_life
        mov A_LIFE(rr10), r0
        call m_hitbox             ; its hitbox's centre on the launcher's
        srl r2
        srl r3
        movw rr0, rect_x
        sub r1, r2
        sbc r0, #0
        br nc, .x
        movw rr0, #0
.x:     mov A_XH(rr10), r0
        mov A_X(rr10), r1
        movw rr0, rect_y
        sub r1, r3
        sbc r0, #0
        br nc, .y
        movw rr0, #0
.y:     mov A_YH(rr10), r0
        mov A_Y(rr10), r1
        clr r0
        mov A_X+1(rr10), r0
        mov A_Y+1(rr10), r0
        call m_restart_anim       ; standing, the way it faces
        call m_actor_index        ; nothing counts as touching it from before
        movw rr0, #1
        cmp r2, #0
        br z, .mask
.sh:    sll r1
        rlc r0
        dbnz r2, .sh
.mask:  com r0
        com r1
        movw rr8, #actors + A_TOUCH
        mov r7, #MAX_ACTORS
.u:     movw rr2, @rr8
        andw rr2, rr0
        movw @rr8, rr2
        addw rr8, #ACTOR_SIZE
        dbnz r7, .u
        popw rr10
        ret

; r4 = 1 unless the actor at rr10, standing on a cell's top, would step (r0: 1 right, $FF
; left) off it: the cell below its leading edge after the step is open.
ground_ahead:
        push r0
        call m_actor_box
        pop r4
        mov r1, box_y+1         ; the row below its feet
        mov r0, box_y
        add r1, box_h
        adc r0, #0
        mov r2, r1
        and r2, #7
        br nz, .yes             ; not on a cell's top (on an actor): don't judge
        call m_div8
        cmp r1, grid_h
        br nc, .yes
        push r1
        mov r1, box_x+1         ; the column its leading edge steps into
        mov r0, box_x
        cmp r4, #1
        br nz, .left
        add r1, box_w           ; its right edge after the step
        adc r0, #0
        br .col
.left:  cmpw rr0, #0
        br z, .edge
        decw rr0
.col:   movw rr2, scene_w       ; past the scene's edge: don't judge
        cmpw rr0, rr2
        br nc, .edge
        call m_div8
        mov r2, r1
        pop r1
        call m_cell_at
        clr r4
        cmp r0, #0
        br z, .no
.yes:   mov r4, #1
.no:    ret
.edge:  pop r1
        mov r4, #1
        ret
        .include "sound.s"      ; the sound driver (engine.s, sound_tick, op_music, sfx_play)
motion_end:
