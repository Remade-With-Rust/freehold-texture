//! Freehold: no absolute paths in the files a project travels in (the user's rule, 2026-11-18). The one host path
//! Freehold Texture keeps in a project is the file its mesh was imported from (`mesh_path`, what Reimport mesh reads
//! again; the mesh itself is stored inside the project). Upstream stored it absolute, so every shared project
//! carried the sender's folders and Windows user name. Now, as in Freehold Material:
//!
//! - a mesh inside the project's folder is stored relative to the project (`meshes/robot.fbx`);
//! - a mesh anywhere else is stored as its file name only (`robot.fbx`): no folders, drive or user name;
//! - a project written with no folder (a browser download, bytes) stores the file name only;
//! - in memory the path stays absolute, so Reimport mesh reads the file it came from;
//! - each PC keeps a private **link cache** in Freehold Texture's app-data folder (`link-cache.json`, never in a
//!   project): project + stored name -> the absolute path where the file was found. Saves and the ask-once answer
//!   fill it. On open, a mesh not found beside the project is looked up there, so the author's own PC resolves
//!   silently;
//! - on another PC a mesh found neither beside the project nor in the cache is asked for once by the desktop app
//!   (`file.locateMesh`, which agents can't run), then cached. Agent channels never ask: over MCP and `serve` the
//!   open reply says the mesh file is missing (`meshFile.found`), and nothing reads the host or the cache for them;
//! - an old project's absolute path still opens (followed when it is a file on a local drive, never a network
//!   path), and the next save strips it.
//!
//! Smart materials, brush presets, project templates and export presets name no host file (audited for -2);
//! recent files, the last folders and the data folder are app settings, never written into a document.
//! Written by brandkit.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use texturecraft_core::Project;

use crate::Session;

/// How `source` (a host path: absolute in memory, or a stored name an open couldn't resolve) is stored in a
/// project saved at `owner` (`None`: a file with no folder).
pub fn stored(owner: Option<&str>, source: &str) -> String {
    if source.is_empty() || source.contains("://") {
        return source.to_string();
    }
    let path = Path::new(source);
    if path.is_absolute() || path.has_root() {
        if let Some(owner) = owner.map(absolute_of)
            && let Some(folder) = owner.parent()
            && let Ok(inside) = path.strip_prefix(folder)
            && !inside.as_os_str().is_empty()
            && safe_relative(inside)
        {
            return slashes(inside);
        }
        return leaf(source);
    }
    if safe_relative(path) { slashes(path) } else { leaf(source) }
}

/// `project` as it is written into a file at `owner`.
pub fn for_file(project: &Project, owner: Option<&str>) -> Project {
    let mut project = project.clone();
    project.mesh_path = stored(owner, &project.mesh_path);
    project
}

/// The session's project file for a save at `owner`. With `remember`, this PC's link cache learns where the mesh
/// file is, for a reopen of `owner`.
pub fn project_file_for(s: &Session, owner: Option<&str>, remember: bool) -> texturecraft_formats::ProjectFile {
    let mut pf = s.project_file();
    pf.project.mesh_path = stored(owner, &s.doc.project.mesh_path);
    #[cfg(not(target_arch = "wasm32"))]
    if remember && let Some(owner) = owner {
        remember_mesh(owner, &s.doc.project.mesh_path);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = remember; // no link cache in the browser
    pf
}

/// [`project_file_for`] encoded.
pub fn project_bytes_for(s: &Session, owner: Option<&str>, remember: bool) -> crate::Result<Vec<u8>> {
    texturecraft_formats::save_project_bytes(&project_file_for(s, owner, remember)).map_err(|e| crate::EngineError::Other(e.to_string()))
}

/// A path's last part, whichever separator it was written with (an old project may come from another OS).
fn leaf(source: &str) -> String {
    let name = source.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(source);
    name.rsplit(':').next().unwrap_or(name).to_string()
}

/// Only plain names below the folder: no root, drive, `..`, `:` (drive-relative and stream names) or `\` (a
/// Windows path read on another OS).
fn safe_relative(path: &Path) -> bool {
    use std::path::Component;
    path.components().all(|c| match c {
        Component::Normal(part) => !part.to_string_lossy().contains([':', '\\']),
        Component::CurDir => true,
        _ => false,
    }) && path.components().any(|c| matches!(c, Component::Normal(_)))
}

fn slashes(path: &Path) -> String {
    use std::path::Component;
    path.components().filter_map(|c| if let Component::Normal(part) = c { Some(part.to_string_lossy().into_owned()) } else { None }).collect::<Vec<_>>().join("/")
}

fn absolute_of(path: &str) -> PathBuf {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path))
    }
    #[cfg(target_arch = "wasm32")]
    {
        PathBuf::from(path)
    }
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn text(path: &Path) -> String {
    path.display().to_string()
}

