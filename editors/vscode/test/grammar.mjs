// The grammars, run through the same TextMate engine VS Code uses (vscode-textmate with
// Oniguruma). Two checks:
//  1. Cases: chosen lines, and the scope each piece of them must get.
//  2. The sweep: every assembly source in the repo, gc-asm's and Tiger's. No token may be
//     `invalid`, and a word in an instruction's place that isn't a mnemonic must be a macro
//     the sources define, so a mnemonic missing from the grammar can't hide as a macro call.
// Run with `npm test` in this folder (after `npm install`), or through
// `cargo test -p gc-asm --test grammar`.

import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import vsctm from "vscode-textmate";
import oniguruma from "vscode-oniguruma";

const here = dirname(fileURLToPath(import.meta.url));
const ext = join(here, "..");
const repo = join(ext, "..", "..");
const require = createRequire(import.meta.url);

const wasm = readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
const files = {
  "source.sm8521": "syntaxes/sm8521.tmLanguage.json",
  "source.sm8521.tiger": "syntaxes/sm8521-tiger.tmLanguage.json",
};
const registry = new vsctm.Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (p) => new oniguruma.OnigScanner(p),
    createOnigString: (s) => new oniguruma.OnigString(s),
  }),
  loadGrammar: async (scope) =>
    files[scope] && vsctm.parseRawGrammar(readFileSync(join(ext, files[scope]), "utf8"), join(ext, files[scope])),
});
const grammars = {
  native: await registry.loadGrammar("source.sm8521"),
  tiger: await registry.loadGrammar("source.sm8521.tiger"),
};

/** Each line's tokens: [text, scopes]. */
function tokenize(grammar, text) {
  let stack = vsctm.INITIAL;
  return text.split(/\r?\n/).map((line) => {
    const r = grammar.tokenizeLine(line, stack);
    stack = r.ruleStack;
    return r.tokens.map((t) => [line.slice(t.startIndex, t.endIndex), t.scopes]);
  });
}

let failures = 0;
function fail(msg) {
  failures++;
  console.log(`FAIL ${msg}`);
}

// 1. Cases: [grammar, line, [[token text, scope it must have (a prefix of one of its scopes)], ...]].
const cases = [
  ["native", "start:  movw rr0, #SCREEN       ; global label", [
    ["start", "entity.name.function.label"], ["movw", "keyword.other.mnemonic"],
    ["rr0", "variable.language.register"], ["#", "keyword.operator.immediate"],
    ["SCREEN", "variable.other.symbol"], ["; global label", "comment.line.semicolon"]]],
  ["native", ".loop:  br .loop", [
    [".loop", "entity.name.function.label"], ["br", "keyword.control.flow"], [".loop", "variable.other.symbol"]]],
  ["native", "        br nz, .loop", [["nz", "support.constant.condition"], [".loop", "variable.other.symbol"]]],
  ["native", "        br c, $403A", [["c", "support.constant.condition"], ["$403A", "constant.numeric.hex"]]],
  ["native", "        jmp ult, far", [["ult", "support.constant.condition"]]],
  ["native", "        add c, r0", [["add", "keyword.other.mnemonic"], ["c", "variable.other.symbol"]]],
  ["native", "SCREEN = $A000", [["SCREEN", "entity.name.constant"], ["=", "keyword.operator.assignment"], ["$A000", "constant.numeric.hex"]]],
  ["native", "        .title \"HELLO\"", [[".title", "keyword.other.directive"], ["HELLO", "string.quoted.double"]]],
  ["native", "        .db 1, \"a\\n\", 'c', %0101", [
    [".db", "keyword.other.directive"], ["1", "constant.numeric.decimal"], ["\\n", "constant.character.escape"],
    ["'c'", "string.quoted.single"], ["%0101", "constant.numeric.binary"]]],
  ["native", "        .db \"bad\\q\"", [["\\q", "invalid.illegal.escape"]]],
  ["native", "        .chip 256K", [["256K", "constant.numeric.decimal"]]],
  ["native", "        .if SIZE > $40", [[".if", "keyword.control.directive"], [">", "keyword.operator"]]],
  ["native", "        .bogus 1", [[".bogus", "invalid.illegal.directive"]]],
  ["native", "        .include \"file.s\"", [[".include", "keyword.control.directive"], ["file.s", "string.quoted.double"]]],
  ["native", "        .macro wait n, reg", [[".macro", "keyword.control.directive"], ["wait", "entity.name.function.macro"], ["n", "variable.parameter"], ["reg", "variable.parameter"]]],
  ["native", ".w\\@:   dbnz \\reg, .w\\@", [[".w\\@", "entity.name.function.label"], ["dbnz", "keyword.control.flow"], ["\\reg", "variable.parameter"], ["\\@", "variable.parameter"]]],
  ["native", "        wait 3, r0", [["wait", "variable.function.macro"]]],
  ["native", "        farcall draw", [["farcall", "keyword.control.flow"]]],
  ["native", "        mov MMU3, #bank(label)", [["MMU3", "support.variable.register"], ["bank", "support.function"]]],
  ["native", "        mov r1, -1(rr4)", [["r1", "variable.language.register"], ["-", "keyword.operator"], ["1", "constant.numeric.decimal"], ["rr4", "variable.language.register"]]],
  ["native", "        mov r6, (rr0)+", [["rr0", "variable.language.register"]]],
  ["native", "        movw rr3, #1", [["rr3", "invalid.illegal.register"]]],
  ["native", "        mov @rr2, r0", [["@", "keyword.operator.indirect"]]],
  ["native", "        bmov BF, r0, #3", [["bmov", "keyword.other.mnemonic"], ["BF", "variable.language.register.flag"]]],
  ["native", "        rr r0", [["rr", "keyword.other.mnemonic"]]],
  ["native", "x = $ + 2", [["$", "variable.language.location-counter"]]],
  ["native", "        .dw lo(x) % 3", [["lo", "support.function"], ["%", "keyword.operator"]]],
  ["native", "        RET", [["RET", "keyword.control.flow"]]],
  ["native", "; just a comment", [["; just a comment", "comment.line.semicolon"]]],
  ["tiger", "EntryPoint:", [["EntryPoint", "entity.name.function.label"]]],
  ["tiger", "Loop\tdec r0", [["Loop", "entity.name.function.label"], ["dec", "keyword.other.mnemonic"], ["r0", "variable.language.register"]]],
  ["tiger", "inputUp\t\tequ\t001h\t; up", [["inputUp", "entity.name.constant"], ["equ", "keyword.other.directive"], ["001h", "constant.numeric.hex"], ["; up", "comment.line.semicolon"]]],
  ["tiger", "count SET 3", [["count", "entity.name.constant"], ["SET", "keyword.other.directive"]]],
  ["tiger", "\t\torg\t4000h", [["org", "keyword.other.directive"], ["4000h", "constant.numeric.hex"]]],
  ["tiger", "org\t4000h", [["org", "keyword.other.directive"]]],
  ["tiger", "\tdb 00000011b, 0x41, 'A'", [["00000011b", "constant.numeric.binary"], ["0x41", "constant.numeric.hex"], ["'A'", "string.quoted.single"]]],
  ["tiger", "\tdm      'TigerDMGC'", [["dm", "keyword.other.directive"], ["'TigerDMGC'", "string.quoted.single"]]],
  ["tiger", "\tinclude source/EQUATES.INC\t\t; Equates", [["include", "keyword.control.directive"], ["source/EQUATES.INC", "string.unquoted"], ["; Equates", "comment.line.semicolon"]]],
  ["tiger", "\terror \tToo much data", [["error", "keyword.control.directive"], ["Too much data", "string.unquoted"]]],
  ["tiger", "    if      chk_FF .gt. 0FFh", [["if", "keyword.control.directive"], [".gt.", "keyword.operator.word"], ["0FFh", "constant.numeric.hex"]]],
  ["tiger", "\tbr      eq,GameInit\t\t; if so", [["br", "keyword.control.flow"], ["eq", "support.constant.condition"], ["GameInit", "variable.other.symbol"]]],
  ["tiger", "\tmov\t[R4],r0", [["R4", "variable.language.register"]]],
  ["tiger", "\tmov\tr0,#(X .shl. 2) .or. 1", [[".shl.", "keyword.operator.word"], [".or.", "keyword.operator.word"]]],
  ["tiger", "ClearScreen_\tequ\t4100h", [["ClearScreen_", "entity.name.constant"]]],
  ["tiger", "org: nop", [["org", "entity.name.function.label"], ["nop", "keyword.other.mnemonic"]]],
];

