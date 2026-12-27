# The headless mode (phase 32)

The headless mode runs the studio without its window. A program, a CI job or an AI agent makes
and changes a game with commands, checks that it builds, and plays it in the emulator with
scripted input. A person can keep the same game open in the editor meanwhile.

- **How it works**, next, is the mode as it is now. Start there to work on the code.
- **(a) to (e)** are the design (milestone 0), with the reasons. Where the code went another
  way, "How it works" and the "As built" sections are right.
- **As built** says what each milestone made, and its tests.

For people using it, the book has "Making games with an AI agent"
(`site/src/programmers/ai-agents.md`) and the command reference
(`site/src/programmers/command-line.md`). For an agent, `gcs guide` prints everything it needs.

## How it works

```
 shell, CI                       an MCP client
     | gcs project/check/play...      | gcs mcp (JSON-RPC on stdin and stdout)
     v                                v
 gcs::headless  <----------------  gcs::mcp      (+ play sessions kept between calls)
     |
     |-- change --> gc_project::ops --> journal::write --> the project's files, .gcstudio/
     |-- check  --> gc_project::report --> gc_studio::build
     `-- play   --> gc_project::playtest --> play::Console --> gc-core (the emulator)

 gcstudio (the window) <-- follows .gcstudio/journal.jsonl, reloads the files it names
