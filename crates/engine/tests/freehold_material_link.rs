//! FH-21 (Freehold Texture): a linked material's graph runs in another program (Freehold Material's
//! command line), so it cooks only once a person turns that on, never for an agent, without the
//! control token, and within a time budget. Counts what happens: programs started, and maps the
//! cook brings back, off and then on. The test binary itself stands in for Freehold Material's
//! command line (`fake_material_cli_run`), and the scenario runs in a child copy of this binary
//! whose environment holds a control token (the workspace forbids `unsafe`, so no `set_var`).
//! Written by brandkit.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId, LayerKind, Source};
use texturecraft_engine::formats::mcmat::mesh_map_png;
use texturecraft_engine::freehold;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::materials::Place;
use texturecraft_engine::{Session, execute};

const SCENARIO: &str = "FREEHOLD_TEXTURE_LINK_SCENARIO";
const TOKEN: &str = "TEXTURECRAFT_CONTROL_TOKEN";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap()
}

/// What the stand-in does when started as Freehold Material: `cook` or `sleep`.
fn mode_file() -> PathBuf {
    exe().with_file_name("freehold-texture-fake-material.mode")
}

/// What the stand-in saw: whether it was given the control token.
fn seen_file() -> PathBuf {
    exe().with_file_name("freehold-texture-fake-material.seen")
}

/// A `.mcmat` at manifest `version` (Freehold Material writes 2, MaterialCraft's older files 1, with the same
/// schema): uniform maps, one float input `wear`.
fn mcmat_v(version: u32, roughness: f32) -> Vec<u8> {
    let gray = |v: f32| mesh_map_png(4, 1, &[v; 16]).unwrap();
    let manifest = json!({
        "format": "craft-material", "version": version, "name": "Brick wall", "graph": "Brick_wall", "size": [4, 4],
        "maps": [
            {"usage": "baseColor", "file": "maps/baseColor.png", "colorSpace": "srgb"},
            {"usage": "roughness", "file": "maps/roughness.png", "colorSpace": "linear"}
        ],
        "parameters": [{"id": "wear", "label": "Wear", "default": {"t": "float", "v": 0.5}, "min": 0.0, "max": 1.0, "value": {"t": "float", "v": 0.5}}],
        "inputs": [],
        "presets": [],
        "source": "source.mcraft"
    });
    zip_of(&[
        ("material.json", manifest.to_string().into_bytes()),
        ("maps/baseColor.png", mesh_map_png(4, 3, &[0.5; 48]).unwrap()),
        ("maps/roughness.png", gray(roughness)),
        ("source.mcraft", b"package bytes".to_vec()),
    ])
}

/// A `.mcmat` as Freehold Material writes it (manifest version 2).
fn mcmat(roughness: f32) -> Vec<u8> {
    mcmat_v(2, roughness)
}

