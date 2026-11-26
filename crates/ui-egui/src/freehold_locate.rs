//! Freehold: the mesh file a project names (what Reimport mesh reads again) that an open couldn't find, beside the
//! project or in this PC's link cache, is asked for once: when a person opens the project in the app (the Open
//! dialog, Recent projects, the start window, a dropped file, or the app started with the project, as a
//! double-click does), a file dialog asks for it, and the answer goes to
//! `file.locateMesh`, which caches it for this PC. Each project's mesh file is asked for once per run; a cancelled
//! dialog isn't repeated. Agents never get here: the app's control channel and MCP run commands, not this
//! dialog. Written by brandkit.

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde_json::json;

use crate::TextureCraftApp;
use crate::file_dialogs::{Bound, FileDialog};
use crate::i18n::tr;

static ASKED: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());
/// The project the app was started with (a double-click, or a path on its command line), asked about on the
/// first frame of the app that holds it.
static AT_LAUNCH: Mutex<Option<String>> = Mutex::new(None);

/// The app was started with the project at `path` (main.rs, before the window opens).
pub fn ask_at_launch(path: &str) {
    *AT_LAUNCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path.to_string());
}

/// Every frame: the first frame of the app holding the project it was started with asks about it once.
pub fn launch(app: &mut TextureCraftApp) {
    let mut pending = AT_LAUNCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if pending.is_none() || *pending != app.session.path {
        return;
    }
    *pending = None;
    drop(pending);
    ask(app);
}

/// After a person opened a project: ask for its mesh file if it is missing and wasn't asked for yet.
pub(crate) fn ask(app: &mut TextureCraftApp) {
    let Some(missing) = texturecraft_engine::freehold_paths::missing_mesh(&app.session) else { return };
    let project = app.session.path.clone().unwrap_or_default();
    if !ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((project, missing.clone())) {
        return;
    }
    let name = missing.rsplit('/').next().unwrap_or(&missing).to_string();
    let dialog = FileDialog::open().file_name(name).filter(tr("3D meshes"), &texturecraft_engine::formats::mesh_import::MESH_EXTENSIONS);
    app.ask_file(dialog, Bound::Project, |app, paths| {
        if let Some(p) = paths.first() {
            app.run("file.locateMesh", json!({"path": p.display().to_string()}));
        }
    });
}