/// Whether the mesh file the session names is here (an absolute path to a file).
fn found(s: &Session) -> bool {
    let path = Path::new(&s.doc.project.mesh_path);
    path.is_absolute() && path.is_file()
}

/// The mesh file the open project names but couldn't find (its stored name), if any.
pub fn missing_mesh(s: &Session) -> Option<String> {
    (!s.doc.project.mesh_path.is_empty() && !s.doc.project.mesh_path.contains("://") && !found(s)).then(|| stored(s.path.as_deref(), &s.doc.project.mesh_path))
}

/// The project's mesh file as an open reports it: `{stored, found}`, or null without one.
pub fn mesh_file_json(s: &Session) -> Value {
    if s.doc.project.mesh_path.is_empty() {
        return Value::Null;
    }
    json!({"stored": stored(s.path.as_deref(), &s.doc.project.mesh_path), "found": found(s)})
}

/// `reply` (a session's `file.open` reply) with `meshFile` ([`mesh_file_json`]).
pub fn with_mesh_file(mut reply: Value, s: &Session) -> Value {
    if let Some(o) = reply.as_object_mut() {
        o.insert("meshFile".into(), mesh_file_json(s));
    }
    reply
}

fn log_missing(s: &mut Session, name: &str) {
    s.log.push(format!("The mesh file {name} this project was made from isn't beside the project; Reimport mesh asks for it"));
}

