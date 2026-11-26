//! Freehold: no absolute paths in saved projects, and this PC's private link cache (the user's rule,
//! 2026-11-18; `texturecraft_engine::freehold_paths`). A project stores its mesh file relative inside its folder,
//! else by file name; the author's PC reopens it silently from the link cache; another PC finds what's beside the
//! project, and `file.locateMesh` (the ask-once dialog's answer) is cached; an old absolute path opens and the
//! next save strips it; an agent can't locate. Each test uses its own cache file, never the app-data one, and
//! they run one at a time (the cache file is set for the whole process). Written by brandkit.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use texturecraft_engine::freehold_paths::{self, set_link_cache_file, stored};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute, freehold};

const OBJ: &str = "v -1 -1 0\nv 1 -1 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nf 1/1 2/2 3/3\n";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A fresh folder for `test`.
fn place(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fh-texture-paths-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::path::absolute(dir).unwrap()
}

fn write(path: &Path, text: &str) -> String {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    path.display().to_string()
}

fn project_file(dir: &Path, name: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    dir.join(format!("{name}.{}", texturecraft_engine::core::PROJECT_EXT)).display().to_string()
}

/// A project made from the mesh file `mesh` (`file.new`, as the app's New project does).
fn made_from(mesh: &str) -> Session {
    let mut s = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut s, "file.new", &json!({"mesh": mesh, "resolution": 128})).unwrap();
    assert_eq!(s.doc.project.mesh_path, mesh, "in memory the mesh file is absolute");
    s
}

fn open(path: &str) -> (Session, Value) {
    let mut s = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let reply = execute(&mut s, "file.open", &json!({"path": path})).unwrap();
    (s, reply)
}

/// Every entry of the project zip at `path`: (name, bytes).
fn entries(path: &str) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes).unwrap();
            (f.name().unwrap().to_string(), bytes)
        })
        .collect()
}

fn stored_mesh_path(path: &str) -> String {
    let (_, json) = entries(path).into_iter().find(|(name, _)| name == "project.json").expect("project.json");
    let project: Value = serde_json::from_slice(&json).unwrap();
    project.get("mesh_path").and_then(Value::as_str).unwrap_or_default().to_string()
}

/// No folder of this PC anywhere in the saved file: not the test folder (in any spelling), and not the user name
/// in project.json.
fn names_no_host_path(path: &str, dir: &Path) {
    let folder = dir.display().to_string();
    let needles = [folder.clone(), folder.replace('\\', "/"), folder.replace('\\', "\\\\")];
    for (name, bytes) in entries(path) {
        let text = String::from_utf8_lossy(&bytes);
        for needle in &needles {
            assert!(!text.contains(needle.as_str()) && !name.contains(needle.as_str()), "{name} holds {needle}");
        }
        if name == "project.json" {
            for user in ["USERNAME", "USER"].iter().filter_map(|v| std::env::var(v).ok()).filter(|u| u.len() >= 3) {
                assert!(!text.contains(&user), "project.json holds the user name");
            }
            assert!(!text.contains(":\\\\") && !text.contains(":/"), "project.json holds a drive path: {text}");
        }
    }
}

#[test]
fn the_rule() {
    let owner = if cfg!(windows) { r"D:\work\robot\robot.free-texture" } else { "/work/robot/robot.free-texture" };
    let inside = if cfg!(windows) { r"D:\work\robot\meshes\robot.fbx" } else { "/work/robot/meshes/robot.fbx" };
    let outside = if cfg!(windows) { r"D:\models\robot.fbx" } else { "/models/robot.fbx" };
    assert_eq!(stored(Some(owner), inside), "meshes/robot.fbx");
    assert_eq!(stored(Some(owner), outside), "robot.fbx");
    assert_eq!(stored(None, inside), "robot.fbx", "no folder: the file name");
    assert_eq!(stored(Some(owner), r"\\host\share\robot.fbx"), "robot.fbx");
    assert_eq!(stored(Some(owner), r"C:\Users\someone\Desktop\robot.fbx"), "robot.fbx", "an old project from another PC or OS");
    assert_eq!(stored(Some(owner), "../robot.fbx"), "robot.fbx", "nothing climbs out of the folder");
    assert_eq!(stored(Some(owner), "meshes/robot.fbx"), "meshes/robot.fbx", "a stored name stays");
    assert_eq!(stored(Some(owner), "https://example.org/robot.fbx"), "https://example.org/robot.fbx");
    assert_eq!(stored(Some(owner), ""), "");
}

