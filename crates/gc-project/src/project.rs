//! A project as the editor holds it: project-relative path -> file bytes, the same files the
//! compiler and the CLI read (schemas/). A value is never changed in place: edits make a
//! new value that shares the unchanged files, so undo is a list of values.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use serde_json::Value;

pub type Bytes = Arc<Vec<u8>>;

#[derive(Clone, Default)]
pub struct Project {
    /// The folder's name, for titles and exported files.
    pub name: String,
    pub files: Arc<BTreeMap<String, Bytes>>,
}

impl std::fmt::Debug for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Project({}, {} files)", self.name, self.files.len())
    }
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project { name: name.to_owned(), files: Arc::default() }
    }

    /// The same value (not just equal contents): what undo and "unsaved" compare.
    pub fn same(&self, other: &Project) -> bool {
        Arc::ptr_eq(&self.files, &other.files)
    }

    pub fn read_json(&self, path: &str) -> Option<Value> {
        parsed(self.files.get(path)?)
    }

    /// A copy with one file replaced, added or (with None) removed.
    pub fn with_file(&self, path: &str, data: Option<Vec<u8>>) -> Project {
        let mut files = (*self.files).clone();
        match data {
            Some(d) => files.insert(path.to_owned(), Arc::new(d)),
            None => files.remove(path),
        };
        Project { name: self.name.clone(), files: Arc::new(files) }
    }

    /// JSON as project files keep it: two-space indents, key order kept, a final newline.
    pub fn with_json(&self, path: &str, v: &Value) -> Project {
        let mut text = serde_json::to_string_pretty(v).expect("JSON values serialise");
        text.push('\n');
        self.with_file(path, Some(text.into_bytes()))
    }

    /// The files directly in one of the project's folders, sorted.
    pub fn files_in(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.files.keys().filter(|k| k.strip_prefix(&prefix).is_some_and(|r| !r.contains('/'))).cloned().collect()
    }

    /// The files for the compiler, copied (tests change them). To build, give the project
    /// itself: it is `gc_studio::Files`, and nothing is copied but what the compiler reads.
    pub fn mem_files(&self) -> gc_studio::MemFiles {
        gc_studio::MemFiles(self.files.iter().map(|(k, v)| (k.clone(), v.to_vec())).collect())
    }

    /// The cart name from project.json.
    pub fn cart_name(&self) -> String {
        self.read_json("project.json")
            .and_then(|j| j["cart"]["name"].as_str().map(str::to_owned))
            .unwrap_or_else(|| self.name.clone())
    }
}

/// The parsed files kept at most; past it the lot is dropped (the ones in use come back).
const PARSED_KEPT: usize = 2048;

/// A file's JSON. The window asks for the same files many times a frame (every scene, to
/// list them), and a file's bytes never change in place, so each is parsed once and kept by
/// where its bytes are; keeping the bytes too, that place can't come to hold another file.
fn parsed(data: &Bytes) -> Option<Value> {
    /// By where the bytes are: the bytes (held, so the place stays theirs) and their JSON.
    type Kept = HashMap<usize, (Bytes, Option<Value>)>;
    static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);
    let key = Arc::as_ptr(data) as usize;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = kept.get(&key) {
        return v.clone();
    }
    let v: Option<Value> = serde_json::from_slice(data).ok();
    if kept.len() >= PARSED_KEPT {
        kept.clear();
    }
    kept.insert(key, (data.clone(), v.clone()));
    v
}

impl gc_studio::Files for Project {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        self.files.get(path).map(|d| d.to_vec()).ok_or_else(|| "no such file".to_owned())
    }
    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.files.keys().filter_map(|k| k.strip_prefix(&prefix)).filter(|k| !k.contains('/')).map(str::to_owned).collect()
    }
}

/// Paths whose contents differ between two projects (added, changed or removed).
pub fn changed_paths(a: &Project, b: &Project) -> Vec<String> {
    let mut out: Vec<String> = b
        .files
        .iter()
        .filter(|(k, v)| a.files.get(*k).is_none_or(|o| !Arc::ptr_eq(o, v) && o != *v))
        .map(|(k, _)| k.clone())
        .collect();
    out.extend(a.files.keys().filter(|k| !b.files.contains_key(*k)).cloned());
    out.sort();
    out
}

/// What a project folder keeps: not build output or hidden files.
fn skip(name: &str) -> bool {
    name.starts_with('.') || name == "build" || name == "node_modules"
}

