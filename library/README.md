# The studio's library

Ready-made art, music and sound effects for Game.com games: characters, enemies, objects, collectables, effects,
particle effects, backgrounds, stamps, scene templates, actors with their scripts, and tunes for the console's three sound channels, all original; the art drawn for its 200x160 screen and four shades. It is
CC0 (`LICENSE`): use it in your games however you like.

The editor has it built in (`crates/gc-project/src/library.rs`): the kits' **+ Coin**, **+ Enemy**,
**+ Key**, **+ Locked door**, **+ Heart** and **+ Sword** add their sprites from it, and the
Library view and each sidebar kind's **+** browse it and add any asset, and New game's
starters (`crates/gc-project/src/starter.rs`) build a game from it (phase 23 in `docs/plan.md`).
Each `asset.json` lists its files and where they go in a project.

| Folder | What |
|---|---|
| `sprites/<category>/<name>/` | a sprite: its PNG, its `gcs-sprite` JSON and `asset.json` |
| `backgrounds/<name>/` | a background: its PNG, its `gcs-background` JSON and `asset.json` |
| `particles/<name>/` | a particle effect: its `gcs-particles` JSON, its sheet as a PNG if it is drawn (not squares) and `asset.json`; its settings and art are in `tools/particles_art.py`, which writes this folder alone when run by itself |
| `stamps/<set>/` | a set of 8x8 stamps (some with variants side by side) and terrains (a sheet of 5x3 cells, drawn from a shape in `tools/bg_art.py`), a PNG each, and `asset.json` |
| `scenes/<name>/` | a scene template for a background, its walls painted, and `asset.json`; the `dungeon_*` rooms are a set, their doors joined (below) |
| `actors/<name>/` | an actor to place in a scene: its `gcs-actor` JSON (written by hand, not by `build.py`) and `asset.json`, which `needs` its sprite and lists the game variables it uses |
| `music/<name>/` | a tune: its `gcs-music` JSON and `asset.json` |
| `sounds/<name>/` | a sound effect: its `gcs-sound` JSON and `asset.json` |
| `sheet/` | the whole library on review sheets, in the LCD's colours; `walls.png` the templates' walls |
| `tools/` | the text art and the script that builds everything above from it |

## The dungeon

Six rooms whose doors meet: add them all and they join up, each door going to the room
beyond. Doors sit in the same cells in every room (west and east in rows 9-10, north and
south in columns 11-13), so a room of your own drawn the same way fits in.

```
            Vault
              |
 Cells ---- Hall ---- Pool
              |         |
          Entrance    Crypt
```

The entrance's south door (the stairs out) has no script: lead it where your game goes.

## Changing it

The pictures are text: one character a pixel in `tools/sprites_art.py` and
`tools/bg_art.py` (`.` transparent, `1` light, `2` dark, `#` black). Change the text, then:

```
python library/tools/build.py          # needs Pillow
```

That writes every asset folder and the sheets again.

The music is text too, in `tools/music_art.py`: bars of notes for a lead and a bass, a
character a row for the drums, and each bar's chords. `python library/tools/music.py` (no
Pillow needed; `build.py` runs it too) writes `music/`, and refuses a tune with a bar that
doesn't add up, a note off the piano, a note that starts on a chord's beat without being in
the chord, or a note outside the tune's scale. The instruments are the editor's ready-made
instruments, named by `lead_inst` and `bass_inst` (`@name` among the notes changes to another),
and the drums are its drum presets; `music.py` keeps a copy of both tables, which a test checks.
The sound effects are in `tools/sounds_art.py`, a word a row; the same script writes `sounds/`.
 The enemies' `hurt` and `die`
animations are made from their standing pictures by `tools/ends_art.py`. `tools/zoom.py` draws chosen sprites
large for checking. Raise an asset's `revision` (`REVISIONS` in `build.py`) when it changes, so projects
with a copy are offered the newer one. `cargo test -p gc-studio --test schemas` checks every
file against the schemas, and `--test library` plays the scene templates in the emulator. The format is in `docs/studio.md`, The library, the shelf and props.