#[test]
fn the_authors_pc_reopens_silently_and_the_file_holds_no_absolute_path() {
    let _one = one_at_a_time();
    let dir = place("author");
    set_link_cache_file(Some(dir.join("author-cache.json")));
    let far = write(&dir.join("models").join("tri.obj"), OBJ);
    let near = write(&dir.join("project").join("meshes").join("near.obj"), OBJ);

    // A mesh outside the project's folder: the file name only, and the author's link cache knows where it is.
    let mut s = made_from(&far);
    let saved = project_file(&dir.join("project"), "far");
    execute(&mut s, "file.saveAs", &json!({"path": saved})).unwrap();
    assert_eq!(stored_mesh_path(&saved), "tri.obj");
    names_no_host_path(&saved, &dir);
    let (reopened, reply) = open(&saved);
    assert_eq!(reopened.remembered_mesh_path(), Some(far.as_str()), "the author's PC resolves it from the link cache");
    assert_eq!(reply["meshFile"], json!({"stored": "tri.obj", "found": true}));

    // A mesh inside the project's folder: relative, found beside the project without the cache.
    let mut s = made_from(&near);
    let saved = project_file(&dir.join("project"), "near");
    execute(&mut s, "file.saveAs", &json!({"path": saved})).unwrap();
    assert_eq!(stored_mesh_path(&saved), "meshes/near.obj");
    names_no_host_path(&saved, &dir);
    set_link_cache_file(Some(dir.join("empty-cache.json")));
    let (reopened, _) = open(&saved);
    assert_eq!(reopened.remembered_mesh_path(), Some(near.as_str()));

    // Bytes with no folder (a browser download) name the file only.
    let pf = texturecraft_engine::formats::load_project_bytes(&made_from(&near).to_project_bytes().unwrap()).unwrap();
    assert_eq!(pf.project.mesh_path, "near.obj");
    set_link_cache_file(None);
}

#[test]
fn another_pc_finds_what_is_beside_the_project_and_a_located_file_is_cached_once() {
    let _one = one_at_a_time();
    let dir = place("another-pc");
    set_link_cache_file(Some(dir.join("author-cache.json")));
    let far = write(&dir.join("models").join("tri.obj"), OBJ);
    let mut s = made_from(&far);
    let saved = project_file(&dir.join("project"), "shared");
    execute(&mut s, "file.saveAs", &json!({"path": saved})).unwrap();

    // Another PC: its own, empty cache. The project opens; the mesh file is reported missing.
    let other_cache = dir.join("other-cache.json");
    set_link_cache_file(Some(other_cache.clone()));
    let (mut there, reply) = open(&saved);
    assert_eq!(reply["meshFile"], json!({"stored": "tri.obj", "found": false}));
    assert!(there.remembered_mesh_path().is_none());
    assert_eq!(freehold_paths::missing_mesh(&there).as_deref(), Some("tri.obj"), "what the desktop app asks for");
    assert!(!there.modified);

    // The answer (the ask-once dialog's): cached on this PC, and the next save still stores the name.
    let reply = execute(&mut there, "file.locateMesh", &json!({"path": far})).unwrap();
    assert_eq!(reply["stored"], "tri.obj");
    assert!(!there.modified, "the same name: nothing to save");
    assert_eq!(there.remembered_mesh_path(), Some(far.as_str()));
    assert!(std::fs::read_to_string(&other_cache).unwrap().contains("tri.obj"));
    assert!(freehold_paths::missing_mesh(&there).is_none(), "asked once");
    execute(&mut there, "file.save", &Value::Null).unwrap();
    assert_eq!(stored_mesh_path(&saved), "tri.obj");
    names_no_host_path(&saved, &dir);
    let (again, reply) = open(&saved);
    assert_eq!(again.remembered_mesh_path(), Some(far.as_str()), "reopened silently on this PC from then on");
    assert_eq!(reply["meshFile"]["found"], true);

    // A file with another name changes what's stored, so the project needs saving.
    let renamed = write(&dir.join("models").join("tri-v2.obj"), OBJ);
    let (mut there, _) = open(&saved);
    execute(&mut there, "file.locateMesh", &json!({"path": renamed})).unwrap();
    assert!(there.modified);
    assert!(execute(&mut there, "file.locateMesh", &json!({"path": dir.join("nothing.obj").display().to_string()})).is_err());
    set_link_cache_file(None);
}

