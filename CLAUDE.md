# GC COMplete Studio

A "GB Studio for the Game.com": an open assembler, a ROM packer, an engine (bytecode VM) and,
later, a visual editor. The plan is in `docs/plan.md`; read it first, with the
doc of the part you are working on. `CLAUDE.local.md` (gitignored), if there is one, says where
things are on this machine.

## Layout

- `crates/gc-pack`: cart header parse/verify/write. No dependencies, because it must build for WASM.
- `crates/gc-asm`: SM8521 assembler and linker (phase 1). No runtime dependencies. Tests use
  gc-core's decoder and disassembler as the oracle.
- `crates/gc-project`: a project and the editor's edits to it, without egui (the project value,
  undo, model, kits, starters, library, shelf, layers, HUD, the Play console); the editor
  re-exports its modules, `gcs` will use it (phase 32, `docs/headless.md`).
- `crates/gc-studio`: the compiler, project files to a cart (phase 4, `docs/studio.md`). Also
  holds the embedded engine, the studio font and cart packing that `gcs` uses.
- `crates/gcs`: the CLI (`cartinfo`, `asm`, `img`, `hello`, `calib`, `hwlab`, `demo`, `bios`, `studio build`;
  the headless mode's `project`, `library` and `check`, `src/headless.rs` over `gc_project::ops`).
- `crates/xtask`: the project's own jobs. `cargo run -p xtask -- dist` makes the portable
  zip (`docs/release.md`); `CHANGELOG.md` feeds the editor's What's new.
- `crates/gc-editor`: the editor, `gcstudio` (egui; phase 5, `docs/editor.md`).
  `cargo run --release -p gc-editor -- examples/demo`. Its tests are one program, `tests/editor/` (a module a file, listed in its `main.rs`); its UI tests (`tests/editor/ui.rs`) drive the
  real window with egui_kittest and save screenshots to the temp folder.
- `bios/`: the open BIOS (phase 8, `docs/bios.md`), assembled by `gc_studio::bios` with
  gc-asm's `.kernel` mode. Play uses the full COMplete open BIOS (`bios/complete/`) unless the user chooses their dumps.
- `site/`: the user docs, an mdBook (`site/README.md`). Its tutorials are played by
  `crates/gc-editor/tests/editor/tutorials.rs`, which takes its screenshots; `tests/editor/site.rs` checks it.
- `engine/`: the engine (`docs/engine.md`); `examples/`: studio projects, and
  `examples/asm/starfall`, the hand-written game that `docs/assembly.md` (the assembly guide)
  works through, tested by `crates/gcs/tests/starfall.rs`.
- The emulator is COMplete, <https://github.com/jonknibbs/COMplete>. `gc-core` and
  `gc-host` are git dependencies pinned to a COMplete tag (workspace `Cargo.toml`); a local,
  gitignored `.cargo/config.toml` can patch them to a local checkout (README, Building). Commercial carts and
  the BIOS dumps are never in this repo; `GC_ROM_DIR` names the folder that holds them.
  Tests that need them skip when that folder is missing; studio games' tests also run under
  the open BIOS. Never copy carts or BIOS into this repo.

## Working

```
cargo build --release -q
cargo nextest run -p gc-editor -E 'test(layers::)'  # while developing: only what the change touches
cargo nextest run -p gc-studio -E 'test(layer)'   # or a filter on test names
./target/release/gcs.exe cartinfo          # every cart: header + both security checks
```

During development, run only the tests for the crates and features the change touches (the
new tests and their neighbours), never the whole suite. The whole suite runs only when the
branch is ready for its pull request (before opening it or merging), or when the user asks:

```
cargo nextest run --workspace     # ~90 s: every test in its own process, in parallel
GCS_BIOS=open cargo nextest run -p gc-studio -p gcs  # the emulator tests under the open BIOS
```

CI still runs everything on pull requests and on pushes to main.

The emulator tests in gc-studio and gcs boot the console's BIOS when its dumps are found
(`GC_ROM_DIR`), otherwise the open BIOS
(`crates/gc-studio/tests/boot/mod.rs`, `launch`). `GCS_REQUIRE_ROMS=1` makes missing dumps a
failure instead.

To run a built ROM, use the emulator's CLI (see that repo's CLAUDE.md):
`path/to/COMplete/emulator/target/release/gc-cli run --cart out/x.tgc --frames N --screenshot x.png`.

## Rules

- Each phase or feature is developed on its own branch, named like `phase-29-layers`, and
  reaches main through a GitHub pull request: push the branch, open a PR (`gh pr create`),
  and give its link and CI state in the report. Don't commit development work straight to
  main, and don't merge PRs yourself.
- Clean-room only: never copy Tiger code, graphics, fonts or the leaked SDK tools into the
  engine, assets or tests. Use the emulator repo's BIOS map for behaviour.
- Check new layouts against the real carts. The header checks pass on all 24 cart files. For
  security check 2, the table addresses are offsets from the header's file position (0 or
  0x40000), not CPU addresses.
- The engine must time itself from vblank or Timer1, never from instruction counts. The
  emulator's timing differs from hardware in places.
