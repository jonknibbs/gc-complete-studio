; Engine RAM layout (extended RAM, E004-F3FB; F800- belongs to the BIOS). docs/engine.md.
; E000-F3FB is the BIOS's store and F3FC-F3FF its signature (docs/assembly.md, RAM): the
; console's BIOS keeps battery RAM at power-on only if both are whole, so the engine never
; writes E000-E003 or F3FC-F3FF but to keep them an empty, signed store (boot). F400-F7FF is
; left to the game.

; A far pointer: a memory bank, then an address in the MMU4 window (8000-9FFF), where the
; engine reads scripts and scene data. Every script and scene is referred to by the address
; of its far pointer: in the engine's banks for scenes and custom scripts, and for a scene's
; own scripts at the end of its data, in scene_ram while it runs.
        .macro farptr label
        .db bank(\label)
        .dw \label
        .endm

MAX_ACTORS = 16
ACTOR_SIZE = 32

; Actor fields (offsets into an actor record)
A_FLAGS = 0                     ; F_* bits
A_SPRITE = 1                    ; sprite id (index into `sprites`)
A_X = 2                         ; hitbox top-left: the pixel's low byte, then a fraction
A_Y = 4                         ;   (the high bytes are A_XH, A_YH: 16-bit world pixels)
A_RECT0 = 6                     ; x, y, w, h last drawn on page 0 (w = 0: nothing drawn)
A_RECT1 = 10                    ; the same for page 1
A_ANIM = 14                     ; animation id (ANIM_*)
A_DIR = 15                      ; facing (DIR_*)
A_STEP = 16                     ; step within the animation
A_TIMER = 17                    ; ticks left on this step
A_FRAME = 18                    ; frame index (word, into `frames`) being shown
A_SCRIPT = 20                   ; script run when the player talks to it (word, 0: none)
A_TX = 22                       ; where a scripted move is going (low bytes; A_TXH, A_TYH)
A_TY = 23
A_VARS = 24                     ; 4 actor variables (words)
; More of each actor's fields, in a second table with the same stride, A_EXT bytes on
; (actor_ext); reached from the actor's record with the same register.
A_EXT = $800
A_LOCKED = A_EXT + 0            ; non-zero: a script set the animation (the idle/walk states
                                ; leave it alone until it ends or is released)
A_END = A_EXT + 1               ; non-zero: the once or hold animation has ended
A_SIG = A_EXT + 2               ; the signal its animation sent this tick (0: none)
A_PAL = A_EXT + 3               ; DMPL it is drawn with (0: PALETTE)
A_FLASH = A_EXT + 4             ; ticks of flash left
A_FPAL = A_EXT + 5              ; DMPL while flashing
A_ENDSCR = A_EXT + 6            ; its animation-end script (word, 0: none)
A_VY = A_EXT + 8                ; F_GRAVITY: speed down (word, 8.8, signed; the fraction of
                                ; its y is A_Y+1)
A_GROUND = A_EXT + 10           ; F_GRAVITY: non-zero while it stands on something
A_CLIMB = A_EXT + 11            ; F_GRAVITY: non-zero while it is on a ladder
A_MOVE = A_EXT + 12             ; how it moves itself (MOVE_*; 0: only scripts move it), and
                                ; MOVE_LOOKS
A_SPEED = A_EXT + 13            ; pixels a tick (word, 8.8) for its movement and scripted
                                ; walks (0: walks go a pixel a tick)
A_ACC = A_EXT + 15              ; the fraction of a pixel it has yet to move
A_GROUP = A_EXT + 16            ; the collision group it belongs to (GROUP_*, 0: none)
A_HITBY = A_EXT + 17            ; the groups whose touch starts its hit script
A_HITSCR = A_EXT + 18           ; its hit script (word, 0: none)
A_TOUCH = A_EXT + 20            ; word: bit n = actor n of those groups touched it last tick
A_LIFE = A_EXT + 22             ; MOVE_PROJECTILE: ticks left (0: no limit); MOVE_ZIGZAG:
                                ; the pixels of each sway; MOVE_PATH: with A_MTIMER, the
                                ; address of the point it walks to (a word)
A_MTIMER = A_EXT + 23           ; MOVE_WANDER: ticks until it chooses again
A_MDIR = A_EXT + 24             ; the way it walks by itself ($FF: it stands); a projectile:
                                ; the way it flies (DIR_*, the diagonals too); zigzag: bit 0
                                ; set while it sways the negative way
A_XH = A_EXT + 25               ; the high bytes of its position (A_X, A_Y) and of where a
A_YH = A_EXT + 26               ;   scripted walk goes (A_TX, A_TY)
A_TXH = A_EXT + 27
A_TYH = A_EXT + 28
A_STOMP = A_EXT + 29            ; platformers: its stomped script (word, 0: it can't be
                                ; stomped); the player landing on its top starts it, each time
A_MIRROR = A_EXT + 31           ; 1: draw mirrored left-right

MOVE_WANDER = 1                 ; random steps
MOVE_FOLLOW = 2                 ; walks towards the player
MOVE_PATROL = 3                 ; walks the way it faces, turning back when stopped
MOVE_PROJECTILE = 4             ; flies its way (A_MDIR); removed at walls and the edges
MOVE_FLY = 5                    ; flies the way it faces through everything, wrapping round
MOVE_ZIGZAG = 6                 ; the same, swaying across its way every A_LIFE pixels
MOVE_PLATFORM = 7               ; flies its way through everything, turning back every A_LIFE
                                ; pixels; carries the player standing on it, pushes one in
                                ; its way
