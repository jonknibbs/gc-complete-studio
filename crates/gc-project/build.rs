//! The studio's library (`library/`) built into the crate: `library.rs` in OUT_DIR, which
//! `src/library.rs` includes, so it is there however the editor or gcs is run.

use std::path::{Path, PathBuf};

fn main() {
    if let Err(e) = library() {
        panic!("the library: {e}");
    }
}

/// Every file of the library's assets (not its sheets or tools), as `FILES`: each path from
/// `library/` and its bytes.
fn library() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library");
    let mut files = vec![];
    for dir in ["sprites", "backgrounds", "particles", "stamps", "scenes", "actors", "music", "sounds"] {
        let d = root.join(dir);
        println!("cargo:rerun-if-changed={}", d.display());
        walk(&d, &mut files).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    files.sort();
    let mut out = String::from("/// The library's files: each path from `library/`, and its bytes.\npub static FILES: &[(&str, &[u8])] = &[\n");
    for f in &files {
        let rel = f.strip_prefix(&root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
        let abs = f.canonicalize().map_err(|e| e.to_string())?;
        out += &format!("    ({rel:?}, include_bytes!({:?})),\n", abs.to_string_lossy());
    }
    out += "];\n";
    let dest = PathBuf::from(std::env::var("OUT_DIR").map_err(|e| e.to_string())?).join("library.rs");
    std::fs::write(dest, out).map_err(|e| e.to_string())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            walk(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}