```

| Where | What |
|---|---|
| `crates/gcs/src/headless.rs` | the commands: arguments in, one JSON object or sentences out |
| `crates/gcs/src/mcp.rs` | the MCP server; its tools run `headless`'s functions |
| `crates/gc-project/src/ops.rs` | `OPS`, the table of operations: name, description, arguments, function |
| `crates/gc-project/src/report.rs` | a build's errors and warnings with paths and fixes, the budget, actor slots |
| `crates/gc-project/src/playtest.rs` | headless play: the steps, `until`, shots, places |
| `crates/gc-project/src/journal.rs` | the lock, snapshots, the journal, undo and restore |
| `crates/gc-project/src/guide.rs` | `gcs guide`, made from `OPS`, the event schema, the limits and the library |

**A change**, `gcs project do DIR OP ...`, from start to end:

1. The folder is read into a `Project` value. Nothing stays running between commands: the
   folder is the only state.
2. The operation gives a new project, through `History::apply` as an editor step does. With
   `--ops FILE` each runs on the last one's result. If one fails, nothing is written.
3. If an editor window has the project open with unsaved work, the command stops, unless
   `--force` is given.
4. `journal::write` takes the lock, copies the files it will change into a snapshot, writes
   the files, and adds a line to the journal.
5. The result is built in memory, and the answer says whether the game still builds. A
   change that breaks the build **is still written**: the next one may complete it, and
   `gcs project undo` takes it back.
6. An open editor window sees the new line, reloads the files it names as one undo step,
   and says what was done.

**A play**, `gcs play DIR ...`, builds the project in memory, boots the cart in the emulator
and runs the steps in order. Then come `--until`, `--frames` and `--shot`, in that order
however they were given. It stops at the first step that fails. Nothing in the project
changes. The emulator runs as fast as it can, and frames are counted from the game's first,
so the same steps give the same run at any speed.

**An answer** with `--json` is one object with `ok`. A command that couldn't run gives
`{"ok": false, "error": "..."}`, the error a sentence. A game that doesn't build (`check`) or
a step that failed (`play`) also has `ok` false, with the details in `errors` or `failed`. Each
of these exits with 1; a command line that isn't understood exits with 2. After `do`, look at
`builds`: `ok` only says that the change was made.

**To add an operation**, add an entry to `OPS` that calls the function the editor uses. The
command, `gcs project ops`, the MCP tool and the guide all come from the table. Then compare
it with the editor's own result in `tests/editor/headless.rs`.

**What it can't do yet.** There is no operation for drawing pixels, animations, songs and
sounds, background layers or most of Game settings. A person does those in the editor, or an
agent edits the JSON (`schemas/`) and runs `gcs check`. A hand edit isn't journalled, so
`gcs project undo` doesn't take it back.

## (a) The shape: commands first, an MCP server over them

**Both, with one built over the other.** The operations live in one table in Rust (below):
each has a name, its arguments as a JSON schema, and a function from a project to a new
project plus an answer. Two front ends read that table:

- **`gcs` commands with `--json`.** This is the base. Every agent that can run a shell can use
  it: Claude Code, Codex, Cursor's agent, Aider, a CI job, a person at a prompt. It's also the
  easiest to test, since a test runs the command and reads its JSON. Without `--json`, the
  same commands print sentences for a person.
- **`gcs mcp`, an MCP server on stdin and stdout.** It offers the same table as tools, with
  their schemas, so a client that speaks MCP (Claude Code, Claude Desktop, VS Code, Cursor)
  gets typed tools with descriptions and doesn't have to learn the command line. It can also
  do one thing the commands can't: **keep a console running between calls.** An agent can
  play for a second, look at the screen, press A, and look again, without booting the cart
  each time. The server is hand-written JSON-RPC 2.0 over `serde_json`, with no SDK. The
  protocol's subset for tools (`initialize`, `tools/list`, `tools/call`) is small.

The commands come first (milestones 2 and 3). The MCP server is milestone 4 and adds no
operation of its own: a tool the server offers is a command the CLI has.

### The commands

| Command | What |
|---|---|
| `gcs project new DIR --starter KIND [--name NAME]` | a game from New game's starters (`room`, `top-down`, `platformer`, `shmup`, `point-click`), the same files New game writes |
| `gcs project show DIR` | the project as an agent needs it: scenes with their size, kind, actors, triggers, doors and exits by id and name; sprites, backgrounds, songs, variables, the HUD, the shelf |
| `gcs project ops` | every operation, with its arguments' schema and one line on what it does |
| `gcs project do DIR OP [ARG=VALUE ...]` | one operation (`add-scene name="Cave" template=library:scenes/cave`, `add-actor scene=sc_cave sprite=sp_3 x=64 y=48`) |
| `gcs project do DIR --ops FILE` | a list of operations, applied in order as one step (one snapshot, one entry in the journal); the first that fails stops it and nothing is written |
| `gcs library list [--kind K] [--tag T]` / `gcs library show KEY` | the studio library and My library: keys, names, tags, sizes, what an asset needs, its picture as a PNG path |
| `gcs check DIR` | the build's errors and warnings and the problems panel's checks, each with its file, the path in it and a fix where one is known; the budget as numbers |
| `gcs play DIR [--frames N] [--input FILE] [--until EXPR] [--shot FILE]...` | build and run the cart headless (d) |
| `gcs guide` | the guide for agents (milestone 4), printed from the schemas |

`gcs studio build` stays as it is. `gcs check` is a build that writes nothing.

With `--json`, every command prints one JSON object on stdout:

```json
{"ok": true, "made": {"scene": "sc_4"}, "changed": ["scenes/cave.json", "project.json"],
 "warnings": [{"file": "scenes/cave.json", "path": "actors.a_2", "message": "...", "fix": "..."}]}