/// Read the project in a folder.
pub fn read_folder(dir: &Path) -> Result<Project, String> {
    // `seen`: the folders read, by their real paths, so a link back up the tree is read once
    // and not for ever.
    fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Bytes>, seen: &mut HashSet<PathBuf>) -> Result<(), String> {
        if !seen.insert(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned())) {
            return Ok(());
        }
        let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries {
            let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = e.file_name().to_string_lossy().into_owned();
            if skip(&name) {
                continue;
            }
            let path = e.path();
            if path.is_dir() {
                walk(&path, &format!("{prefix}{name}/"), out, seen)?;
            } else {
                let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                out.insert(format!("{prefix}{name}"), Arc::new(data));
            }
        }
        Ok(())
    }
    // Looked for first: a folder that isn't a project (Documents, dropped by mistake) is never
    // read through.
    if !dir.join("project.json").is_file() {
        return Err(format!("{} has no project.json: pick a project's folder", dir.display()));
    }
    let mut files = BTreeMap::new();
    walk(dir, "", &mut files, &mut HashSet::new())?;
    let name = dir.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
    Ok(Project { name, files: Arc::new(files) })
}

/// Write `data` as the file `full`, whole or not at all: into a file beside it (hidden, so
/// `read_folder` never takes a leftover for the project's), which then takes its place. A
/// crash or a power cut part-way leaves the file as it was, not cut short. Where the file
/// can't be replaced that way (another program holds it open), it is written over.
pub fn write_file(full: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let name = full.file_name().ok_or(std::io::ErrorKind::InvalidInput)?.to_string_lossy();
    let tmp = full.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let staged = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    let placed = staged.and_then(|_| std::fs::rename(&tmp, full));
    if placed.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return std::fs::write(full, data);
    }
    Ok(())
}

/// Write the files that differ from `saved` (all of them without it), and delete the ones
/// that were removed. Returns how many paths it touched.
pub fn save_to_folder(dir: &Path, p: &Project, saved: Option<&Project>) -> Result<usize, String> {
    let paths = match saved {
        Some(s) => changed_paths(s, p),
        None => p.files.keys().cloned().collect(),
    };
    for path in &paths {
        let full = dir.join(path);
        match p.files.get(path) {
            Some(data) => {
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                write_file(&full, data).map_err(|e| format!("{}: {e}", full.display()))?;
            }
            // Gone already is as good as removed; one that won't go would come back on the
            // next load, so it is said.
            None => match std::fs::remove_file(&full) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", full.display())),
                _ => {}
            },
        }
    }
    Ok(paths.len())
}

/// The folder to save a project called `name` in when `chosen` was picked: `chosen` itself
/// when it is empty, otherwise a new folder in it named after the game, so a project never
/// mixes its files with another's or with whatever else is there.
pub fn target_folder(chosen: &Path, name: &str) -> Result<PathBuf, String> {
    let empty = |d: &Path| std::fs::read_dir(d).map_or(true, |mut r| r.next().is_none());
    if chosen.join("project.json").exists() {
        return Err(format!("{} already holds a project. Choose an empty folder, or one to make the game's folder in.", chosen.display()));
    }
    if empty(chosen) {
        return Ok(chosen.to_owned());
    }
    let sub = chosen.join(folder_name(name));
    if !empty(&sub) {
        return Err(format!("{} already exists. Choose another folder.", sub.display()));
    }
    Ok(sub)
}

