//! The VS Code extension's grammars (`editors/vscode/syntaxes`) against the assembler: the
//! mnemonics, conditions, on-chip registers and directives they colour must be exactly the
//! ones gc-asm knows. Then the extension's own test (`editors/vscode/test/grammar.mjs`),
//! which runs the grammars through VS Code's TextMate engine over chosen lines and every
//! assembly source in the repo; it is skipped when Node or the extension's `node_modules`
//! is missing (`npm install` in `editors/vscode`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ext() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../editors/vscode")
}

fn grammar(name: &str) -> String {
    std::fs::read_to_string(ext().join("syntaxes").join(name)).unwrap()
}

/// Every `(?i:a|b|c)` group of plain words in a grammar.
fn word_lists(text: &str) -> Vec<BTreeSet<String>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("(?i:") {
        rest = &rest[i + 4..];
        let Some(end) = rest.find(')') else { break };
        let words: Vec<&str> = rest[..end].split('|').collect();
        if words.iter().all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) {
            out.push(words.iter().map(|w| w.to_ascii_lowercase()).collect());
        }
    }
    out
}

/// The word lists of `text` holding `anchor`: there must be exactly `n`, all the same.
fn list_with(text: &str, anchor: &str, n: usize) -> BTreeSet<String> {
    let lists: Vec<_> = word_lists(text).into_iter().filter(|l| l.contains(anchor)).collect();
    assert_eq!(lists.len(), n, "lists holding `{anchor}`: {lists:?}");
    assert!(lists.windows(2).all(|w| w[0] == w[1]), "the lists holding `{anchor}` differ: {lists:?}");
    lists.into_iter().next().unwrap()
}

fn set(words: impl IntoIterator<Item = impl AsRef<str>>) -> BTreeSet<String> {
    words.into_iter().map(|w| w.as_ref().to_ascii_lowercase()).collect()
}

#[test]
fn mnemonics_match_the_assembler() {
    let mut ours = set(gc_asm::asm::MNEMONICS);
    ours.extend(set(gc_asm::encode::UNARY));
    ours.extend(set(gc_asm::encode::ALU));
    ours.extend(gc_asm::encode::ALU.iter().map(|a| format!("{a}w")));
    for file in ["sm8521.tmLanguage.json", "sm8521-tiger.tmLanguage.json"] {
        let g = grammar(file);
        let mut theirs = list_with(&g, "br", 1);
        theirs.extend(list_with(&g, "dbnz", 1));
        theirs.extend(list_with(&g, "movw", 1));
        assert_eq!(theirs, ours, "{file}");
    }
}

#[test]
fn conditions_match_the_assembler() {
    let mut ours = set(gc_asm::operand::COND.iter().filter(|c| !c.is_empty()));
    ours.extend(set(gc_asm::operand::COND_ALIASES.iter().map(|(n, _)| n)));
    for file in ["sm8521.tmLanguage.json", "sm8521-tiger.tmLanguage.json"] {
        assert_eq!(list_with(&grammar(file), "ugt", 1), ours, "{file}");
    }
}

#[test]
fn registers_match_the_assembler() {
    let theirs = list_with(&grammar("sm8521.tmLanguage.json"), "mmu3", 1);
    for name in &theirs {
        assert!(gc_asm::names::addr(name).is_some(), "`{name}` isn't an on-chip register");
    }
    let named = (0u16..0x100).filter(|&a| gc_core::regs::name(a).is_some()).count();
    assert_eq!(theirs.len(), named + 1, "every on-chip register name, and SP");
}

#[test]
fn directives_are_the_assemblers() {
    let g = grammar("sm8521.tmLanguage.json");
    let mut theirs = list_with(&g, "endif", 1);
    theirs.extend(list_with(&g, "org", 1));
    let load = |_: &str| -> Result<Vec<u8>, String> { Err("no files".into()) };
    for d in &theirs {
        let errors = match gc_asm::assemble("t.s", &format!(" .{d}\n"), &load) {
            Ok(_) => continue,
            Err(e) => e,
        };
        assert!(
            errors.iter().all(|e| !e.0.contains("unknown directive")),
            "`.{d}` is coloured as a directive, but the assembler doesn't know it"
        );
    }
    // And one it doesn't know, to show the check can fail.
    let errors = gc_asm::assemble("t.s", " .bogus\n", &load).unwrap_err();
    assert!(errors.iter().any(|e| e.0.contains("unknown directive")));
}

#[test]
fn the_grammars_highlight_every_source() {
    let ext = ext();
    if !ext.join("node_modules/vscode-textmate").exists() {
        eprintln!("skipped: run `npm install` in editors/vscode to test the grammars");
        return;
    }
    let out = match Command::new("node").arg("test/grammar.mjs").current_dir(&ext).output() {
        Ok(out) => out,
        Err(e) => {
            eprintln!("skipped: no node ({e})");
            return;
        }
    };
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}{}", String::from_utf8_lossy(&out.stderr));
}
