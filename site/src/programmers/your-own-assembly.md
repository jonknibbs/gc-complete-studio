# Your own assembly

A game made in the editor can have routines of its own in SM8521 assembly, for what events
can't do or do too slowly. The tutorial [Your own assembly](../tutorials/your-own-assembly.md)
makes two. This page is the reference.

## Files

**Code**, in the list on the left, has the game's `.s` files. They're kept in the game's `asm`
folder and assembled in the order of their names, as one: a label in one file can be used in
another. Files in that folder with another ending are left alone, for `.include` and `.incbin`.

You can write them in the editor or in your own. **Open in your own editor** opens a file with
the program your system uses for `.s`, and what you save there comes back.

In the editor:

| Key | What it does |
|---|---|
| F12 | goes to where the name at the cursor is defined |
| Shift+F12 | lists the lines that use it |
| F9, or a click beside the line's number | makes **Play** stop there, or no longer |
| F5 | plays the game |

A line that stops the build is red, and one the build warns about is amber. The list of
problems links to each.

## Calling a routine

- The event **Call routine**, under **Other**, calls one from a script. The script goes on when
  the routine returns, in the same tick.
- **Your own assembly**, in **Game settings** and in a scene's inspector, names routines the
  engine calls by itself: every tick, as a scene starts, and as it ends. The game's are called
  in every scene, and before the scene's own.

A routine must return within the tick. The whole game waits for it.

## The rules

| | |
|---|---|
| Arguments | `ARG0` to `ARG7`: words, signed, as many as the event passes |
| Result | `rr0`, which the event can keep in a variable |
| May change | every register, and `MMU4` |
| Must keep | `MMU2`, `MMU3`, the register bank, and interrupts on |
| Ends with | `ret` |
| Room | 8 KiB for all the files, a little of it the engine's: the **Assembly** meter |
| Memory | what's in `.data`: 1004 bytes, or 620 in a game with particles, 492 with link play and 108 with both. It's zero when the game starts, and isn't saved |

Put variables in `.data`, then go back to `.program` for the code:

```
        .data
count:  .ds 2
        .program
```

## Names

The game's things have names in the code, after their ids: `VAR_` and an id is the address of
a number variable, `FLAG_` a flag's number, `SCENE_` a scene, `SOUND_` a sound effect and
`MUSIC_` a tune. `ACTOR_` and an id is an actor's number in its scene.

The engine's names a game may use are listed beside the code, with what each does: the buttons
and the stylus, the camera, the actors' records, and routines whose names start with `api_`.
Using any other of the engine's names is a warning. It works, but the next version of the
studio may move or rename it.

## Finding what's wrong

Where **Play** stops at a line, the panel on the right has the registers and the top of the
stack. **Next line** runs one line, and whatever it calls in the engine. **Go on** plays to the
next stop. Stops work in **Play**, not in **Play two**, and are forgotten when the editor closes.

Two things the console does differently from most processors:

- `movw rr0, name` reads the word **at** a name, and `movw rr0, #name` is its address.
- Arithmetic can't take a word from memory. Load it into a register first.

The instructions are listed in `docs/assembly.md` in the studio's repository.