```

A failure is `{"ok": false, "error": "..."}` with exit code 1. A command never asks a
question: anything the editor would ask about (what a library variable stands for, keep or
replace walls) is an argument with the editor's own default.

## (b) What moves out of `gc-editor`

The editor already keeps a project as a value (`project.rs`: path to bytes, the schemas'
formats). Its editing functions take a project and return a new one (`model.rs`), and undo is
a list of values (`history.rs`). Most of what the operations need therefore has no egui in it
already. It's held in the window's crate only by where it sits and by a few small tangles.

**A new crate, `crates/gc-project`.** It depends on gc-studio and serde_json, with no egui. It
doesn't go in gc-studio, because gc-studio reads JSON with its own small reader
(`json.rs`) and has no serde. The editor depends on gc-project and re-exports its modules
(`pub use gc_project::{model, project, ...}` in `lib.rs`), so the editor's
`crate::model::...` paths don't change and the move is a small diff. `gcs` depends on
gc-project, gc-core and gc-host (gc-host is light: gc-core, gc-link and toml_edit, no
window).

What moves whole (no egui, nothing outside the set but the tangles below), about 18,000
lines:

| Module | Lines | What it gives the operations |
|---|---|---|
| `project.rs` | 232 | the project value, reading and saving a folder |
| `model.rs`, `model/` | 1,720 | scenes, actors, triggers, doors, speech, settings, variables, scripts |
| `history.rs` | 107 | undo steps and their `settle` passes (shelf, layers) |
| `template.rs` | 1,655 | the blank project, cards, the kits (lives, energy, pits, hazards, coins, doors, checkpoints) |
| `starter.rs` | 288 | New game's starters |
| `library.rs`, `mylib.rs` | 1,750 | the libraries, adding an asset with its needs and variables, saving to and updating from My library; the library built in by `build.rs` |
| `shelf.rs` | 340 | the shelf |
| `layers.rs`, `stamps.rs`, `props.rs`, `depth.rs`, `paint.rs` | 4,120 | background layers, stamps and terrain, props, foot lines, drawing on pens |
| `hud.rs` | 483 | the HUD |
| `events.rs`, `expr.rs` | 1,830 | events and expressions as the editor writes them |
| `duplicate.rs`, `assets.rs`, `sprites.rs`, `areas.rs`, `cart_icon.rs` | 3,000 | duplicating, importing pictures, sprites and animations, animated areas, the icon |

The tangles to cut. Each is small, and none changes what a person sees:

| Where | Tangle | Cut |
|---|---|---|
| `images.rs` | `convert_pens` and `import_of` (42 uses) sit beside the egui texture cache | the two functions move; the cache stays |
| `collectables.rs`, `objects.rs` | the data functions (`add_kind`, `place`, `kinds`, `add`, `in_scene`...) share a file with their panels | split into the data (moves) and `*_ui.rs` (stays) |
| `walls.rs` | `Cells`, shapes, take, cut, put and move (about 400 lines) share a file with the tool, its canvas and the clipboard through egui's context | split as above |
| `paint.rs` | `TOOLS` names `egui::Key` and the icons | the table moves to `paint_ui.rs` |
| `play.rs` | the console (boot, launch, the watch, the trace, stepping, the screenshot) beside `image()`, which makes an egui image, and the editor's key table | the console moves (it's the headless player, (d)); `image()` and `KEYS` stay |
| `walk.rs` | `set_for` and `DIR_DOWN`, used by `areas.rs` | they move; the walking preview stays |
| `scene.rs` | `kit_has`, used only by `template.rs`'s tests | `kit_has` moves (it reads the scene; it draws nothing) |
| `config.rs` | `dir()`, My library's default folder | `dir()` moves; the editor's settings stay |
| `mylib.rs`, `walk.rs` | tests that play a cart through `play::Console` | they come with the console |

**As built (milestone 1, 2026-12-23).** As above, with two changes: `preview.rs` stayed in
the editor, because it plays through the editor's speakers (`audio.rs`), and its one test in
`music.rs` moved with it; and the Walls tool's state (`WallTool`, its shapes and kinds) stayed
with the tool, because its table names the icons. `music.rs` moved.

What stays: every `*_ui.rs`, `app/`, `scene.rs`, `theme.rs`, `keys.rs`, the sound and MIDI
modules (`audio`, `synth`, `preview`, `midi`, `midi_in`, `roll`, `score`: songs from
an agent can come later, as an operation that imports a MIDI file), `outside.rs`,
`recovery.rs`, `instance.rs` and `update.rs`.

The problems panel's checks are already the build's. The panel lists `Build::warnings` and
`Failed`'s errors, and the meters are `Build::usage`, all from gc-studio. So `gcs check` needs
nothing from the editor. Its one gap: a `Diag` is a file and a message, with the path inside
the message by convention (`actors.a_old_man.scripts.interact[2]: ...`). Milestone 2 gives
`Diag` an optional `path` and `fix`, filled in where the 80 call sites know them, and parses
the path from the message where they don't yet.

## (c) Operations or files: operations preferred, files checked

**Both, with the operations preferred.** An operation keeps what's easy to get wrong by hand
right: fresh ids (`model::new_id`), the shelf settled, a layered background flattened, a
library asset's needs added and its variables bound, a door's way back made, and names made
unique as Duplicate makes them. It's the same function the editor runs, through the same
`History::apply` and its `settle` passes, so the result is what a person would have made.

An agent can still edit the JSON. Some changes have no operation yet, and the schemas are
public. `gcs check` then tells it what's wrong. The guide (milestone 4) says to prefer
operations and to run `gcs check` after any hand edit.

An operation in the table:

```rust
pub struct Op {
    pub name: &'static str,          // "add-actor"
    pub about: &'static str,         // one line, for `ops`, `tools/list` and the guide
    pub args: fn() -> Value,         // its arguments' JSON schema
    pub run: fn(&Project, &Value) -> Result<(Project, Value), OpError>,  // the new project, and what was made
}
```

`run` calls the module functions above. It doesn't reimplement them. The editor's menus keep
calling those functions directly: the table is for the headless side and its tests, not a
layer the window has to go through. Milestone 6's test runs each operation and the editor's
own steps for the same change, and compares the files.

## (d) Headless play

**The console already runs without a window.** `gc_core::System` is the whole machine.
gc-host only adds the window, audio output and PNG writing, and the editor's
`play::Console` drives `System` directly: boot under the dumps or the open BIOS, the
Cartridge tap, the watch's reads and writes from the build's `.map`, the script trace, and the
screenshot. The tests already do the same thing through `tests/boot/mod.rs`. Headless play is
that console moved into gc-project (b), with a runner in front of it.

**Speed.** `gc-cli run` plays the demo cart for 1,800 frames (30 seconds of game) in about
3 seconds of wall time on this machine, including boot: about ten times real time. A few
seconds of play, the usual check, takes well under a second plus the build.

**The BIOS.** The open BIOS, which starts the cart at once (`OPEN_LAUNCHED` frames instead
of `LAUNCHED`), or with `--bios dumps` the console's, when its dumps are found
(`GC_ROM_DIR`). Finding them doesn't choose them, and the editor's choice isn't read. Frame 0 of a run is the first frame of
the game under either BIOS, so an input script means the same thing under both.

**Input scripts.** A JSON list of steps, frames counted from the game's first frame:

```json
[{"wait": 60},
 {"hold": ["right"], "frames": 40},
 {"press": "a"},
 {"tap": [96, 72]},
 {"until": "v_door_open == 1", "within": 600},
 {"shot": "door.png"},
 {"watch": ["v_coins", "scene"]}]
