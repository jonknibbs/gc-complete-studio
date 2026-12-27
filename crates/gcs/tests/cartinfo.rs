//! `gcs cartinfo` with no carts named: it checks the ones in `GC_ROM_DIR`, and says so when
//! there are none to check rather than passing.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cartinfo(rom_dir: Option<&Path>) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_gcs"));
    c.arg("cartinfo").env_remove("GC_ROM_DIR");
    if let Some(d) = rom_dir {
        c.env("GC_ROM_DIR", d);
    }
    c.output().unwrap()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gcs-cartinfo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn no_rom_folder_is_an_error() {
    let out = cartinfo(None);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("set GC_ROM_DIR"), "{out:?}");
}

#[test]
fn a_folder_missing_or_without_carts_is_an_error() {
    let dir = temp("empty");
    let out = cartinfo(Some(&dir));
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no .tgc files"), "{out:?}");
    std::fs::remove_dir_all(&dir).unwrap();
    let out = cartinfo(Some(&dir));
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("GC_ROM_DIR"), "{out:?}");
}

#[test]
fn the_carts_in_gc_rom_dir_are_checked() {
    let dir = temp("carts");
    std::fs::write(dir.join("hello.tgc"), gcs::hello::rom()).unwrap();
    let out = cartinfo(Some(&dir));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(text.starts_with("ok") && text.contains("hello.tgc"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}