#[test]
fn an_old_project_with_an_absolute_path_opens_and_the_next_save_strips_it() {
    let _one = one_at_a_time();
    let dir = place("old");
    set_link_cache_file(Some(dir.join("cache.json")));
    let far = write(&dir.join("models").join("tri.obj"), OBJ);
    // As upstream wrote it: the absolute path in project.json.
    let s = made_from(&far);
    let mut pf = s.project_file();
    pf.project.mesh_path = far.clone();
    let old = project_file(&dir.join("project"), "old");
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(&old, texturecraft_engine::formats::save_project_bytes(&pf).unwrap()).unwrap();
    assert_eq!(stored_mesh_path(&old), far);

    let (mut opened, reply) = open(&old);
    assert_eq!(opened.remembered_mesh_path(), Some(far.as_str()), "the old absolute path is followed");
    assert_eq!(reply["meshFile"]["found"], true);
    execute(&mut opened, "file.save", &Value::Null).unwrap();
    assert_eq!(stored_mesh_path(&old), "tri.obj", "stripped on save");
    names_no_host_path(&old, &dir);

    // An old absolute path to a file that isn't here (another PC's): it opens, and Save keeps only the name.
    let mut pf = s.project_file();
    pf.project.mesh_path = if cfg!(windows) { r"C:\Users\someone\Desktop\robot.fbx" } else { "/home/someone/robot.fbx" }.to_string();
    std::fs::write(&old, texturecraft_engine::formats::save_project_bytes(&pf).unwrap()).unwrap();
    let (mut opened, reply) = open(&old);
    assert_eq!(reply["meshFile"], json!({"stored": "robot.fbx", "found": false}));
    execute(&mut opened, "file.save", &Value::Null).unwrap();
    assert_eq!(stored_mesh_path(&old), "robot.fbx");
    assert!(!String::from_utf8_lossy(&entries(&old).into_iter().find(|(n, _)| n == "project.json").unwrap().1).contains("someone"));
    set_link_cache_file(None);
}

#[test]
fn an_agent_never_locates_a_file() {
    let _one = one_at_a_time();
    let dir = place("agent");
    set_link_cache_file(Some(dir.join("cache.json")));
    let far = write(&dir.join("models").join("tri.obj"), OBJ);
    let mut s = made_from(&far);
    let saved = project_file(&dir.join("project"), "p");
    execute(&mut s, "file.saveAs", &json!({"path": saved})).unwrap();
    set_link_cache_file(Some(dir.join("fresh.json")));
    let (mut there, _) = open(&saved);
    let refused = freehold::as_agent(|| execute(&mut there, "file.locateMesh", &json!({"path": far}))).unwrap_err();
    assert!(refused.to_string().contains("agent"), "{refused}");
    assert!(there.remembered_mesh_path().is_none());
    assert!(!dir.join("fresh.json").exists(), "nothing was cached");
    set_link_cache_file(None);
}