```

`press` holds a button for 4 frames and lets go for 4. `tap` touches the screen at a pixel
the same way. `until` runs until an expression over watched values holds, and fails the run if
`within` frames pass first. The expression is `expr.rs`'s grammar, the editor's.

**What comes back.** With `--json`: `ok`, the frames run, each `shot`'s file, each `watch`
as its values, the actors' places (scene, id, x, y, from the `.map`), the scene playing, the
script trace's last lines if `--trace`, and the step that failed if one did. Screenshots are
200x160 PNGs, as Play's. `--clip FILE` writes every Nth frame as an animated PNG, a few
seconds to show a person (not built: milestone 3).

**MCP sessions.** `play_start` builds and boots, and gives back a session id. Then come
`play_step` (frames, buttons, a tap), `play_look` (a screenshot, the watch, the actors) and
`play_stop`. The console stays in the server between calls. Images come back as MCP image
content, so the agent sees the screen.

## (e) Safety: the person stays in charge

**What the editor does today.** One window per project (`instance.rs`, a lock and a project
file per window in `%APPDATA%\gcstudio\instances`). Files that another program saves are
reloaded (`outside.rs`): a thread checks each file's time and size twice a second, and
the reload is one undo step with a note. If the window had unsaved changes to that file,
they're replaced, and Undo brings them back. Its gaps for an agent: new and removed files
aren't seen (an agent's new scene wouldn't appear), and a change to several files can land
as two reloads if the thread looks between them.

**The decisions:**

- **A journal.** Every command that changes a project writes its files, then appends one
  line to `.gcstudio/journal.jsonl` in the project: when, the operation or batch with its
  arguments, the files added, changed and removed, and the snapshot's name. The editor
  watches the journal. A new line reloads exactly those files, new and removed ones too, as
  **one undo step whose note is the line** ("An agent added the scene Cave and its door"). A
  file saved without a journal line (a hand edit, Aseprite) reloads as it does today.
- **Two writers.** The editor's instance files already say which project a window has open.
  A command that changes a project reads them. If a window has the project open with unsaved
  changes, the command stops with an error that says so, unless `--force` is given. The
  editor then reloads the agent's change over its own, and Undo brings its own back. With no
  unsaved changes it goes ahead, and the window reloads. A command holds
  `.gcstudio/lock` while it writes, so two agents don't interleave.
- **Snapshots.** Before its first write, each command (or `--ops` batch) copies the files it
  will change, add or remove into `.gcstudio/snapshots/N/`, kept to the last 50.
  `gcs project undo DIR` puts the latest back (journalled too, so the editor follows), and
  `gcs project restore DIR N` goes back to before step N. A person can always get back to
  before the agent started, without git.
- **Nothing hidden.** `.gcstudio/` is plain files in the project folder. The build and the
  editor's file list skip it. `gcs project log DIR` prints the journal.

## As built: the commands (milestone 2, 2026-12-23)

The operations are `gc_project::ops`, a table of 26: `add-scene` (bare, on a background, or
from a library scene template), `set-scene`, `remove-scene`, `add-actor`, `set-actor`,
`remove-actor`, `add-trigger`, `remove-trigger`, `add-door` (over a free opening in a wall,
with a door back, each arrival worked out beside the other door), `add-kit` (the editor's
kits, refused where the editor greys them), `set-script`, `add-event`, `add-script`,
`add-variable`, `add-from-library`, `add-to-game`, `take-out-of-game`, `add-hud-element`,
`paint-walls`, `set-walls`, `guess-walls` (phase 31; it answers with the rows, to check and
fix), `import-sprite`, `import-background`, `add-prop`, `set-start` and
`set-player`. `gcs project ops` prints each one with its arguments' JSON schema, the one
MCP's tool list will give. Each operation runs through `History::apply`, as an editor step
does.

Things are named by id or by name, with case ignored. A sprite or background can also be a
library key, added the way the editor adds it: the game's copy is used if it has one, and
taken off the shelf. A name that isn't found is an error that lists what the project has.
Events are the schemas' JSON, ids given fresh, and `{"$expr": "coins >= 5"}` anywhere in them
is an expression in the editor's own text, parsed against the slot's names.

`gcs check` and every `do` give the build's messages as `{file, path, message, fix}`. These
differ from the design in two ways:

- **No new fields on `Diag`.** The path is read from the front of the message, where the
  build always writes it. The fixes come from a table in `gc_project::report` that matches
  the commonest messages: a missing name, actor slots, off the scene, code space, puzzles that
  can't be finished, too many variables, the icon's size. Other messages have a `fix` of
  null.
- **Every `do` checks after itself.** It reports whether the game still builds, and its
  errors and warnings, so an agent knows at once if a change broke the game.

`gcs check` also reports each scene's actor slots: the player, actors, animated areas and
the objects that start there, out of 16.

## As built: headless play (milestone 3, 2026-12-23)

`gc_project::playtest` runs an input script on Play's console. Its steps are `wait`, `hold`,
`press` (4 frames held, 4 let go), `tap`, `until` (with `within`, 600 frames by default),
`shot`, `watch` and `actors`. `gcs play DIR` runs them from `--input` (a JSON list, or a
file of one), then `--until EXPR`, `--frames N` and `--shot FILE`. The result has the frames
run, the BIOS, the scene playing, every game variable, the player's and the scene's actors'
places, each shot, watch and set of places, the step that failed and why, and with
`--trace` the script trace's last 40 events.

- **Places are feet.** Actors are reported where the project files put them: the hitbox's
  top left from RAM, less the sprite's hitbox offset. So an agent compares like with like.
  The build's `.map` now lists each scene's actors in the order of their RAM records
  (`actors`), so each place has its actor's id.
- **`until`** takes the editor's expressions: the game's variables and constants,
  `engine.scene == garden`, and `player.x` and `player.y`, with arithmetic, comparisons,
  `and`, `or`, `not`, `min`, `max` and `abs`. Objects, collectables and other actors' places
  are refused with a message for now.
- **Speed.** Under the open BIOS, building and playing 240 frames takes about a second.
  Under the console's BIOS it takes about 5 seconds, most of it the menu. A second run in
  the same process starts from the menu's saved state, as Play does.
- **Talking** needs the player against the actor, facing it, when A is pressed. A
  character a few pixels away doesn't answer. The guide (milestone 4) says so.
- **Not done:** the animated clip (`--clip`). Shots at chosen frames do the same job.

## As built: the guide and the MCP server (milestone 4, 2026-12-23)

**The guide** is `gc_project::guide`, printed by `gcs guide [PART]` and offered as MCP's
`guide` tool. It is Markdown in seven parts: `start` (how to work, and the things an agent
gets wrong: talking needs the player against the character, operations rather than hand
edits), `operations` (from `ops::OPS`), `events` (every event the editor offers, its fields
and their descriptions from `schemas/common.schema.json`, by the editor's groups),
`expressions` (the words `expr.rs` knows), `limits` (gc-studio's constants), `play` (the
steps) and `library` (the catalogue). Its tests fail when an event or an operation is
missing from it, or when the editor offers an event the schema doesn't describe.

**`gcs mcp`** is `crates/gcs/src/mcp.rs`: JSON-RPC 2.0 on stdin and stdout, one message a
line, hand-written over `serde_json`. It answers `initialize` (protocol versions
2024-11-05, 2025-03-26 and 2025-06-18; its instructions point at the guide), `ping`,
`tools/list` and `tools/call`, takes batches, and ignores notifications. Its tools:

- the commands: `guide`, `project_new`, `project_show`, `check`, `do_ops` (a list as one
  step), `library_list`, `library_show` (with the asset's picture as an image) and `play`
  (one go, each shot's picture as an image);
- one tool for each operation, named with `_` for `-` (`add_scene`, `add_door`...), its
  schema the operation's plus `dir`;
- play sessions: `play_start` (gives back a session id and the first frame),
  `play_step` (steps from where the game is; the shots it took come back as images),
  `play_look` (the screen now, the variables and the places) and `play_stop`. Up to 8 at
  once.

A tool's answer is its JSON as text and as `structuredContent`, with `isError` when it
failed or `ok` is false, so a mistake reads like the command's. Each tool runs through
`gcs::headless`, so the server adds no operation of its own. Shots with a relative name go
in the temp folder's `gcs-play`, never the project. Tests: `crates/gcs/tests/mcp.rs` (a
client over pipes: the handshake, errors, a two-room game made, played in a session and in
one go), `mcp::tests`.

To use it from Claude Code: `claude mcp add gcstudio -- gcs mcp`. Other clients take the
same command in their MCP settings.

## As built: living with the editor (milestone 5, 2026-12-23)

`gc_project::journal` does (e) as decided. Every command that changes a project (`project
do`, `--ops`, `undo`, `restore`, and the MCP tools over them) writes through
`journal::write`:

- the lock, the system's file lock on `.gcstudio/lock` (the file stays; the lock goes with
  the command that holds it, however it ends); a command waits up to 10 s for another's.
  With it held, the files the step will write are compared with the project the command
  read: one changed since then (another command's step) stops it, nothing written;
- the snapshot, `.gcstudio/snapshots/N/`: `step.json` (what it added, changed and removed,
  and a fingerprint of each file it wrote) and `files/`, the changed and removed files as
  they were. The last 50 are kept;
- the files, then a line in `.gcstudio/journal.jsonl`: `step`, `time`, `what`, `args`,
  `note` (for a person: "add-scene made scene sc_2"), `added`, `changed`, `removed` and
  `snapshot`. `project new` writes the first line, with no snapshot.

`gcs project undo DIR` puts the latest snapshot back and `gcs project restore DIR N` puts
back every one from the latest to N. Each is journalled, and its snapshot goes. An undo is
refused when a file the step wrote has changed since (by the person, say), unless `--force`.
`gcs project log DIR` lists the steps and which can still be undone.

**The editor.** A window with unsaved work writes `ID.unsaved` beside its instance files.
A command that would change a project open in such a window (its lock held) stops and says
so, unless `--force`. The window's file watch also watches the journal. Each new whole line
names the files to read from disk, new and removed ones included, and they become one
history step, with the lines' notes said ("An agent changed the project: add-scene,
add-door made scene sc_2. Undo takes it back."). A window that was saved stays saved.
Unsaved changes the reload replaced are said, and Undo brings them back. Lines already
there when the project is opened aren't replayed. `read_folder` already skipped hidden
folders, so the build and the file list never see `.gcstudio`.

Tests: `journal::tests` (steps, undo, restore over later work, 50 kept, the lock, a window
found), `crates/gcs/tests/headless.rs` (`changes_are_journalled_undone_and_kept_from_unsaved_work`),
and in the real window `tests/editor/headless.rs` (an agent's two operations reload as one
step that Undo takes back, `gcs`'s own undo followed, unsaved work told to `gcs`).

## As built: tests and the book (milestone 6, 2026-12-23)

- **Operations against the editor.** `tests/editor/headless.rs`,
  `operations_make_what_the_editor_makes`: `add-scene`, `add-actor` (with speech),
  `add-trigger`, `add-kit` (Lives, Coin, Character), `add-variable`, `add-from-library`,
  `add-prop` and `set-start` give the same files, byte for byte, as the editor's own steps
  applied through `History`. `add-door` gives the same doors (places, sizes, targets and
  arrivals) as the editor's doorway steps in `tests/two_rooms.rs`; only the ids' order
  differs.
- **The done-when.** `an_agent_makes_a_game_plays_it_and_the_editor_opens_it` is an agent's
  session through the MCP server, in process (`gcs::mcp::Server`): it reads the guide, makes
  the game from a starter, adds the garden, the door and a variable, plays through the door
  to see where it arrives, puts the gardener beside that place with a script that counts the
  talks and shows text, checks the build, and plays the talk under the open BIOS and under
  the console's (when its dumps are found). Then the editor opens the folder: two scenes,
  saved, and Play runs it.
- **What the session found.** An event's `var` and `scene` now take names, as every other
  argument does. A `hold` step can take `until`, so a walk through a door stops just inside
  instead of walking on for a fixed number of frames into whatever is there.
- **The book.** `site/src/programmers/ai-agents.md`, "Making games with an AI agent":
  connecting an agent over MCP or the shell, how it checks its work, and working together
  (changes shown in the editor, unsaved work refused, undo and restore).

## Decided

1. A new crate, `gc-project`, holding the editor's egui-free modules (b), with the editor
   re-exporting them. The editor's tests pass as they are (milestone 1).
2. One table of operations. `gcs project` commands with `--json` first (milestones 2 and 3),
   then `gcs mcp` over the same table, with play sessions (milestone 4).
3. Operations preferred, hand edits checked by `gcs check`, whose messages have a `path` and
   a `fix` (made in `report.rs`, not on `Diag`: milestone 2).
4. Headless play is the editor's console, moved, plus input scripts, `until`, shots, the
   watch and the actors' places, under the open BIOS or the dumps.
5. A journal, a lock, snapshots and a check for unsaved work in an open window (milestone 5).
