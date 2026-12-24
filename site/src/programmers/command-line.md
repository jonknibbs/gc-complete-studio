# The command line

`gcs` is the studio's command-line tool. Build it with the rest of the studio:

```text
cargo build --release
```

and run it as `target/release/gcs` (`gcs.exe` on Windows).

## Building a game

```text
gcs studio build examples/demo
gcs studio build my-game -o out/game.tgc
```

builds a game folder made with the editor into a cartridge image, the same as **Export**. By
default it goes to `build/<name>.tgc` inside the folder. Beside it go:

| File | What |
|---|---|
| `.tgc` | the cartridge image |
| `.sym` | every label in the game, as `bank:address name`, for debuggers |
| `.map` | JSON: where each variable, scene and event is in memory |
| `.s` | the assembly the compiler wrote, engine included, for reading and debugging |

Problems are listed with the file and the place in it, such as
`scenes/house.json: actors.a_old_man.scripts.interact[2]: "v_x" doesn't exist`, and the build
reports all it can find, not just the first. The build fails if there are any.

This makes the command line suit scripts and continuous integration: a game kept in git can
be built and checked on every change.

## Assembly

```text
gcs asm game.s -o out/game.tgc
```

assembles a program written by hand in SM8521 assembly, the Game.com's processor, into a
cartridge, with a `.sym` file beside it. The studio's repository has a guide to writing a
Game.com game this way, `docs/assembly.md`, which works through a small complete game,
`examples/asm/starfall`.

```text
gcs img -o out/sprites.bin art/marble.png ant=art/ant-walk.png@6x6 art/hero.aseprite
```

packs pictures (PNG, JPEG or Aseprite) into one image bank for such a game, converted to the
four shades as the editor converts sprites. It writes the bank (`sprites.bin`, to `.incbin`)
and `sprites.s`, constants for where each picture went, such as `MARBLE_X` and `MARBLE_W`.
`@WxH` cuts a sheet into frames, and an Aseprite file's frames and tags come with it; a
picture's frames stay together in rows. `--png` also writes the packed sheet as a picture.

## Making and changing games without the editor

These commands make, change, check and play a game with no window: the studio's headless
mode. Use them in scripts and continuous integration, or let an AI agent use them (see
[Making games with an AI agent](ai-agents.md)). They work on a game's folder, the same one
the editor opens.

```text
gcs project new quest --starter top-down --name Quest
gcs project show quest
gcs project do quest add-variable name=talks
gcs check quest
gcs play quest --frames 120 --shot quest.png
```

| Command | What |
|---|---|
| `gcs project new DIR` | a new game. `--starter` is `room` (the default), `top-down`, `platformer`, `shmup` or `point-click`; `--name` names it |
| `gcs project show DIR` | its scenes, actors, triggers, doors, sprites, backgrounds, variables, scripts and HUD |
| `gcs project ops` | every operation `do` can run, with its arguments |
| `gcs project do DIR OP ARG=VALUE...` | one change to the game |
| `gcs project do DIR --ops FILE` | several changes as one step, from a JSON list. If one fails, none is made |
| `gcs project log DIR` | the changes made with these commands, numbered |
| `gcs project undo DIR` | takes the latest change back |
| `gcs project restore DIR N` | goes back to before change N |
| `gcs check DIR` | the errors and warnings, with what to do about the common ones, and the budget |
| `gcs play DIR` | plays the game (below) |
| `gcs library list` | the library's assets, by key; `--kind` and `--tag` narrow it |
| `gcs library show KEY` | one asset; `--png OUT` writes its picture |
| `gcs guide [PART]` | the guide written for AI agents, which also describes every script event |
| `gcs mcp` | the same commands as an MCP server |

Name scenes, actors, sprites and the rest by their name or their id. In `ARG=VALUE`, a value
that reads as JSON is JSON, `@FILE` reads JSON from a file, and anything else is text. An
`--ops` file looks like this:

```json
[{"op": "add-scene", "name": "Cave"},
 {"op": "add-actor", "scene": "Cave", "sprite": "sprites/enemies/slime"}]
```

A change is refused while the game is open in the editor with unsaved changes. `--force`
makes it anyway. `do` also says whether the game still builds. A change that stops it building
is still made, so that the next one can put it right.

### Playing with no window

`gcs play` builds the game and runs it in the emulator. `--input` gives the steps, as a JSON
list or a file holding one, run in order:

```json
[{"hold": ["right"], "until": "engine.scene == cave", "within": 400},
 {"press": "a"},
 {"until": "talks >= 1", "within": 600},
 {"shot": "cave.png"}]
```

| Step | What |
|---|---|
| `{"wait": 60}` | runs 60 frames (about a second) with nothing pressed |
| `{"hold": ["right", "a"], "frames": 40}` | holds buttons for 40 frames, then lets go |
| `{"hold": ["right"], "until": "...", "within": 400}` | holds buttons until something is true |
| `{"press": "a"}` | presses a button and lets go |
| `{"tap": [96, 72]}` | taps the touch screen at that pixel |
| `{"until": "talks >= 1", "within": 600}` | waits until something is true. The run fails if it isn't within that many frames |
| `{"shot": "door.png"}` | takes a screenshot |
| `{"watch": ["talks", "scene"]}` | notes variables' values at that moment (`[]` for all) |
| `{"actors": true}` | notes where the player and the actors are |

The buttons are `up`, `down`, `left`, `right`, `a`, `b`, `c`, `d`, `pause` and `menu`. What `until`
waits for is an expression as in the editor, over the game's variables, `engine.scene`,
`player.x` and `player.y`.

After the steps come `--until EXPR` (with `--within N`), `--frames N` and `--shot FILE`, always in
that order. `--trace` adds the last script events that ran. `--bios open` or `--bios dumps`
picks the BIOS; otherwise your dumps are used if they're found, and the open BIOS if not.

The answer has the scene playing, every variable, where the actors are, and the step that
failed, if one did.

### For programs

With `--json`, a command prints one JSON object. `ok` is false if the command couldn't run
(`error` says why), if the game doesn't build (`check`) or if a step failed (`play`, with the
step in `failed`). The exit code is 1 then, and 2 for a command `gcs` doesn't know, so a CI
job can stop on it. After `project do`, `ok` means the change was made, and `builds` says
whether the game still builds.

## Other commands

| Command | What |
|---|---|
| `gcs cartinfo ROM...` | prints a cartridge's header and checks both of the console's security checks |
| `gcs bios [DIR]` | writes the open BIOS, `open-internal.bin` and `open-kernel.bin` (default `out/bios`), for emulators to load in place of the console's own |
| `gcs hello [OUT]` | writes a tiny test cartridge that shows a message |
| `gcs calib [OUT]` | writes a cartridge that measures the console's timing, for checking the emulator against hardware |
| `gcs demo [OUT]` | writes the engine's own demo |
