//! The headless mode living beside the editor (phase 32, milestone 5; `docs/headless.md`, (e)).
//! Every command that changes a project writes through `write`, which keeps, in the project's
//! `.gcstudio` folder (skipped by `read_folder`, so neither the build nor the editor's file
//! list sees it):
//!
//! - `lock`: held (the system's file lock on it) while a command writes, so two agents don't
//!   interleave. A command that finds the files it read changed by another since then stops
//!   rather than write over that work;
//! - `snapshots/N/`: before step N, the files it changed or removed as they were, and
//!   `step.json` naming what it added, changed and removed (the last `KEEP` are kept);
//! - `journal.jsonl`: a line a step: its number, when, what was done and with what, the
//!   files, and a note for a person. The editor watches it and reloads exactly those files,
//!   as one undo step with the note.
//!
//! `undo` and `restore` put snapshots back (journalled too, so the editor follows). And a
//! command won't write while an editor window has the project open with unsaved work: the
//! window says so with a file beside its instance files (`unsaved_in_window`).

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::project::{self, Project};

/// The folder in a project that holds the journal, the lock and the snapshots.
pub const FOLDER: &str = ".gcstudio";
/// The journal, from the project's folder.
pub const JOURNAL: &str = ".gcstudio/journal.jsonl";
/// Snapshots kept.
pub const KEEP: usize = 50;
/// How long a command waits for another's lock.
const WAIT: Duration = Duration::from_secs(10);

/// `.gcstudio/lock`, held while it lives: the system's lock on the file, which goes with the
/// command that holds it however it ends, so none is ever left behind and none is ever taken
/// from a command still at work. The file itself stays (removing it would let two commands
/// each lock a file of that name).
pub struct Lock(File);

