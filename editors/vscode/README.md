# GC COMplete Studio for VS Code

Highlighting for Game.com SM8521 assembly in VS Code, in two syntaxes:

| Language | Files | Syntax |
|---|---|---|
| SM8521 Assembly (gc-asm) | `.s` | `gcs asm`'s own (`crates/gc-asm/src/asm.rs`) |
| SM8521 Assembly (Tiger syntax) | `.asm`, `.inc` | Tiger's ASM8521 dialect, as `gcs asm --tiger` reads it |

It colours instructions (branches and calls apart from the rest), registers and on-chip
registers, branch conditions, directives, labels, constants, macros and their arguments,
numbers in every base, strings, operators and comments. An unknown directive, an odd word
register (`rr3`) and a bad string escape are shown as errors. To pick the other syntax for one file,
click the language in the status bar.

This is the first part of phase 25 in `docs/plan.md`; build tasks, a language server
(`gcs lsp`) and a debugger (`gcs dap`) come later.

## Trying it

In VS Code, run **Developer: Install Extension from Location...** from the Command Palette
and pick this folder. Reload the window when asked.

## Testing

```
npm install        # once: the TextMate engine VS Code uses, for the test
npm test
```

`npm test` (`test/grammar.mjs`) runs both grammars through vscode-textmate over chosen lines,
then over every assembly source in the repo: no token may be marked invalid, and a word
taken for a macro call must be a macro some source defines. `cargo test -p gc-asm --test
grammar` checks the grammars' mnemonics, conditions, registers and directives against
gc-asm's own tables, and runs `npm test` too when `npm install` has been done.
