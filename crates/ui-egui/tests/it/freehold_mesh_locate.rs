//! Freehold: a project's mesh file that isn't beside the project or in this PC's link cache is asked for once
//! when a person opens the project in the app (from the app, or by starting the app with it, as a double-click
//! does), the answer is cached, and the author's own PC never asks. The
//! app's control channel (an agent) opens the same project without any dialog and can't locate the file. The
//! native dialogs are answered by the test, as in file_dialogs.rs. Written by brandkit.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use egui_kittest::Harness;
use serde_json::json;
use texturecraft_engine::freehold_paths::set_link_cache_file;
use texturecraft_engine::{Session, execute};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::file_dialogs::{Answer, Request};

const OBJ: &str = "v -1 -1 0\nv 1 -1 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nf 1/1 2/2 3/3\n";

/// The link cache file is set for the whole process: these tests run one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

/// Every dialog is answered with `answer` and counted in `asked`.
fn answer_with(h: &mut Harness<'_, TextureCraftApp>, asked: &Arc<AtomicUsize>, answer: Option<PathBuf>) {
    let asked = asked.clone();
    h.state_mut().file_dialogs.set_override(Some(Box::new(move |_: &Request| {
        asked.fetch_add(1, Ordering::SeqCst);
        answer.clone().map_or(Answer::Cancelled, |path| Answer::Paths(vec![path]))
    })));
}

fn open(h: &mut Harness<'_, TextureCraftApp>, project: &str) {
    texturecraft_ui_egui::windows::open_path(h.state_mut(), project);
    h.run_steps(3);
}

#[test]
fn a_missing_mesh_file_is_asked_for_once_when_a_person_opens_the_project_and_never_for_an_agent() {
    let _one = one_at_a_time();
    let dir = std::path::absolute(std::env::temp_dir().join(format!("fh-texture-locate-{}", std::process::id()))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("models")).unwrap();
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let far = dir.join("models").join("tri.obj");
    std::fs::write(&far, OBJ).unwrap();
    let far_text = far.display().to_string();
    let ext = texturecraft_engine::core::PROJECT_EXT;
    let project = dir.join("project").join(format!("shared.{ext}")).display().to_string();

    // The author makes and saves the project; their link cache learns where the mesh file is.
    set_link_cache_file(Some(dir.join("author.json")));
    let mut author = Session::new_project("t", texturecraft_engine::geom::primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut author, "file.new", &json!({"mesh": far_text, "resolution": 128})).unwrap();
    execute(&mut author, "file.saveAs", &json!({"path": project})).unwrap();

    let asked = Arc::new(AtomicUsize::new(0));
    let mut h = harness();
    answer_with(&mut h, &asked, Some(far.clone()));

    // The author's PC: nothing is asked, the mesh file is known.
    open(&mut h, &project);
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the author's PC never asks");
    assert_eq!(h.state().session.remembered_mesh_path(), Some(far_text.as_str()));

    // Another PC (its own, empty cache): asked once; the answer is used and cached.
    let other = dir.join("other.json");
    set_link_cache_file(Some(other.clone()));
    open(&mut h, &project);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "asked once");
    assert_eq!(h.state().file_dialogs.pending(), 0);
    assert_eq!(h.state().session.remembered_mesh_path(), Some(far_text.as_str()));
    assert!(std::fs::read_to_string(&other).unwrap().contains("tri.obj"), "cached on this PC");
    assert!(!h.state().session.modified);
    open(&mut h, &project);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "found from the cache from then on");

    // A cancelled dialog isn't asked again in this run.
    let copy = dir.join("project").join(format!("copy.{ext}")).display().to_string();
    std::fs::copy(&project, &copy).unwrap();
    answer_with(&mut h, &asked, None);
    open(&mut h, &copy);
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert!(h.state().session.remembered_mesh_path().is_none());
    open(&mut h, &copy);
    assert_eq!(asked.load(Ordering::SeqCst), 2, "not asked again after a cancel");

    // The control channel is an agent: it opens the project with a fresh cache and nothing is asked; it can't
    // locate the file either.
    set_link_cache_file(Some(dir.join("agent.json")));
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "command.run", &json!({"id": "file.open", "params": {"path": project}}));
    h.run_steps(3);
    assert_eq!(h.state().session.path.as_deref(), Some(project.as_str()), "the control channel opened it");
    assert!(h.state().session.remembered_mesh_path().is_none(), "missing on this PC");
    assert_eq!(asked.load(Ordering::SeqCst), 2, "no dialog for an agent");
    assert_eq!(h.state().file_dialogs.pending(), 0);
    texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "command.run", &json!({"id": "file.locateMesh", "params": {"path": far_text}}));
    assert!(h.state().session.remembered_mesh_path().is_none(), "an agent can't locate it");
    assert!(!dir.join("agent.json").exists(), "nothing was cached for the agent");
    set_link_cache_file(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A double-click (the app started with the project's path) is a person opening it: the app's first frame asks
/// for the missing mesh file once, and the answer is cached.
#[test]
fn the_app_started_with_a_project_asks_once_for_its_missing_mesh_file() {
    let _one = one_at_a_time();
    let dir = std::path::absolute(std::env::temp_dir().join(format!("fh-texture-launch-{}", std::process::id()))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("models")).unwrap();
    std::fs::create_dir_all(dir.join("project")).unwrap();
    let far = dir.join("models").join("tri.obj");
    std::fs::write(&far, OBJ).unwrap();
    let far_text = far.display().to_string();
    let project = dir.join("project").join(format!("launched.{}", texturecraft_engine::core::PROJECT_EXT)).display().to_string();
    set_link_cache_file(Some(dir.join("author.json")));
    let mut author = Session::new_project("t", texturecraft_engine::geom::primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut author, "file.new", &json!({"mesh": far_text, "resolution": 128})).unwrap();
    execute(&mut author, "file.saveAs", &json!({"path": project})).unwrap();

    // Another PC, as main.rs starts the app with a path: the engine opens it, then the app holds it.
    let other = dir.join("other.json");
    set_link_cache_file(Some(other.clone()));
    let session = texturecraft_engine::file_cmds::open_path(&project).unwrap();
    assert!(session.remembered_mesh_path().is_none(), "the open itself never asks");
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).build_eframe(|cc| TextureCraftApp::new(cc, session));
    let asked = Arc::new(AtomicUsize::new(0));
    answer_with(&mut h, &asked, Some(far.clone()));
    texturecraft_ui_egui::freehold_locate::ask_at_launch(&project);
    h.run_steps(4);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "asked once on the first frames");
    assert_eq!(h.state().session.remembered_mesh_path(), Some(far_text.as_str()));
    assert!(std::fs::read_to_string(&other).unwrap().contains("tri.obj"), "cached on this PC");
    h.run_steps(4);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "only once");
    set_link_cache_file(None);
    let _ = std::fs::remove_dir_all(&dir);
}