impl Lock {
    /// Take the project's lock, waiting for another command's.
    pub fn take(dir: &Path) -> Result<Lock, String> {
        let folder = dir.join(FOLDER);
        fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let path = folder.join("lock");
        let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let start = std::time::Instant::now();
        loop {
            match f.try_lock() {
                Ok(()) => return Ok(Lock(f)),
                Err(fs::TryLockError::WouldBlock) if start.elapsed() > WAIT => {
                    return Err(format!("another command is changing {} ({} is held)", dir.display(), path.display()));
                }
                Err(fs::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
                Err(fs::TryLockError::Error(e)) => return Err(format!("{}: {e}", path.display())),
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The files a step is about to write, checked (the lock held) against the project the
/// command read: one that another command or program changed, added or removed since then
/// stops the step, which would otherwise write over that work without having seen it.
fn unchanged_since_read(dir: &Path, before: &Project, paths: &[&String]) -> Result<(), String> {
    let moved: Vec<&str> = paths
        .iter()
        .filter(|p| fs::read(dir.join(p.as_str())).ok().as_deref() != before.files.get(p.as_str()).map(|d| d.as_slice()))
        .map(|p| p.as_str())
        .collect();
    if moved.is_empty() {
        return Ok(());
    }
    Err(format!("{} changed while this command was working (another command's step, or a program saving): nothing was written; run it again", moved.join(", ")))
}

/// A file's fingerprint, to see whether it changed since a step wrote it (FNV-1a, 64 bits).
fn print(data: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in data {
        h = (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The journal's lines, oldest first.
pub fn log(dir: &Path) -> Vec<Value> {
    let text = fs::read_to_string(dir.join(JOURNAL)).unwrap_or_default();
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn append(dir: &Path, mut entry: Value) -> Result<Value, String> {
    use std::io::Write;
    let n = log(dir).last().and_then(|e| e["step"].as_u64()).unwrap_or(0) + 1;
    entry["step"] = n.into();
    entry["time"] = now().into();
    let path = dir.join(JOURNAL);
    let mut f = fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(f, "{entry}").map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(entry)
}

/// The step the next journal line will be.
fn next_step(dir: &Path) -> u64 {
    log(dir).last().and_then(|e| e["step"].as_u64()).unwrap_or(0) + 1
}

/// The files added, changed and removed going from `a` to `b`.
fn sort(a: &Project, b: &Project) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (mut added, mut changed, mut removed) = (vec![], vec![], vec![]);
    for p in project::changed_paths(a, b) {
        match (a.files.contains_key(&p), b.files.contains_key(&p)) {
            (false, _) => added.push(p),
            (true, true) => changed.push(p),
            (true, false) => removed.push(p),
        }
    }
    (added, changed, removed)
}

/// The snapshots kept, by step, oldest first.
pub fn snapshots(dir: &Path) -> Vec<u64> {
    let mut v: Vec<u64> = fs::read_dir(dir.join(FOLDER).join("snapshots")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
    v.sort();
    v
}

/// Write `after` over `before` (the project in `dir` as it is) as one step: the lock taken,
/// a snapshot of what it replaces, the files written, and a journal line saying `what` was
/// done with `args`, with `note` for a person. Returns the line. Nothing changed: no step.
pub fn write(dir: &Path, before: &Project, after: &Project, what: &str, args: Value, note: &str) -> Result<Option<Value>, String> {
    let (added, changed, removed) = sort(before, after);
    if added.is_empty() && changed.is_empty() && removed.is_empty() {
        return Ok(None);
    }
    let _lock = Lock::take(dir)?;
    unchanged_since_read(dir, before, &added.iter().chain(&changed).chain(&removed).collect::<Vec<_>>())?;
    let n = next_step(dir);
    let snap = dir.join(FOLDER).join("snapshots").join(n.to_string());
    let _ = fs::remove_dir_all(&snap);
    for p in changed.iter().chain(&removed) {
        let to = snap.join("files").join(p);
        fs::create_dir_all(to.parent().unwrap_or(&snap)).map_err(|e| format!("{}: {e}", snap.display()))?;
        fs::write(&to, before.files[p].as_slice()).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    let prints: serde_json::Map<String, Value> = added.iter().chain(&changed).map(|p| (p.clone(), print(&after.files[p]).into())).collect();
    let step = json!({ "step": n, "what": what, "note": note, "added": added, "changed": changed, "removed": removed, "prints": prints });
    fs::create_dir_all(&snap).map_err(|e| format!("{}: {e}", snap.display()))?;
    fs::write(snap.join("step.json"), step.to_string()).map_err(|e| format!("{}: {e}", snap.display()))?;
    project::save_to_folder(dir, after, Some(before))?;
    let entry = append(dir, json!({ "what": what, "args": args, "note": note, "added": added, "changed": changed, "removed": removed, "snapshot": n }))?;
    let kept = snapshots(dir);
    for old in kept.iter().take(kept.len().saturating_sub(KEEP)) {
        let _ = fs::remove_dir_all(dir.join(FOLDER).join("snapshots").join(old.to_string()));
    }
    Ok(Some(entry))
}

/// A new project's files, journalled (no snapshot: undoing a new game is deleting its folder).
pub fn wrote_new(dir: &Path, p: &Project, note: &str) -> Result<Value, String> {
    let _lock = Lock::take(dir)?;
    append(dir, json!({ "what": "new", "args": {}, "note": note, "added": p.files.keys().collect::<Vec<_>>(), "changed": [], "removed": [], "snapshot": null }))
}

/// Put the latest snapshot back: the files the step changed or removed as they were, the
/// ones it added deleted. Refused, unless `force`, when one of its files was changed since.
pub fn undo(dir: &Path, force: bool) -> Result<Value, String> {
    let _lock = Lock::take(dir)?;
    let n = *snapshots(dir).last().ok_or("there's nothing to undo: no snapshots are kept")?;
    undo_one(dir, n, force)
}

/// Undo steps back to before step `n`, the latest first.
pub fn restore(dir: &Path, n: u64, force: bool) -> Result<Vec<Value>, String> {
    let _lock = Lock::take(dir)?;
    let kept = snapshots(dir);
    if !kept.contains(&n) {
        return Err(match kept.first() {
            Some(first) => format!("step {n} has no snapshot: steps {first} to {} are kept", kept.last().unwrap_or(first)),
            None => "no snapshots are kept".into(),
        });
    }
    let mut done = vec![];
    for s in kept.into_iter().rev().take_while(|s| *s >= n) {
        done.push(undo_one(dir, s, force)?);
    }
    Ok(done)
}

fn undo_one(dir: &Path, n: u64, force: bool) -> Result<Value, String> {
    let snap = dir.join(FOLDER).join("snapshots").join(n.to_string());
    let step: Value = fs::read_to_string(snap.join("step.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| format!("snapshot {n} is broken: {} is missing", snap.join("step.json").display()))?;
    let list = |k: &str| -> Vec<String> { step[k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect() };
    let (added, changed, removed) = (list("added"), list("changed"), list("removed"));
    if !force {
        let since: Vec<&String> = added.iter().chain(&changed).filter(|p| fs::read(dir.join(p)).map(|d| print(&d)).ok().as_deref() != step["prints"][p.as_str()].as_str()).collect();
        if !since.is_empty() {
            let names: Vec<&str> = since.iter().map(|s| s.as_str()).collect();
            return Err(format!("{} changed since step {n}: undoing it would lose that (--force does it anyway)", names.join(", ")));
        }
    }
    for p in &added {
        let _ = fs::remove_file(dir.join(p));
    }
    for p in changed.iter().chain(&removed) {
        let data = fs::read(snap.join("files").join(p)).map_err(|e| format!("snapshot {n}: {p}: {e}"))?;
        let to = dir.join(p);
        if let Some(d) = to.parent() {
            fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        project::write_file(&to, &data).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    fs::remove_dir_all(&snap).map_err(|e| format!("{}: {e}", snap.display()))?;
    let note = format!("undid step {n} ({})", step["note"].as_str().unwrap_or(""));
    append(dir, json!({ "what": "undo", "args": { "step": n }, "note": note, "added": removed, "changed": changed, "removed": added, "snapshot": null }))
}

/// A folder as two programs compare it: the whole path, without case on Windows.
pub fn folder_key(dir: &Path) -> String {
    let full = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned());
    let s = full.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/');
    if cfg!(windows) { s.to_lowercase() } else { s.to_owned() }
}

/// Whether editor window `id` still runs: its lock file is held.
pub fn window_alive(root: &Path, id: u32) -> bool {
    let Ok(f) = File::open(root.join(format!("{id}.lock"))) else { return false };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(_) => true,
    }
}

/// Where the editor's windows keep their instance files.
pub fn instances_root() -> Option<PathBuf> {
    Some(crate::studio_dir()?.join("instances"))
}

/// An editor window (by id) with the project in `dir` open and unsaved work in it: its
/// `ID.project` names the folder, its lock is held, and its `ID.unsaved` is there.
pub fn unsaved_in_window(root: &Path, dir: &Path) -> Option<u32> {
    let want = folder_key(dir);
    for e in fs::read_dir(root).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".project").and_then(|n| n.parse::<u32>().ok()) else { continue };
        let project = fs::read_to_string(e.path()).unwrap_or_default();
        if !project.is_empty() && folder_key(Path::new(&project)) == want && root.join(format!("{id}.unsaved")).exists() && window_alive(root, id) {
            return Some(id);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::blank_project;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gc-journal-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn steps_are_journalled_snapshotted_and_undone() {
        let d = folder("steps");
        let p = blank_project("T");
        project::save_to_folder(&d, &p, None).unwrap();
        wrote_new(&d, &p, "made T").unwrap();
        let (q, _) = crate::ops::apply(&p, "add-scene", &json!({ "name": "Cave" })).unwrap();
        let e = write(&d, &p, &q, "add-scene", json!({ "name": "Cave" }), "added the scene Cave").unwrap().unwrap();
        assert_eq!(e["step"], 2);
        assert!(e["added"].as_array().unwrap().iter().any(|f| f.as_str().unwrap().starts_with("scenes/")), "{e}");
        assert!(write(&d, &q, &q, "nothing", json!({}), "").unwrap().is_none(), "no change, no step");
        assert_eq!(project::read_folder(&d).unwrap().files.len(), q.files.len(), "the build never sees .gcstudio");
        assert!(Lock::take(&d).is_ok(), "the lock is let go");
        assert_eq!(snapshots(&d), [2]);

        let u = undo(&d, false).unwrap();
        assert_eq!(u["step"], 3);
        assert_eq!(u["removed"], e["added"]);
        let back = project::read_folder(&d).unwrap();
        assert!(project::changed_paths(&p, &back).is_empty(), "as before the step");
        assert!(undo(&d, false).unwrap_err().contains("nothing to undo"));
        assert_eq!(log(&d).iter().map(|l| l["what"].as_str().unwrap()).collect::<Vec<_>>(), ["new", "add-scene", "undo"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn restore_goes_back_several_steps_and_refuses_over_later_work() {
        let d = folder("restore");
        let mut p = blank_project("T");
        project::save_to_folder(&d, &p, None).unwrap();
        let first = p.clone();
        for name in ["A", "B", "C"] {
            let (q, _) = crate::ops::apply(&p, "add-scene", &json!({ "name": name })).unwrap();
            write(&d, &p, &q, "add-scene", json!({ "name": name }), name).unwrap();
            p = q;
        }
        assert_eq!(snapshots(&d), [1, 2, 3]);
        // A person changed step 3's scene after it: undo would lose that.
        let c = d.join("scenes/c.json");
        let mine = fs::read_to_string(&c).unwrap().replace("\"C\"", "\"Mine\"");
        fs::write(&c, &mine).unwrap();
        assert!(restore(&d, 1, false).unwrap_err().contains("scenes/c.json changed since step 3"));
        assert!(restore(&d, 7, false).unwrap_err().contains("steps 1 to 3"));
        let done = restore(&d, 1, true).unwrap();
        assert_eq!(done.len(), 3);
        assert!(project::changed_paths(&first, &project::read_folder(&d).unwrap()).is_empty());
        assert!(snapshots(&d).is_empty());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_the_last_snapshots_are_kept() {
        let d = folder("keep");
        let mut p = blank_project("T");
        project::save_to_folder(&d, &p, None).unwrap();
        for i in 0..KEEP + 3 {
            let q = p.with_file("scripts/x.json", Some(format!("{{\"n\": {i}}}").into_bytes()));
            write(&d, &p, &q, "set", json!({}), "").unwrap();
            p = q;
        }
        let kept = snapshots(&d);
        assert_eq!(kept.len(), KEEP);
        assert_eq!(kept[0], 4);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_lock_waits_its_turn_and_none_is_left_behind() {
        let d = folder("lock");
        let a = Lock::take(&d).unwrap();
        let t = std::thread::spawn({
            let d = d.clone();
            move || Lock::take(&d).map(|_| SystemTime::now())
        });
        std::thread::sleep(Duration::from_millis(200));
        let freed = SystemTime::now();
        drop(a);
        let got = t.join().unwrap().unwrap();
        assert!(got >= freed, "the second waited for the first");
        // The file a command that died left, however old, holds nobody up: its lock went
        // with it. And an old file is no reason to take a lock that is held.
        let lock = d.join(FOLDER).join("lock");
        File::options().write(true).open(&lock).unwrap().set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
        let held = Lock::take(&d).unwrap();
        File::options().write(true).open(&lock).unwrap().set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
        assert!(File::open(&lock).unwrap().try_lock().is_err(), "held, old as the file looks");
        drop(held);
        let _ = fs::remove_dir_all(&d);
    }

    /// Two commands read the project, then each writes: the second, which never saw the
    /// first's change to the file they share, stops instead of writing over it.
    #[test]
    fn a_step_never_writes_over_one_it_did_not_see() {
        let d = folder("race");
        let p = blank_project("T");
        project::save_to_folder(&d, &p, None).unwrap();
        let (a, _) = crate::ops::apply(&p, "add-scene", &json!({ "name": "Cave" })).unwrap();
        let (b, _) = crate::ops::apply(&p, "add-scene", &json!({ "name": "Hill" })).unwrap();
        write(&d, &p, &a, "add-scene", json!({}), "Cave").unwrap().unwrap();
        let e = write(&d, &p, &b, "add-scene", json!({}), "Hill").unwrap_err();
        assert!(e.contains("run it again"), "{e}");
        let now = project::read_folder(&d).unwrap();
        assert!(project::changed_paths(&a, &now).is_empty(), "the first's step stands, whole");
        assert_eq!(snapshots(&d).len(), 1, "and the second left no step");
        // Read again, it goes through.
        let (b, _) = crate::ops::apply(&now, "add-scene", &json!({ "name": "Hill" })).unwrap();
        assert!(write(&d, &now, &b, "add-scene", json!({}), "Hill").unwrap().is_some());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_window_with_unsaved_work_is_found() {
        let root = folder("instances");
        let proj = folder("open-project");
        // A live window: its lock held.
        let lock = File::create(root.join("7.lock")).unwrap();
        lock.lock().unwrap();
        fs::write(root.join("7.project"), proj.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(unsaved_in_window(&root, &proj), None, "open, but saved");
        fs::write(root.join("7.unsaved"), "").unwrap();
        assert_eq!(unsaved_in_window(&root, &proj), Some(7));
        assert_eq!(unsaved_in_window(&root, &root), None, "another project");
        lock.unlock().unwrap();
        assert_eq!(unsaved_in_window(&root, &proj), None, "a window that's gone");
        drop(lock);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&proj);
    }
}
