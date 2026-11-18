//! Freehold: Texture's own file types carry Freehold's names (`.free-texture`, `.free-texture-material`,
//! `.free-texture-brush`) and the old app's still open. A file takes the new name only when a person saves it;
//! the old file is left as it was.

use serde_json::{Value, json};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    Session::new_project("names", primitives::sphere(1.0, 24, 12), "builtin:sphere", None, 128).unwrap()
}

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("freehold-texture-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn path_of(v: &Value) -> String {
    v["path"].as_str().unwrap().to_string()
}

#[test]
fn the_extensions_are_freeholds_and_the_old_ones_are_known() {
    assert_eq!(texturecraft_engine::core::PROJECT_EXT, "free-texture");
    assert_eq!(texturecraft_engine::material_lib::SMART_MATERIAL_EXT, "free-texture-material");
    assert_eq!(texturecraft_engine::brush_preset_cmds::BRUSH_EXT, "free-texture-brush");
    for ext in ["free-texture", "FREE-TEXTURE", "tcraft", "TCraft"] {
        assert!(texturecraft_engine::core::is_project_ext(ext), "{ext}");
    }
    for ext in ["", "zip", "glb", "tcmat"] {
        assert!(!texturecraft_engine::core::is_project_ext(ext), "{ext}");
    }
}

#[test]
fn a_new_project_is_saved_under_the_new_extension() {
    let d = dir("new");
    let mut s = session();
    let saved = path_of(&execute(&mut s, "file.saveAs", &json!({"path": d.join("plain").to_str().unwrap()})).unwrap());
    assert!(saved.ends_with("plain.free-texture"), "{saved}");
    assert!(std::path::Path::new(&saved).is_file());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_old_project_opens_and_saving_it_again_writes_the_new_name_beside_it() {
    let d = dir("old");
    let old = d.join("Old Project.tcraft");
    // A project under the old app's extension (the format itself hasn't changed). A typed old name is kept.
    let mut s = session();
    let written = path_of(&execute(&mut s, "file.saveAs", &json!({"path": old.to_str().unwrap()})).unwrap());
    assert_eq!(std::path::Path::new(&written), old.as_path());
    let before = std::fs::read(&old).unwrap();

    // It opens as a project, not as a mesh.
    let mut s = session();
    execute(&mut s, "file.open", &json!({"path": old.to_str().unwrap()})).unwrap();
    assert_eq!(s.path.as_deref(), old.to_str());
    execute(&mut s, "layer.add.fill", &json!({"color": "#336699"})).unwrap();

    // Save (no name given) writes the new name beside it and leaves the old file as it was.
    let saved = path_of(&execute(&mut s, "file.save", &json!({})).unwrap());
    let new = d.join("Old Project.free-texture");
    assert_eq!(std::path::Path::new(&saved), new.as_path());
    assert!(new.is_file());
    assert_eq!(std::fs::read(&old).unwrap(), before, "the old file is untouched");
    assert_eq!(s.path.as_deref(), new.to_str(), "the project now lives under the new name");

    // And the new file opens too.
    let mut s = session();
    execute(&mut s, "file.open", &json!({"path": new.to_str().unwrap()})).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn smart_materials_and_brush_presets_save_new_and_load_old() {
    let d = dir("lib");
    let mut s = session();
    execute(&mut s, "layer.add.fill", &json!({"color": "#aa5500"})).unwrap();
    let mat = path_of(&execute(&mut s, "material.save", &json!({"path": d.join("Rust").to_str().unwrap()})).unwrap());
    assert!(mat.ends_with("Rust.free-texture-material"), "{mat}");
    // A smart material the old app saved (same bytes, old extension) still loads.
    let old_mat = d.join("Rust.tcmat");
    std::fs::copy(&mat, &old_mat).unwrap();
    execute(&mut s, "material.load", &json!({"path": old_mat.to_str().unwrap()})).unwrap();
    // A name typed with the old app's extension is kept (the file is the same format).
    let typed = path_of(&execute(&mut s, "material.save", &json!({"path": d.join("Typed.tcmat").to_str().unwrap()})).unwrap());
    assert!(typed.ends_with("Typed.tcmat"), "{typed}");

    let brush = d.join("Mine.free-texture-brush");
    execute(&mut s, "brush.preset.save", &json!({"path": brush.to_str().unwrap()})).unwrap();
    let old_brush = d.join("Mine.tcbrush");
    std::fs::copy(&brush, &old_brush).unwrap();
    execute(&mut s, "brush.preset.load", &json!({"path": old_brush.to_str().unwrap()})).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_shelves_list_the_old_apps_smart_materials_and_brush_presets() {
    use std::ffi::OsStr;
    use texturecraft_engine::freehold::{is_brush_ext, is_smart_material_ext};
    assert!(is_smart_material_ext(OsStr::new("free-texture-material")));
    assert!(is_smart_material_ext(OsStr::new("tcmat")), "the old app's smart materials are listed");
    assert!(!is_smart_material_ext(OsStr::new("tcbrush")));
    assert!(is_brush_ext(OsStr::new("free-texture-brush")));
    assert!(is_brush_ext(OsStr::new("tcbrush")), "the old app's brush presets are listed");
    assert!(!is_brush_ext(OsStr::new("tcmat")));
}