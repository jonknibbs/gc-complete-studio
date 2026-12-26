# Your own assembly

This tutorial carries on from [Your first game](first-game.md). Events can do most things,
but not everything: some jobs would take a page of them, and some need doing on every tick
for less than a script costs. For those, a game can have **routines of its own**, written in the
console's assembly language.

You'll write two: a dice roll that the old man calls, and an echo that walks where the
player walked half a second ago. You don't need to know assembly to follow along, but this
page doesn't teach it. For that, see the assembly guide in the studio's repository,
`docs/assembly.md`.

## 1. A code file

Click the **+** beside **Code** in the list on the left. Name the file *dice* and click
**Create**.

The new file opens with a small routine in it. A routine starts at its **label**, a name at
the start of a line with a colon after it, and ends with `ret`. The words a script passes
it are in `ARG0` to `ARG7`, and the number it leaves in `rr0` goes back to the script.

Select everything (**Ctrl+A**) and put this in its place:

```
; The total of some dice: ARG0 of them, with ARG1 sides each.
roll:   movw rr12, ARG0         ; the dice left to roll
        movw rr14, #0           ; the total
.die:   call api_random         ; rr0 = 0 to 65535
        movw rr2, ARG1
        call api_div            ; rr8 = what's left over: 0 to sides - 1
        addw rr14, rr8
        incw rr14               ; so 1 to sides
        decw rr12
        br nz, .die
        movw rr0, rr14          ; what the script gets
        ret
```

`api_random` and `api_div` are the engine's. Every name you can use is listed on the right,
with what it does; clicking one puts it at the cursor.

![The dice file, with the names it can use](../images/asm-01-dice.png)

The strip under the text tells you about the line the cursor is on: where it is in the
cartridge, its bytes, and how many of the processor's cycles it takes. There are about
92,000 cycles in a frame.

## 2. Calling it

Open **Garden** and click the old man. Under **Scripts**, his line is there already. Below it:

1. **+ Event**, **Other**, **Call routine**. **roll** is picked already, as it's the only one.
2. Click **Pass it a number** twice. Type *3* in **ARG0** and *6* in **ARG1**: three dice with six
   sides.
3. Tick **Keep what it returns**. Under **In the variable**, pick **+ New variable**, type
   *luck* and press **Enter**.
4. **+ Event**, **Text**, **Show text**, with the text *You rolled {$luck}.*

![The old man's script: luck is what roll gives back](../images/asm-02-call.png)

Press **Play**, go through the door and talk to him. After his line, he rolls: something from
3 to 18.

![A roll](../images/asm-03-rolled.png)

## 3. An echo

The second routine isn't called by a script. The engine calls it by itself, on every tick.

Open **Start**. Click **New actor**, name it *Echo*, and untick **Solid**, or the player would
bump into it. Then click **+** beside **Code** again, name the file *echo*, and put this in it:

```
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
```

What a routine wants to remember goes in `.data`, which is memory of the game's own.

Now tell the engine to call them. Open **Start** and click an empty part of the floor, so the
scene's own settings show. At the bottom of the inspector, under **Your own assembly**, pick
**begin** for **Scene starts** and **follow** for **Every tick**.

![The scene's hooks](../images/asm-04-hooks.png)

Press **Play** and walk about. The echo follows.

![The echo, half a second behind](../images/asm-05-echo.png)

## 4. Stopping at a line

When a routine goes wrong, you can stop the game inside it. Open **echo** and click beside the
number of the line `follow: movw rr2, now`: a red dot appears. Press **Play**. The game
stops there, before the line runs, and the panel on the right shows the processor's registers.
The first stop comes on the very first tick, before the room is even drawn.

![Stopped at a line](../images/asm-06-stopped.png)

**Next line** runs one line, and **Go on** plays to the next stop, which is a tick later here.
The link at the top of the panel goes back to the code. Click the dot again to take it away.

## What you learned

- **Code** holds files of assembly that go in the game. They share 8 KiB, shown by the
  **Assembly** meter.
- **Call routine** calls one from a script, passes it numbers, and keeps what it gives back.
- The engine can call routines by itself: every tick, as a scene starts and as it ends, in one
  scene (its inspector) or in all of them (**Game settings**).
- A red dot beside a line stops the game there.

The page [Your own assembly](../programmers/your-own-assembly.md) has the rules: what a routine
may change, what memory it has, and what to do when it doesn't fit.