/// A game's name as a folder name: no characters Windows refuses, no trailing dots or spaces.
pub fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_owned();
    if s.is_empty() { "My game".into() } else { s }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn example() -> Project {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
        let mut p = read_folder(&dir).unwrap();
        p.name = "demo".into();
        p
    }

    #[test]
    fn saving_into_a_folder_never_mixes_projects() {
        let root = std::env::temp_dir().join(format!("gcstudio-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(target_folder(&root, "Quest").unwrap(), root, "an empty folder is used as it is");
        std::fs::write(root.join("notes.txt"), "x").unwrap();
        assert_eq!(target_folder(&root, "Quest: Part 2?").unwrap(), root.join("Quest_ Part 2_"), "a folder made for it");
        std::fs::create_dir_all(root.join("Quest")).unwrap();
        assert_eq!(target_folder(&root, "Quest").unwrap(), root.join("Quest"), "an empty one already there will do");
        std::fs::write(root.join("Quest").join("a.txt"), "x").unwrap();
        assert!(target_folder(&root, "Quest").is_err(), "a full one won't");
        std::fs::write(root.join("project.json"), "{}").unwrap();
        assert!(target_folder(&root, "Other").unwrap_err().contains("already holds a project"));
        assert_eq!(folder_name(" ..."), "My game");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn edits_share_unchanged_files_and_track_changes() {
        let a = example();
        assert_eq!(a.cart_name(), "DEMO");
        assert!(a.files_in("sprites").contains(&"sprites/hero.json".to_owned()));
        let mut j = a.read_json("project.json").unwrap();
        j["cart"]["name"] = "OTHER".into();
        let b = a.with_json("project.json", &j);
        assert_eq!((a.cart_name(), b.cart_name()), ("DEMO".into(), "OTHER".into()));
        assert!(Arc::ptr_eq(&a.files["icon.png"], &b.files["icon.png"]));
        let c = b.with_file("icon.png", None).with_file("new.txt", Some(vec![1]));
        assert_eq!(changed_paths(&a, &c), ["icon.png", "new.txt", "project.json"]);
        // Same bytes in a new allocation is not a change.
        let d = a.with_file("icon.png", Some(a.files["icon.png"].to_vec()));
        assert!(changed_paths(&a, &d).is_empty());
    }

    #[test]
    fn a_save_replaces_files_whole_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("gc-editor-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = Project::new("t").with_file("project.json", Some(b"{}".to_vec())).with_file("scenes/a.json", Some(vec![1; 4096]));
        save_to_folder(&dir, &p, None).unwrap();
        let q = p.with_file("scenes/a.json", Some(vec![2; 10])).with_file("project.json", None);
        assert_eq!(save_to_folder(&dir, &q, Some(&p)).unwrap(), 2);
        assert_eq!(std::fs::read(dir.join("scenes/a.json")).unwrap(), vec![2; 10]);
        assert!(!dir.join("project.json").exists());
        let left: Vec<_> = std::fs::read_dir(dir.join("scenes")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["a.json"], "no working files stay");
        // Removed twice (gone already) is no error.
        assert!(save_to_folder(&dir, &q, Some(&p)).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_compiler_reads_a_project_as_it_reads_its_copy() {
        use gc_studio::Files;
        let p = example();
        let m = p.mem_files();
        for dir in ["scenes", "sprites", "backgrounds", "nowhere"] {
            assert_eq!(p.list(dir), m.list(dir), "{dir}");
        }
        assert_eq!(p.read("project.json"), m.read("project.json"));
        assert_eq!(p.read("nothing.json"), m.read("nothing.json"));
        assert_eq!(gc_studio::build(&p).ok().map(|b| b.rom), gc_studio::build(&m).ok().map(|b| b.rom));
    }

    /// A folder linked into itself is read once. (Making the link needs a right Windows
    /// doesn't always give: without it there is nothing to test.)
    #[test]
    fn a_folder_linked_into_itself_is_read_once() {
        let dir = std::env::temp_dir().join(format!("gc-editor-loop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        save_to_folder(&dir, &Project::new("t").with_file("project.json", Some(b"{}".to_vec())).with_file("scenes/a.json", Some(b"{}".to_vec())), None).unwrap();
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&dir, dir.join("scenes").join("up")).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&dir, dir.join("scenes").join("up")).is_ok();
        if linked {
            let p = read_folder(&dir).unwrap();
            assert_eq!(p.files.keys().collect::<Vec<_>>(), ["project.json", "scenes/a.json"]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_is_read_as_each_file_has_it_now() {
        let p = Project::new("t").with_file("a.json", Some(br#"{ "n": 1 }"#.to_vec())).with_file("bad.json", Some(b"{".to_vec()));
        assert_eq!(p.read_json("a.json").unwrap()["n"], 1);
        assert_eq!(p.read_json("a.json").unwrap()["n"], 1, "kept");
        assert_eq!((p.read_json("bad.json"), p.read_json("bad.json"), p.read_json("none.json")), (None, None, None));
        // A change is a new file, read anew; the old value still reads as it was. Many
        // more files than are kept all read right.
        let mut q = p.clone();
        for i in 2..PARSED_KEPT + 10 {
            q = q.with_file("a.json", Some(format!(r#"{{ "n": {i} }}"#).into_bytes()));
            assert_eq!(q.read_json("a.json").unwrap()["n"], i);
        }
        assert_eq!(p.read_json("a.json").unwrap()["n"], 1);
    }

    #[test]
    fn saves_only_what_changed() {
        let dir = std::env::temp_dir().join(format!("gc-editor-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = example();
        assert_eq!(save_to_folder(&dir, &a, None).unwrap(), a.files.len());
        let b = a.with_file("scenes/extra.json", Some(b"{}".to_vec())).with_file("icon.png", None);
        assert_eq!(save_to_folder(&dir, &b, Some(&a)).unwrap(), 2);
        let back = read_folder(&dir).unwrap();
        assert!(changed_paths(&b, &back).is_empty());
        assert!(read_folder(&dir.join("scenes")).unwrap_err().contains("no project.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
