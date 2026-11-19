//! Freehold: over an agent channel (MCP and `serve` run a workspace-rooted `Headless`), a project's mesh file
//! that isn't beside the project is only reported missing. Nothing asks, nothing reads the host or this PC's link
//! cache for the agent, the session holds no host path, an agent can't locate the file, and its save stores the
//! name only. Written by brandkit.

use super::*;
use texturecraft_engine::execute;
use texturecraft_engine::freehold_paths::set_link_cache_file;

const OBJ: &str = "v -1 -1 0\nv 1 -1 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nf 1/1 2/2 3/3\n";

#[test]
fn an_agent_is_told_the_mesh_file_is_missing_and_nothing_more() {
    let dir = std::path::absolute(std::env::temp_dir().join(format!("fh-texture-agent-mesh-{}", std::process::id()))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let (models, workspace) = (dir.join("models"), dir.join("workspace"));
    std::fs::create_dir_all(&models).unwrap();
    std::fs::create_dir_all(&workspace).unwrap();
    let far = models.join("tri.obj");
    std::fs::write(&far, OBJ).unwrap();
    let cache = dir.join("cache.json");
    set_link_cache_file(Some(cache.clone()));

    // A person made and saved the project on this PC: this PC's link cache knows where the mesh file is.
    let mut person = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut person, "file.new", &json!({"mesh": far.display().to_string(), "resolution": 128})).unwrap();
    let file = workspace.join(format!("p.{PROJECT_EXT}"));
    execute(&mut person, "file.saveAs", &json!({"path": file.display().to_string()})).unwrap();
    assert!(std::fs::read_to_string(&cache).unwrap().contains("tri.obj"));

    // The agent: the project opens, the mesh file is reported missing although the link cache knows it.
    let roots = AuthorizedWorkspace::new(Some(&workspace), Some(&workspace)).unwrap();
    let mut agent = Headless::new(Headless::default_session().unwrap(), Filesystem::Workspace(roots));
    let name = format!("p.{PROJECT_EXT}");
    let reply = agent.open(&name).unwrap();
    assert_eq!(reply["meshFile"], json!({"stored": "tri.obj", "found": false}));
    assert_eq!(agent.session.doc.project.mesh_path, "tri.obj", "no host path in an agent's session");
    let refused = agent.command_run("file.locateMesh", json!({"path": far.display().to_string()})).unwrap_err();
    assert!(refused.to_string().contains("disabled for automation"), "{refused}");
    agent.save(None).unwrap();
    let saved = texturecraft_engine::formats::load_project_bytes(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved.project.mesh_path, "tri.obj");

    // Beside the project in its workspace, it is found; still no host path.
    std::fs::copy(&far, workspace.join("tri.obj")).unwrap();
    let reply = agent.open(&name).unwrap();
    assert_eq!(reply["meshFile"], json!({"stored": "tri.obj", "found": true}));
    assert_eq!(agent.session.doc.project.mesh_path, "tri.obj");
    set_link_cache_file(None);
    let _ = std::fs::remove_dir_all(&dir);
}