fn zip_of(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn map_name(s: &Session, id: LayerId) -> String {
    match &s.doc.project.layer(id).unwrap().kind {
        LayerKind::Fill(f) => match f.sources.get(&Channel::Roughness) {
            Some(Source::Image { name, .. }) => name.clone(),
            other => panic!("{other:?}"),
        },
        _ => panic!("not a fill"),
    }
}

/// The stand-in for Freehold Material's command line. Started as
/// `<this binary> run <package> file.exportMaterial <json>`, libtest runs this test (its name
/// holds `run`); otherwise it does nothing.
#[test]
fn fake_material_cli_run() {
    let args: Vec<String> = std::env::args().collect();
    let Some(at) = args.iter().position(|a| a == "file.exportMaterial") else { return };
    let params: Value = serde_json::from_str(&args[at + 1]).unwrap();
    let token = if std::env::var_os(TOKEN).is_some() { "present" } else { "absent" };
    std::fs::write(seen_file(), format!("token={token}")).unwrap();
    match std::fs::read_to_string(mode_file()).unwrap_or_default().trim() {
        "sleep" => std::thread::sleep(Duration::from_secs(60)),
        _ => std::fs::write(params["path"].as_str().unwrap(), mcmat(0.75)).unwrap(),
    }
}

/// Runs the scenario in a copy of this binary whose environment holds a control token.
#[test]
fn linked_materials_cook_only_once_a_person_turns_them_on() {
    let out = std::process::Command::new(exe())
        .args(["--exact", "scenario_inner", "--nocapture", "--test-threads=1"])
        .env(SCENARIO, "1")
        .env(TOKEN, "freehold-texture-test-token-0123456789")
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{text}");
    assert!(text.contains("scenario done"), "the scenario ran: {text}");
}

#[test]
fn scenario_inner() {
    if std::env::var_os(SCENARIO).is_none() {
        return;
    }
    let starts = || freehold::STARTS.load(Ordering::SeqCst);
    freehold::set_material_program(Some(exe()));
    std::fs::write(mode_file(), "cook").unwrap();
    let _ = std::fs::remove_file(seen_file());
    let mut s = Session::new_project("link", primitives::sphere(1.0, 24, 12), "builtin:sphere", None, 128).unwrap();
    s.update();
    // A version-1 material loads; the cook below brings back version 2, as Freehold Material writes it.
    let id = s.add_linked_material_bytes_at(&mcmat_v(1, 0.25), Place::Selection).unwrap();
    let first = map_name(&s, id);
    let cook = |s: &mut Session| execute(s, "material.link.cook", &json!({"layer": id.0}));
    let package = zip_of(&[("package.json", b"{}".to_vec())]);

    // How both programs start: off. Nothing starts, whichever way a cook is asked for.
    freehold::start_with_material_link_off();
    assert!(cook(&mut s).unwrap_err().to_string().contains("is off"));
    assert!(execute(&mut s, "material.link.set", &json!({"layer": id.0, "id": "wear", "value": 0.8})).is_err());
    assert!(s.add_linked_material_bytes_at(&package, Place::Selection).unwrap_err().to_string().contains("is off"), "a package dropped on the shelf doesn't cook");
    assert!(texturecraft_engine::link_cmds::open_in_materialcraft(&exe()).is_err());
    assert_eq!(starts(), 0, "nothing started while off");
    assert_eq!(map_name(&s, id), first);

    // On, from an agent channel: the app's control channel (this thread) or the command line's MCP
    // and serve (the whole process). Still nothing starts.
    freehold::set_material_link(true);
    let agent = freehold::as_agent(|| cook(&mut s));
    assert!(agent.unwrap_err().to_string().contains("agent"));
    freehold::set_agent_channel(true);
    assert!(cook(&mut s).is_err());
    freehold::set_agent_channel(false);
    assert_eq!(starts(), 0, "an agent starts nothing");

    // A person turns it on: the same layer cooks once, through the program, without the token.
    let v = cook(&mut s).unwrap();
    assert_eq!(v["cooked"], true, "{v}");
    assert_eq!(starts(), 1, "one cook, one program started");
    assert_ne!(map_name(&s, id), first, "the cook's maps replaced the first ones");
    assert_eq!(std::fs::read_to_string(seen_file()).unwrap(), "token=absent", "the program never gets the control token");

    // A cook that runs past its budget is stopped.
    std::fs::write(mode_file(), "sleep").unwrap();
    freehold::set_cook_timeout(Duration::from_millis(1500));
    let t = Instant::now();
    let e = cook(&mut s).unwrap_err().to_string();
    assert!(e.contains("longer than"), "{e}");
    assert!(t.elapsed() < Duration::from_secs(20), "stopped within its budget ({:?})", t.elapsed());
    assert_eq!(starts(), 2);
    freehold::set_cook_timeout(Duration::from_secs(120));

    // Turned off again: refused, nothing more starts.
    freehold::set_material_link(false);
    assert!(cook(&mut s).is_err());
    assert_eq!(starts(), 2);
    let _ = std::fs::remove_file(mode_file());
    let _ = std::fs::remove_file(seen_file());
    println!("scenario done");
}

/// The program is Freehold Material's, next to this one or named by the setting; never found on PATH.
#[test]
fn the_material_program_is_freeholds_and_never_comes_from_path() {
    let next_to_us = exe().with_file_name(format!("freehold-material-cli{}", std::env::consts::EXE_SUFFIX));
    if std::env::var_os("MATERIALCRAFT_CLI").is_none() {
        assert_eq!(texturecraft_engine::link_cmds::materialcraft_tool("freehold-material-cli", "MATERIALCRAFT_CLI"), next_to_us);
    }
    assert!(freehold::material_tool("freehold-material-cli", "FREEHOLD_TEXTURE_NO_SUCH_VARIABLE").is_absolute());
}

/// `material.load` reads `.mcmat` manifest versions 1 and 2 (Freehold Material writes 2) and refuses a newer one.
#[test]
fn material_load_reads_manifest_versions_1_and_2() {
    let dir = std::env::temp_dir().join(format!("fh-texture-mcmat-versions-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new_project("versions", primitives::sphere(1.0, 24, 12), "builtin:sphere", None, 128).unwrap();
    s.update();
    for version in [1, 2, 3] {
        let file = dir.join(format!("v{version}.mcmat"));
        std::fs::write(&file, mcmat_v(version, 0.5)).unwrap();
        let loaded = execute(&mut s, "material.load", &json!({"path": file.display().to_string()}));
        if version <= 2 {
            let id = LayerId(loaded.unwrap()["layer"].as_u64().unwrap());
            assert!(!map_name(&s, id).is_empty(), "version {version} loads as a linked fill");
        } else {
            assert!(loaded.unwrap_err().to_string().contains("version 3"), "a newer version is refused");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