MOVE_FLEE = 8                   ; walks away from the player
FLEE_NEAR = 48                  ;   while they are this near (pixels between the hitboxes)
MOVE_PATH = 9                   ; walks from point to point of a path in the scene's data
                                ; (A_LIFE: the point's address, a word; phase 33)
MOVE_LOOKS = $80                ; A_MOVE's bit 7: it looks for the player (s_dist; phase 33),
                                ; with its movement type in the other bits

; Noticing the player (phase 33; motion.s, mo_sense): each actor's bits in s_flags
S_AHEAD = 0                     ; it notices the player only in front of it (its facing)
S_RETURN = 1                    ; far enough again, it walks back and moves as before
S_FASTER = 2                    ; twice its speed while it has noticed the player
S_TIRED = 5                     ; it gave up (s_give): it won't notice the player again
                                ; until they are out of its distance
S_BACK = 6                      ; walking back to where it noticed the player
S_NOTICED = 7                   ; it has noticed the player
S_LOSE = 16                     ; the player gets this many pixels further away than its
                                ; distance before it loses them (at most 255)
S_BEAT = 15                     ; s_time counts down once every S_BEAT + 1 ticks

GROUP_PLAYER = 1                ; collision groups (A_GROUP, A_HITBY)
GROUP_1 = 2
GROUP_2 = 4
GROUP_3 = 8

F_ACTIVE = 1
F_VISIBLE = 2
F_PLAYER = 4                    ; moved by the D-pad
F_SOLID = 8                     ; blocks other actors
F_MOVING = 16                   ; walking to A_TX, A_TY for a script
F_GRAVITY = 32                  ; falls (and the player jumps and climbs): platformers
F_SHMUP = 64                    ; a shmup's player: flies eight ways facing one way, A fires
F_COLLIDE = 128                 ; the scripted walk stops at solid cells and actors (AMOVEV)

; An actor's depth (d_depth): where it is drawn among the others (render, depth_sort)
DEPTH_FEET = 0                  ; by its feet (its hitbox's bottom) in top-down and point-and-
                                ; click scenes, the lower in front; by slot in the others
DEPTH_BEHIND = 1                ; under every other actor (a rug, a shadow, an animated area)
DEPTH_FRONT = 2                 ; over every other actor (a bird, a cloud)
FR_VIS = 17                     ; the most pieces of scenery in front on the screen at once
FR_SIZE = 10                    ; fr_vis's entries
FR_ENTRY = 12                   ; a table's entries: x, y (words), w, h, key (word), image
                                ;   bank, x, y in it, pen map

; Collision grid cells
CELL_SOLID = 1
CELL_ONEWAY = 2                 ; platformers: stood on from above, passed through otherwise
CELL_LADDER = 3                 ; platformers: climbed; its top is stood on as a one-way cell

ANIM_IDLE = 0
ANIM_WALK = 1
DIR_DOWN = 0
DIR_UP = 1
DIR_RIGHT = 2
DIR_LEFT = 3
DIR_DOWN_LEFT = 4               ; projectiles only (A_MDIR)
DIR_DOWN_RIGHT = 5
DIR_UP_LEFT = 6
DIR_UP_RIGHT = 7

; Pad bits (pad), as gc_core::button: U D L R Menu Pause Sound A
PAD_UP = 0
PAD_DOWN = 1
PAD_LEFT = 2
PAD_RIGHT = 3
PAD_PAUSE = 5
PAD_A = 7
; pad2: B C Power D
PAD2_B = 0
PAD2_C = 1
PAD2_D = 3
PAD2_TAP = 7                    ; the touch screen, as a button
PAD2_UP = 6                     ; pad2_new only: the stylus let go this tick

; Script threads (vm.s)
MAX_THREADS = 8
KEY_SLOTS = 9                   ; buttons scripts attach to: up down left right A B C D Pause
KEY_SIZE = 5                    ; pad mask, pad2 mask, script (far pointer's address), owner
THREAD_SIZE = 42
STACK_DEPTH = 16
T_STATE = 0                     ; TS_*
T_OWNER = 1                     ; actor the script belongs to ($FF: the scene)
T_PC = 2                        ; word
T_SP = 4                        ; stack entries in use
T_ARG = 5                       ; wait argument: actor index (TS_MOVE) or pad mask (TS_BUTTON)
T_WAIT = 6                      ; ticks left (TS_TICKS), word
T_STACK = 8                     ; STACK_DEPTH words
T_BANK = 40                     ; the memory bank its script is in (mapped at MMU4 to run)
T_KEY = 41                      ; the button slot + 1 whose script this is (0: none; check_keys)
TS_FREE = 0
TS_RUN = 1
TS_TICKS = 2
TS_MOVE = 3
TS_BUTTON = 4
TS_TEXT = 5                     ; a text box is open: A closes it
TS_CHOICE = 6                   ; a choice is open: the D-pad, A, B or a tap
TS_PASSWORD = 7                 ; the password entry screen is open (save.s, pw_tick)
TS_NUMBER = 8                   ; a number entry is open (text.s, number_tick)
TS_ANIM = 9                     ; until actor T_ARG's animation T_WAIT ends (vm.s, anim_over)
TS_SIGNAL = 10                  ; until actor T_ARG's animation sends signal T_WAIT
TS_MENU = 11                    ; a menu is open: the D-pad, A, B or a tap (text.s, menu_tick)
MAX_VARS = 256
MAX_FLAGS = 1024
PW_CHARS = 20                   ; the longest password (password.rs, MAX_CHARS)
PW_BYTES = 12                   ; its bytes, the checksum included (MAX_BYTES)
PW_TEXT = 3 * 32                ; the entry screen's text: 3 lines of up to 31, and the 0

STORE = $E000                   ; the BIOS's store: F0 00 00 FF when empty
STORE_SIG = $F3FC               ; and its signature, AA AA AA AA
        .org STORE + 4
ram_start:
ticks:      .ds 1               ; incremented by the Timer1 handler
done_ticks: .ds 1               ; ticks the main loop has run logic for
back_page:  .ds 1               ; the VRAM page being drawn (0 or 1); the other is shown
bg_bank:    .ds 1               ; DMBR of the scene's background image bank
pad:        .ds 1               ; buttons held (1 = pressed)
pad2:       .ds 1
pad_new:    .ds 1               ; pressed since the previous tick
pad2_new:   .ds 1
scene_grid: .ds 2               ; the scene's collision grid (GRID_W x GRID_H bytes)
scene_trigs: .ds 2              ; the scene's triggers (count, then TRIG_SIZE bytes each)
next_scene: .ds 2               ; scene to change to after this tick (0: none)
next_x:     .ds 2               ; where the player arrives in it (its hitbox, words)
next_y:     .ds 2
grid_cx0:   .ds 1               ; grid_hit's cell range
grid_cx1:   .ds 1
grid_cy1:   .ds 1
scene_init: .ds 2               ; the scene's init script (0: none)
lock:       .ds 1               ; non-zero: the D-pad doesn't move the player (the low
                                ; byte of the locking thread's record, plus 1)
rng:        .ds 2               ; random number state
vm_steps:   .ds 1               ; instructions left for the running thread this tick
text_open:  .ds 1               ; non-zero: the text box is showing (text.s)
text_row:   .ds 1               ; line being written
text_col:   .ds 1               ; characters written on it
text_ptr:   .ds 2               ; the string being shown
text_nest:  .ds 1               ; non-zero: drawing text_num inside the string
text_num:   .ds 7               ; a value from the string, in decimal (format_value)
text_inv:   .ds 1               ; $FF: put_char draws characters inverted
speed_acc:  .ds 1               ; fraction of a pixel the player has yet to move
move_steps: .ds 1               ; pixels the player still moves this tick
trig_in:    .ds 2               ; bit n: the player is inside trigger n
next_dir:   .ds 1               ; the player's facing in next_scene ($FF: keep it)
save_tab:   .ds 2               ; the save table being used (save.s)
save_rec:   .ds 2               ; the BIOS record's data
save_bit:   .ds 2               ; the bit being read or written
save_mask:  .ds 2               ; save_get's bit in the value
save_idx:   .ds 2               ; the variable or flag being loaded
save_n:     .ds 1               ; table entries left
scene_touch: .ds 2              ; the scene's tap and let-go scripts (words), then its regions
touch_col:  .ds 1               ; the last cell touched
touch_row:  .ds 1
tick_count: .ds 2               ; ticks since power-on
chan_inst:  .ds 6               ; the instrument whose waveform is in each channel (sound.s)
chan_period: .ds 6              ; the time constant last written to each channel
smp_state:  .ds 1               ; SMP_*: the sample playing, if any
smp_half:   .ds 1               ; 1: the low nibble is next
smp_level:  .ds 1               ; the DAC's level
smp_bank:   .ds 1               ; the memory bank in MMU4
smp_ptr:    .ds 2               ; the next byte, $8000-$9FFF
smp_count:  .ds 2               ; bytes left
plat_pad:   .ds 1               ; move_platform: the buttons held (none while locked)
plat_new:   .ds 1               ; and newly pressed
plat_dirs:  .ds 1               ; the directions it walks or climbs this tick
plat_y:     .ds 1               ; its y before a pixel's move
plat_run:   .ds 1               ; non-zero while the run button (RUN_MASK in pad2) is held
plat_jump:  .ds 1               ; JUMP_FIXED: bit 7 in a jump, and the way it keeps (PAD_LEFT, PAD_RIGHT)
ride:       .ds 1               ; move_ride: 1 the player stands on the platform, 2 carried
player_speed: .ds 2             ; the player's pixels a tick (8.8; PLAYER_SPEED at power-on)
hit_now:    .ds 2               ; check_hits: the actors touching this one now
hit_new:    .ds 2               ; and those that weren't last tick
box_x:      .ds 2               ; the box: a rectangle in the world, 16-bit x and y
box_y:      .ds 2               ;   (big-endian), then its width and height (bytes)
box_w:      .ds 1
box_h:      .ds 1
rect_x:     .ds 2               ; box_vs's other rectangle: x, y, w, h, all words
rect_y:     .ds 2
rect_w:     .ds 2
rect_h:     .ds 2
cam_x:      .ds 2               ; the camera: the world pixel at the screen's top-left
cam_y:      .ds 2
page_cam:   .ds 8               ; the camera each VRAM page was last drawn with (x, y)
scene_w:    .ds 2               ; the scene's size in pixels
scene_h:    .ds 2
grid_w:     .ds 1               ; and in collision cells
grid_h:     .ds 1
grid_bank:  .ds 1               ; the memory bank of its collision grid (at scene_grid)
bg_cols:    .ds 1               ; its background's 256x256 blocks across
bg_blocks:  .ds 2               ; the blocks' image banks, row by row (in scene_ram)
bl_x:       .ds 1               ; bg_blit: the screen rectangle left to copy,
bl_w:       .ds 1
bl_y:       .ds 1
bl_h:       .ds 1
bl_y0:      .ds 1               ;   its top and height,
bl_h0:      .ds 1
bl_pw:      .ds 1               ;   this piece's width,
bl_lx:      .ds 1               ;   its x in its block,
bl_bx:      .ds 1               ;   and its block column,
bl_page:    .ds 1               ;   and the page (DMVP)
dr_sx:      .ds 1               ; render: the frame's visible part: first source line,
dr_sy:      .ds 1               ;   first source row,
dr_w:       .ds 1               ;   width and height,
dr_h:       .ds 1
dr_x:       .ds 1               ;   and screen position
dr_y:       .ds 1
shot_wait:  .ds 1               ; ticks until a shmup's player can fire again
launch_spr: .ds 1               ; launch: the projectile's sprite,
launch_dir: .ds 1               ;   its way ($FF: the launcher's facing),
launch_spd: .ds 2               ;   speed (8.8),
launch_grp: .ds 1               ;   group
launch_life: .ds 1              ;   and lifetime
players:    .ds 16 * 6          ; music on channels 0-2, then an effect per channel
e000_end:                       ; the assembler doesn't check .ds blocks for overlap, so
                                ; crates/gc-studio/tests/layout.rs checks every block's end

        .org $E100
actors:     .ds ACTOR_SIZE * MAX_ACTORS
actors_end:
        .org $E300
threads:    .ds THREAD_SIZE * MAX_THREADS
threads_end:
d_depth:    .ds MAX_ACTORS      ; each actor's DEPTH_* (cleared by scene_start and remove_actor)
d_key:      .ds 2 * MAX_ACTORS  ; the actors drawn, in the order they are drawn, each as its
                                ;   sort key (words; the slot in the low 4 bits: depth_sort)
d_n:        .ds 1               ; how many: d_key's entries in use
d_dead:     .ds 2               ; bit n: slot n wasn't drawn when d_key was made (depth_sort)
d_feet:     .ds 1               ; non-zero: by-feet actors are sorted by their feet
d_sort:     .ds 1               ; non-zero: the keys are sorted (by feet, or a depth not by
                                ;   feet), else d_key is in slot order
depth_end:
; Scenery in front (phase 30; engine.s, fr_cull and fr_over; docs/engine.md, Depth): its
; bytes but fr_vis, which is below, before ram_end.
fr_bank:    .ds 1               ; the scene's table of pieces in front: its memory bank
fr_tab:     .ds 2               ;   and address (0: none)
fr_cx:      .ds 2               ; the camera fr_vis was made for ($FFFF: not yet)
fr_cy:      .ds 2
fr_n:       .ds 1               ; pieces in fr_vis
d_cur:      .ds 2               ; render: the key of the actor being drawn
; Noticing the player (phase 33; motion.s, look; docs/engine.md, Noticing the player): a byte
; (s_scr a word) per actor slot but the player's (slot 0, which never looks: each table's
; label is its first entry's less one). Read only for an actor with MOVE_LOOKS in A_MOVE,
; which only ASENSE sets, writing them, and which the scene's start and launch clear: so they
; need no clearing of their own.
s_dist0:    .ds MAX_ACTORS - 1  ; s_dist: pixels between hitboxes at which it notices the
                                ;   player (0: it doesn't)
s_flags0:   .ds MAX_ACTORS - 1  ; s_flags: S_* bits
s_mv0:      .ds MAX_ACTORS - 1  ; s_mv: its movement type (MOVE_*) once it has noticed the
                                ;   player, and in the high 4 bits the one it had before
s_give0:    .ds MAX_ACTORS - 1  ; s_give: after how long it gives up (in S_BEAT + 1 ticks; 0:
                                ;   never)
s_time0:    .ds MAX_ACTORS - 1  ; s_time: how much of that is left
s_scr0:     .ds 2 * MAX_ACTORS - 2 ; s_scr: the script it starts as it notices the player (0:
                                ;   none)
s_cur:      .ds 1               ; look (phase 33): the slot being looked at
s_dist = s_dist0 - 1
s_flags = s_flags0 - 1
s_mv = s_mv0 - 1
s_give = s_give0 - 1
s_time = s_time0 - 1
s_scr = s_scr0 - 2
trig_msk:   .ds 2               ; trig_mask's last answer (trig_box, below)
fr_end:
        .org $E4FE
cur_level:  .ds 2               ; the level playing (ENGINE_LEVEL): just below vars, so a save
                                ; or password reaches it as variable $FFFF
        .org $E500
vars:       .ds 2 * MAX_VARS    ; global variables (words)
flags:      .ds MAX_FLAGS / 8
pw_tab:     .ds 2               ; the password table (save.s)
pw_bytes:   .ds 1               ; the password's length in bytes, the checksum included
pw_chars:   .ds 1               ; and in characters
pw_len:     .ds 1               ; characters typed on the entry screen
pw_cur:     .ds 1               ; the selected key (0-31)
pw_buf:     .ds PW_BYTES + 1    ; the checksum, the packed variables, a spare byte
pw_syms:    .ds PW_CHARS        ; the typed characters (0-31)
pw_text:    .ds PW_TEXT         ; the text box's string
tb_top:     .ds 1               ; the text box's first screen row: BOX_Y, or 0 at the top
tb_base:    .ds 2               ; the VRAM cell of its first character (text.s, box_at)
num_val:    .ds 2               ; a number entry's value, least and most (text.s), each
num_min:    .ds 2               ;   biased (xor $8000) so unsigned compares order them
num_max:    .ds 2
num_hold:   .ds 1               ; ticks a direction has been held (text.s, number_tick)
keys:       .ds KEY_SIZE * KEY_SLOTS ; scripts attached to buttons (engine.s, check_keys)
keys_end:
scr_fx:     .ds 1               ; the screen effect every pen map goes through (pal_fx): 0
                                ; none, 1-3 that many shades darker, FX_WHITE all white
next_fx:    .ds 1               ; the transition into next_scene: 0 a cut, FX_FADE, FX_FLASH
shake_t:    .ds 1               ; ticks the screen still shakes (SHAKE)
shake_s:    .ds 1               ; by this many pixels
sh_x:       .ds 1               ; the shake's offset in the frame being drawn (signed)
sh_y:       .ds 1
cur_scene:  .ds 2               ; the scene playing (its word, as SCENE names it): engine.scene
last_choice: .ds 1              ; the option last picked in a choice (B's cancel too): engine.choice
pt_box:     .ds 2               ; printed rows in a panel (text.s, pt_setbox; bit n: row n), and
pt_btop:    .ds 2               ;   of those, the ones with its top edge
pt_bbot:    .ds 2               ;   and its bottom edge
mn_pan:     .ds 3               ; the open menu's panel (menu.s, MN_BOX): its left and right
                                ;   edges' columns, and its last row
; Scenery in front (phase 30; engine.s, fr_cull and fr_over; docs/engine.md, Depth)
; (its other bytes are after depth_end)
fr_vis:     .ds FR_VIS * FR_SIZE ; the pieces the screen shows: x0, x1, y0, y1 (on the screen,
                                ;   ends excluded), the source line and row less x0 and y0,
                                ;   image bank, pen map, key (word)
trig_box:   .ds 6               ; the box (box_x to box_h) trig_msk is the answer for (x $8000:
                                ;   none in this scene yet)
ram_end:
        .org $E100 + A_EXT
actor_ext:  .ds ACTOR_SIZE * MAX_ACTORS ; the A_EXT fields (cleared by scene_start)
actor_ext_end:
SCENE_MAX = 1024                ; the most bytes a scene's data takes
        .org $EB00
scene_ram:  .ds SCENE_MAX       ; the scene's data, copied at its start
scene_ram_end:

; Printed text (text.s, PRINT): a character a cell in rows 12 pixels apart and columns 6
; apart, on top of the picture, kept until cleared or the scene changes.
PT_COLS = 33
PT_ROWS = 13
PT_ROW_H = 12                   ; a row of text is 12 pixels below the last
        .org $EF00
pt_cells:   .ds PT_COLS * PT_ROWS ; a character a cell (bit 7: light ink); 0 empty
pt_cells_end:
pt_rows:    .ds 4               ; per page, the rows to draw again (bit n: row n)
pt_wipe:    .ds 4               ; per page, the rows whose cells changed: their background
                                ; strip is restored before the actors are drawn
pt_buf:     .ds PT_COLS + 1     ; PRINT's string with its values written out
pt_col:     .ds 1               ; PRINT's operands
pt_row:     .ds 1
pt_ink:     .ds 1
pt_mask:    .ds 2               ; the rows print_draw draws
pt_live:    .ds 2               ; the rows holding text (bit n: row n)
pt_used:    .ds 1               ; not 0 once anything is printed (until all is cleared, or a new
                                ; scene): without it, nothing marks or draws rows
pt_end:

; The open menu (text.s, MENU): its options are printed text. A slot is a place an option
; shown is in, in order: down one column, or along two side by side, row by row.
MENU_MAX = 8
MN_TWO = 1                      ; mn_flags: two columns
MN_WRAP = 2                     ; the cursor wraps round from the last to the first
MN_LIGHT = 4                    ; light ink
MN_SPRITE = 8                   ; the cursor is an actor (mn_aptr), not '>'
MN_STEP2 = 16                   ; the options are two rows apart
MN_PAUSE = 32                   ; the game holds still while it is open (menu_open = 2)
menu_open:  .ds 1               ; not 0 while a menu waits: the player and the buttons stop;
                                ; 2: a pause menu, and nothing but its thread runs (update)
mn_cnt:     .ds 1               ; MENU's operands: the options
mn_col:     .ds 1               ; the cursor's column (the text is two to its right)
mn_col2:    .ds 1               ; the second column's
mn_row:     .ds 1               ; the first slot's row
mn_flags:   .ds 1
mn_cancel:  .ds 1               ; the option B picks ($FF: none)
mn_dx:      .ds 1               ; the cursor actor's hitbox from the cursor's cell (signed)
mn_dy:      .ds 1
mn_aptr:    .ds 2               ; the cursor actor
mn_mask:    .ds 1               ; the options shown (bit n: option n), shifted as they're read
mn_i:       .ds 1               ; the option being read
mn_n:       .ds 1               ; the slots
mn_sel:     .ds 1               ; the slot the cursor is at
mn_opt:     .ds MENU_MAX        ; each slot's option
mn_w:       .ds MENU_MAX        ; each slot's text length
mn_end:

; Objects (save.s; docs/engine.md, Objects): things that stay where they were left, across
; scenes and in the save. The game's table `g_obj` (in the save bank) holds each one's fixed
; part; this holds where each is: OBJ_SIZE bytes an object, in the table's order.
OBJ_MAX = 64
OBJ_SIZE = 4
OB_ROOM = 0                     ; the scene's index (scene data), or OB_CARRIED or OB_GONE
OB_CX = 1                       ; its hitbox's top-left, in 8x8 cells
OB_CY = 2
OB_SLOT = 3                     ; its actor in the scene playing ($FF: none)
OB_CARRIED = $FF
OB_GONE = $FE
GO_SIZE = 10                    ; g_obj: a count, then per object its sprite, actor flags
GO_SPRITE = 0                   ;   (F_*), home room and home cells, the talk script its
GO_FLAGS = 1                    ;   actor gets (word: picking it up; 0 none), its name in the
GO_ROOM = 2                     ;   inventory (word: a string in the save bank; 0 none) and
GO_TALK = 5                     ;   its hitbox's height
GO_NAME = 7
GO_H = 9
INV_MAX = 8                     ; the most objects carried
INV_NAME = 16                   ; a name in the inventory's menu: 15 characters, then 0
cur_room:   .ds 1               ; the scene playing's index (scene data): engine.room
ob_left:    .ds 1               ; objects still to look at (ob_spawn)
objects:    .ds OBJ_SIZE * OBJ_MAX
objects_end:
ob_i:       .ds 1               ; the object an opcode names (ob_ptrs)
inv_n:      .ds 1               ; objects carried
inv_used:   .ds 1               ; the object last picked in the inventory ($FF: none)
inv_list:   .ds INV_MAX         ; the objects carried, in the order they were picked up
inv_pc:     .ds 2               ; INVMENU: the script's PC while the menu reads inv_ops
inv_ops:    .ds 10 + 2 * INV_MAX ; MENU's operands for the carried objects
inv_text:   .ds INV_NAME * INV_MAX ; their names
inv_end:
tap_res:    .ds 1               ; TAP: what the tap was on (0 nothing, 1 the player, 2 an actor
                                ;   in reach, 3 one out of reach): engine.tap
tap_actor:  .ds 1               ; TAP: that actor's slot, for TALK
tap_d:      .ds 2               ; TAP: how far the nearest actor so far is
tap_end:
; The HUD (hud.s; docs/engine.md, HUD): elements kept up to date by the engine, in a band at
; the top or bottom of the screen that the world isn't drawn in, or over the scene. A scene's
; data names its HUD's table (hud_set copies it here): the place, the band's height and paper,
; the element count and the text's length, then EL_SIZE bytes an element, then the text
; (with each bar's, icons' or picture's X_* bytes among it).
HUD_MAX = 16                    ; elements
HUD_TEXT = 144                  ; bytes of the elements' fixed text and X_* bytes
EL_SIZE = 10
E_KIND = 0                      ; EK_*
E_FLAGS = 1                     ; EF_*
E_X = 2                         ; its first cell's screen x and y (the band's rows are the
E_Y = 3                         ;   screen's)
E_VAR = 4                       ; a number's, bar's or icons' variable (an index into vars)
E_LEN = 5                       ; its cells: a number's digits, or its text's length
E_STYLE = 6                     ; ES_*
E_TEXT = 7                      ; its text, or its X_* bytes, from hud_text
E_LAST = 8                      ; a number's value when last looked at, a bar's or icons'
                                ;   split (fill_of), a picture's width (word)
EK_TEXT = 0
EK_NUMBER = 1
EK_BAR = 2                      ; a bar: its full strip to the split, its empty strip after
EK_ICONS = 3                    ; icons: the same, the strips pictures repeated
EK_PIC = 4                      ; a picture: its full strip, whole
X_BANK = 0                      ; a bar's, icons' or picture's bytes in hud_text: the image
X_FX = 1                        ;   bank of its strips, the full strip's place on it,
X_FY = 2
X_EX = 3                        ;   the empty strip's,
X_EY = 4
X_W = 5                         ;   its size on the screen,
X_H = 6
X_N = 7                         ;   the units it is drawn in (fill_of),
X_STEP = 8                      ;   the pixels a unit, a half unit's (ES_HALF), those before
X_HW = 9                        ;   the first unit,
X_OFF = 10
X_MAX = 11                      ;   and its maximum: a number, or (ES_MAXVAR) a variable's
                                ;   index in its low byte (word, high byte first)
EF_SHOWN = 1
EF_DRAW = 2                     ; << the page: still to be drawn on page 0 (2) or 1 (4)
EF_WIPE = 8                     ; << the page: over the scene, its background still to be
                                ;   restored on page 0 (8) or 1 (16)
ES_PAD = 3                      ; a number's padding: 0 none (the value, then spaces), 1
ES_ZERO = 1                     ;   zeros before it, 2 spaces before it
ES_SPACE = 2
ES_LIGHT = $80                  ; light ink
ES_FROM = 3                     ; where a bar fills from: the left (0), the right (1) or
FROM_LEFT = 0                   ;   the bottom (2)
FROM_RIGHT = 1
FROM_BOTTOM = 2
ES_HALF = 4                     ; two units an icon: the second at X_HW
ES_MAXVAR = 8                   ; the maximum is a variable
HUD_OVER = 1                    ; hud_on: over the scene
HUD_TOP = 2                     ;   a band at the top
HUD_BOTTOM = 3                  ;   at the bottom
hud_on:     .ds 1               ; 0: no HUD, else HUD_*
hud_h:      .ds 1               ; the band's height (a multiple of 4)
hud_paper:  .ds 1               ; its shade (0-3)
hud_n:      .ds 1               ; elements
hud_tlen:   .ds 1               ; bytes of text
hud_y0:     .ds 1               ; the band's first screen row
hud_all:    .ds 1               ; bit n: page n draws the band and every element again
hud_dirty:  .ds 1               ; bit n: page n has an element to draw (hud_pre)
hud_mark:   .ds 2               ; hud_draw: the rows of printed text marked on this page
hud_pg:     .ds 1               ; hud_draw: not 0 when this page draws it all
view_y0:    .ds 1               ; the world's part of the screen (the view): its first
view_h:     .ds 1               ;   row and its height (0 and SCREEN_H without a band)
view_cy:    .ds 2               ; draw_page: the world row at the view's top (cam_y + view_y0)
hud_els:    .ds EL_SIZE * HUD_MAX
hud_text:   .ds HUD_TEXT
hud_ids:    .ds HUD_MAX         ; each element's id, for HUDSHOW and HUDHIDE (0: none)
hud_hide:   .ds 1               ; not 0: the whole HUD is hidden (HUDHIDE $FF)
hud_end:

; Link play (phase 26, link.s; docs/link.md): in a game built with LINK only, in the top
; half of the RAM left to the game (F600-F7FF), cleared by lk_boot.
LK_OFF = 0                      ; lk_state: no link
LK_SEARCH = 1                   ;   looking for the other console
LK_ON = 2                       ;   linked
LK_OTHER = 3                    ;   searching, and the console that answered has another game
LK_BUILD = 4                    ;   searching, and it has another build of this one
LK_LOST = 5                     ;   given up (B) or lost: closed
LK_DESYNC = 6                   ;   the consoles' games differed: closed
LK_BUF = 64                     ; each ring's bytes (a power of 2)
LK_PK = 35                      ; the longest packet (DATA)
LK_NSLOT = 8                    ; ticks of input kept (link.s, LK_SLOTS)
LK_P2_SLOT = 15                 ; player 2's actor ($player2)
IE0_LINK = $08                  ; IE0 while linked: the UART's interrupt (Timer0's off)
        .if LINK
        .org $F600
lk_ram:
lk_ie0:     .ds 1               ; IE0 as it runs (dma_go puts it back): IE0_RUN, or IE0_LINK
lk_lost:    .ds 2               ; the scene to go to if the link is lost (0: none)
lk_desyncs: .ds 2               ; desyncs seen since power-on
lk_clr:                         ; from here, cleared when the link opens
lk_state:   .ds 1               ; LK_*: engine.link
lk_seat:    .ds 1               ; linked: 0 player 1, 1 player 2
lk_mode:    .ds 1               ; linked: LM_HAND, LM_COPY joining, LM_PLAY in lockstep
lk_fresh:   .ds 1               ; not 0: START was just heard or sent (its scene first)
lk_num:     .ds 2               ; our HELLO number
lk_peer:    .ds 2               ; the other console's
lk_heard:   .ds 1               ; 1: we have heard the other console
lk_timer:   .ds 1               ; ticks to the next HELLO or ALIVE
lk_quiet:   .ds 1               ; ticks since anything was heard
lk_chunk:   .ds 1               ; joining: the next chunk of the copy to send, or to take
lk_ctimer:  .ds 1               ; joining: ticks to sending again
lk_t:       .ds 2               ; playing: the link tick (the next to run)
lk_wrun:    .ds 1               ; ticks this one has waited, to the next RESEND
lk_thr2:    .ds 1               ; bit n: thread n is player 2's
lk_tfree:   .ds 1               ; player 2's turn: the threads free before it
lk_p2mode:  .ds 1               ; player 2's turn: 1 with its actor, 0 its buttons only
lk_bad:     .ds 2               ; packets with a bad checksum
lk_over:    .ds 2               ; bytes lost: the receive ring full, a packet that didn't fit
lk_waits:   .ds 2               ; ticks that waited for an input
lk_resends: .ds 2               ; RESENDs sent
lk_p2in:    .ds 6               ; player 2's input this tick: pad, pad2, pad_new, pad2_new,
                                ;   touch_col, touch_row
lk_prev1:   .ds 2               ; each player's pad and pad2 the tick before
lk_prev2:   .ds 2
lk_trig2:   .ds 2               ; player 2's trig_in
lk_acc2:    .ds 1               ; player 2's speed_acc
lk_otag:    .ds LK_NSLOT        ; our input, slot t % 8: its tick (low byte), pad, pad2, the
lk_opad:    .ds LK_NSLOT        ;   cell touched, and the hash sent with it (of tick t - D)
lk_opad2:   .ds LK_NSLOT
lk_ocell:   .ds LK_NSLOT
lk_osh:     .ds LK_NSLOT
lk_ohash:   .ds LK_NSLOT        ; our state's hash at the start of tick t
lk_ftag:    .ds LK_NSLOT        ; the other console's input, likewise
lk_fpad:    .ds LK_NSLOT
lk_fpad2:   .ds LK_NSLOT
lk_fcell:   .ds LK_NSLOT
lk_fhash:   .ds LK_NSLOT
lk_rxh:     .ds 1               ; the receive ring: uart_irq writes at its head
lk_rxt:     .ds 1
lk_txh:     .ds 1               ; the transmit ring: uart_irq sends from its tail
lk_txt:     .ds 1
lk_pkn:     .ds 1               ; bytes of the packet being received
lk_pk:      .ds LK_PK           ; the packet being received
lk_out:     .ds LK_PK           ; the packet being queued
lk_rx:      .ds LK_BUF
lk_tx:      .ds LK_BUF
lk_end:
        .endif

; Particles (phase 24, particles.s; docs/engine.md, Particles): in a game built with
; PARTICLES only, in the first 384 bytes of the RAM left to the game (F400-F57F), cleared at
; boot and at each scene's start. A record (P_SIZE bytes) a particle; P_LIFE 0 is a free one,
; whose rectangles may still wait to be restored.
PA_MAX = 16                     ; particles at once
P_LIFE = 0                      ; ticks left (0: free)
P_FX = 1                        ; its effect
P_XH = 2                        ; world x: pixel (word), then its fraction
P_XL = 3
P_XF = 4
P_YH = 5                        ; world y, the same
P_YL = 6
P_YF = 7
P_VX = 8                        ; speed across, 8.8 pixels a tick, signed (word)
P_VY = 10                       ; speed down
P_FRAME = 12                    ; the effect's frame showing
P_FT = 13                       ; ticks left on it
P_R0 = 14                       ; the rectangle drawn on page 0: x, y, then w << 4 | h (0: none)
P_R1 = 17                       ; on page 1
P_SIZE = 20
PA_SEED = $ACE1                 ; pa_rng at each scene's start
; An emitter (EM_SIZE bytes), started by a script or a scene's weather: a burst of its effect
; every PE_EVERY ticks, until its bursts run out, a script stops it or its actor is gone.
EM_MAX = 4                      ; emitters at once
LAND_AIR = 8                    ; ticks in the air that make coming down a landing (pa_lands)
EM_FX = 0                       ; its effect + 1 (0: free)
EM_ACT = 1                      ; the actor it follows (its address, a word; 0: none)
EM_X = 3                        ; where it is in the world, or from its actor's place (word)
EM_Y = 5
EM_T = 7                        ; ticks to its next burst
EM_LEFT = 8                     ; bursts left (word, 0: for ever)
EM_SIZE = 10
        .if PARTICLES
        .org $F400
pa_ram:
pa_pool:    .ds P_SIZE * PA_MAX
pa_rng:     .ds 2               ; the particles' own random generator (as rng; not the game's)
pa_alive:   .ds 1               ; particles alive (engine.particles)
pa_drop:    .ds 2               ; particles dropped with the pool full, since power-on
pa_x:       .ds 2               ; pa_burst: where, in the world
pa_y:       .ds 2
pa_n:       .ds 1               ;   particles left to make
pa_fxn:     .ds 1               ;   the effect
pa_t:       .ds 1               ; pa_burst: a value being made
pa_dr:      .ds 6               ; pa_draw: x, y, w, h on the screen, the source's x and y;
                                ;   pa_emit: the actor to follow (word)
pa_held:    .ds 1               ; pa_tick: not 0 while the game is paused or the text box open
pa_em:      .ds EM_SIZE * EM_MAX
pa_land:    .ds 1               ; a platformer scene's landing: the effect + 1 (0: none)
pa_air:     .ds 1               ;   ticks the player has been in the air (255 at most)
pa_end:
        .endif

; The game's own assembly (phase 15, user.s): in a game built with ASM only, what is left of
; the RAM the engine leaves alone (F400-F7FF): its own few bytes, then the game's, cleared by
; ua_boot. Particles have F400-F57F, link play F600-F7FF.
        .if LINK
UA_TOP = $F600
        .else
UA_TOP = $F800
        .endif
        .if ASM
        .if PARTICLES
        .org $F580
        .else
        .org $F400
        .endif
ua_ram:
ua_fn:      .ds 2               ; op_asm: the routine to call
ua_n:       .ds 1               ;   and the arguments still to pop
            .ds 1
ua_args:    .ds 16              ; its arguments (words; ARG0-ARG7 in user.s)
ua_game:                        ; from here, the game's
        .endif