for (const [name, line, expect] of cases) {
  const tokens = tokenize(grammars[name], line)[0];
  let from = 0;
  for (const [text, scope] of expect) {
    const i = tokens.findIndex((t, k) => k >= from && t[0].trim() === text);
    if (i < 0) {
      fail(`${name}: ${JSON.stringify(line)}: no token ${JSON.stringify(text)} in ${JSON.stringify(tokens.map((t) => t[0]))}`);
      continue;
    }
    from = i + 1;
    if (!tokens[i][1].some((s) => s.startsWith(scope))) {
      fail(`${name}: ${JSON.stringify(line)}: ${JSON.stringify(text)} is ${tokens[i][1].slice(1).join(" ") || "(nothing)"}, not ${scope}`);
    }
  }
}

// 2. The sweep.
const tracked = execFileSync("git", ["ls-files", "*.s", "*.asm", "*.inc"], { cwd: repo, encoding: "utf8" })
  .split("\n").filter(Boolean);
const sources = tracked.map((path) => ({
  path,
  grammar: path.endsWith(".s") ? "native" : "tiger",
  text: readFileSync(join(repo, path), "utf8"),
}));
const macros = new Set();
for (const s of sources) {
  for (const m of s.text.matchAll(/^\s*(?:[\w.]+:)?\s*\.macro\s+([A-Za-z_][\w.]*)/gim)) macros.add(m[1].toLowerCase());
}
let lines = 0;
for (const s of sources) {
  tokenize(grammars[s.grammar], s.text).forEach((tokens, n) => {
    lines++;
    for (const [text, scopes] of tokens) {
      const at = `${s.path}:${n + 1}: ${JSON.stringify(text)}`;
      if (scopes.some((x) => x.startsWith("invalid"))) fail(`${at} is ${scopes.at(-1)}`);
      if (scopes.some((x) => x.startsWith("variable.function.macro")) && !macros.has(text.toLowerCase())) {
        fail(`${at} is taken for a macro call, but no source defines that macro`);
      }
    }
  });
}

console.log(`${cases.length} cases, ${sources.length} files (${lines} lines) swept: ${failures ? `${failures} failed` : "ok"}`);
process.exit(failures ? 1 : 0);
