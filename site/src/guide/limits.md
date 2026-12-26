# Limits

The Game.com is a small machine, and a game has to fit in it. The **meters** at the right of the
status bar, along the bottom of the editor, show how full each space is. A meter turns amber
at 75% and red at 90%; hover over it to see its figures and what it holds. **Code** starts most of the way along, because the engine
takes about 9 KiB of it in every game: its colour counts only your game's part, so it stays
green until your game fills most of what's left.

| Meter | What fills it |
|---|---|
| Code | the engine and your game's tables (sprites, animations, frames, and a few bytes a scene) share 16 KiB |
| Banks | the cartridge's 16 KiB banks: pictures, recordings, music and sounds, and your scripts and scenes |
| Numbers | number variables: the game's, plus the most any one scene has |
| Flags | flags, and a flag for each collectable placed |
| Assembly | your own assembly, in a game with some: the fuller of its 8 KiB bank and its memory |
| Save data | the bits the saved variables, objects and collectables take |
| Particles | the most [particles](particles.md) any scene has at once |
| CPU | about how much of each frame the scene open takes, or the game's busiest scene when none is open |

## When a scene slows down

The console draws 60 pictures a second. A scene with too much going on takes longer than that
over each one, and drops to 30: the game keeps its speed, but moves less smoothly. The **CPU**
meter tells you before you press Play. It counts the scene at its busiest, with the player
walking and everything on the screen moving, and turns red past 60%, where the build warns too.

With nothing selected in a scene, open **What the CPU spends it on** in its panel to see what
takes the most. As a guide, of each frame:

| Thing | Takes about |
|---|---|
| The engine and the player | 7% in point and click, 14% in a top-down game, 18% in a platformer |
| The camera moving | 6% |
| An actor standing still | 3%, or 5% for a 32 by 32 one |
| An actor that wanders | 5% |
| An actor that patrols | 7%, or 11% in a platformer |
| An actor that chases the player | 9% |
| An actor off the screen | 1% to 5% |
| A [particle](particles.md) | 4% |
| An event in a script that runs every tick | 2% |
| Text printed again every tick | 18% |
| Music | 3% |
| A recording, while it plays | 35% |

To make a scene quicker, put fewer actors on the screen at once, let some stand instead of
walk, and add a short wait to scripts that loop. **Game settings**, **Speed** changes where the
warning starts. The meter can't count [your own assembly](../programmers/your-own-assembly.md). The figures come from the emulator, so leave some room for the real console.

## The numbers

| Limit | Value |
|---|---|
| Cartridge | up to 2 MiB |
| Number variables (the game's plus the largest scene's) | 256 |
| Flags (a collectable placed is one) | 1024 |
| A save | 472 bits (59 bytes) |
| A password | 88 bits (20 characters) |
| Actors in a scene, the player, projectiles, objects and collectables included | 16 |
| Triggers in a scene | 16 |
| Touch regions in a scene | 32 |
| Scripts running at once when a scene starts (at the start and every tick scripts) | 8 |
| A script | 8 KiB |
| A scene's data: its triggers, actors and touch regions, and 3 bytes a script | 1024 bytes |
| Different sprite frames | as many as fit in the code space above, 8 bytes each |
| Animations that scripts play, by name, in the whole game | 253 |
| Frames in one animation (in each facing) | 255; 128 for ping-pong, which plays its middle frames twice |
| Signals | 255 |
| A recording | about 26 seconds |
| A background | 2040 by 2040 pixels |
| Scenery in front of characters on the screen at once ([Depth](depth.md)) | 17 pictures |
| Scenery in front of characters in a scene | 255 pictures |
| [Particles](particles.md) on the screen at once | 16 |
| Emitters running at once, the scene's weather among them | 4 |
| A particle's picture | 8 by 8 pixels |
| [Your own assembly](../programmers/your-own-assembly.md) | 8 KiB, and 1004 bytes of memory (620 with particles, 492 with link play, 108 with both) |
| Text | 3 lines of 31 characters a box; 2 with a question's answers, 1 with 3 or 4 answers |
| Numbers | -32768 to 32767, whole |

When something doesn't fit, the build says what and where, in the list of problems.