/// For an agent channel's open (MCP, `serve`): never the host or the link cache, only whether the stored mesh
/// file is beside the project inside the agent's workspace (`is_file` answers for workspace paths). The session
/// keeps the stored name. Replies `{stored, found}`, or null without a mesh file.
pub fn check_mesh_for_agent(s: &mut Session, project: &str, is_file: impl Fn(&str) -> bool) -> Value {
    let raw = s.doc.project.mesh_path.clone();
    if raw.is_empty() {
        return Value::Null;
    }
    let name = stored(None, &raw);
    let folder = project.rsplit_once(['/', '\\']).map(|(dir, _)| dir).unwrap_or("");
    let beside = if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") };
    let found = !name.contains("://") && is_file(&beside);
    s.doc.project.mesh_path = name.clone();
    if !found {
        log_missing(s, &name);
    }
    json!({"stored": name, "found": found})
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use crate::commands::{CommandSpec, always, bad, strp};
    use std::sync::Mutex;

    static CACHE_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

    /// Where this PC's link cache lives: Freehold Texture's app-data folder (tests point it elsewhere with
    /// [`set_link_cache_file`]; the engine's own unit tests never touch it).
    pub fn link_cache_file() -> Option<PathBuf> {
        if let Some(p) = CACHE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            return Some(p);
        }
        if cfg!(test) {
            return None;
        }
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
        } else {
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        }?;
        Some(base.join("Freehold Texture").join("data").join("link-cache.json"))
    }

    /// Points the link cache at `file` (`None`: back to the app-data folder). For tests.
    pub fn set_link_cache_file(file: Option<PathBuf>) {
        *CACHE_FILE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = file;
    }

    fn cache_key(project: &str, stored: &str) -> String {
        format!("{}|{stored}", text(&absolute_of(project)))
    }

    fn read_cache() -> serde_json::Map<String, Value> {
        let Some(file) = link_cache_file() else { return serde_json::Map::new() };
        std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
    }

    /// The absolute path this PC last found `stored` at, for the project `project`.
    pub fn cached(project: &str, stored: &str) -> Option<String> {
        read_cache().get(&cache_key(project, stored)).and_then(Value::as_str).map(str::to_string)
    }

    /// Remembers, on this PC only, where the mesh file of the project at `project` is (when it is a file here).
    pub fn remember_mesh(project: &str, mesh_path: &str) {
        let path = Path::new(mesh_path);
        if mesh_path.is_empty() || !path.is_absolute() || !path.is_file() {
            return;
        }
        let Some(file) = link_cache_file() else { return };
        let mut cache = read_cache();
        let key = cache_key(project, &stored(Some(project), mesh_path));
        if cache.get(&key).and_then(Value::as_str) == Some(mesh_path) {
            return;
        }
        cache.insert(key, Value::String(mesh_path.to_string()));
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&Value::Object(cache)) {
            let _ = std::fs::write(&file, bytes);
        }
    }

    /// A local absolute path: on Windows a drive path, never a network (`\\host\share`) or device path, so an
    /// old project can't make this PC contact another computer on open.
    fn local_absolute(path: &Path) -> bool {
        if !path.is_absolute() {
            return false;
        }
        #[cfg(windows)]
        {
            use std::path::{Component, Prefix};
            matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    /// On open (the app, the command line's `run` and `batch`, the app's control channel): finds the mesh file
    /// the project at `project` names, silently. An old absolute path is followed when it is a local file; a
    /// stored name is looked for beside the project, then in this PC's link cache. Not found, the session keeps
    /// the path it would have beside the project (so Save stores the same name, and Reimport mesh asks).
    pub fn resolve_mesh(s: &mut Session, project: &str) {
        let raw = s.doc.project.mesh_path.clone();
        if raw.is_empty() || raw.contains("://") {
            return;
        }
        let path = Path::new(&raw);
        if (path.is_absolute() || path.has_root()) && texturecraft_core::reads_old("mesh-path:absolute") && local_absolute(path) && path.is_file() {
            return;
        }
        let project_path = absolute_of(project);
        let name = stored(Some(&text(&project_path)), &raw);
        let mut beside = project_path.parent().map(Path::to_path_buf).unwrap_or_default();
        beside.extend(name.split('/'));
        if beside.is_file() {
            s.doc.project.mesh_path = text(&beside);
            return;
        }
        if let Some(found) = cached(project, &name)
            && Path::new(&found).is_file()
        {
            s.doc.project.mesh_path = found;
            return;
        }
        s.doc.project.mesh_path = text(&beside);
        log_missing(s, &name);
    }

    /// Sets the mesh file to `absolute` (Reimport mesh with a file, the ask-once answer) and, for a project with a
    /// file, remembers it in this PC's link cache.
    pub fn set_mesh_path(s: &mut Session, absolute: &str) {
        s.doc.project.mesh_path = absolute.to_string();
        if let Some(project) = s.path.clone() {
            remember_mesh(&project, absolute);
        }
    }

    pub fn specs() -> Vec<CommandSpec> {
        vec![crate::cmd!(
            "file.locateMesh",
            "Locate mesh file",
            [],
            None,
            "{path} — the file the project's mesh was imported from, when it wasn't found on open (desktop only; not for agents). The next save stores it by Freehold's rule: relative inside the project's folder, else the file name",
            always,
            locate
        )]
    }

    fn locate(s: &mut Session, p: &Value) -> crate::Result<Value> {
        const CMD: &str = "file.locateMesh";
        if crate::freehold::agent_channel() {
            return Err(bad(CMD, "an agent can't point the project at a file on this computer"));
        }
        let path = strp(p, "path").filter(|p| !p.trim().is_empty()).ok_or_else(|| bad(CMD, "`path` is required"))?;
        let target = absolute_of(path);
        if !target.is_file() {
            return Err(bad(CMD, format!("{} is not a file", text(&target))));
        }
        let before = stored(s.path.as_deref(), &s.doc.project.mesh_path);
        set_mesh_path(s, &text(&target));
        let after = stored(s.path.as_deref(), &s.doc.project.mesh_path);
        if before != after {
            s.modified = true;
        }
        Ok(json!({"path": text(&target), "stored": after}))
    }
}

#[cfg(target_arch = "wasm32")]
pub fn specs() -> Vec<crate::commands::CommandSpec> {
    Vec::new()
}
