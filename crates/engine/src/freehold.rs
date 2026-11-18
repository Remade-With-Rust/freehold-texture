//! Freehold (FH-21): a linked material keeps a Freehold Material graph (a `.mcraft` package) inside
//! the project, and cooking it runs that graph in another program, Freehold Material's command line.
//! Freehold Texture can't prove that program has no file, network or process access, or that a runaway
//! graph stops, so cooking stays off until a person turns it on. One switch for the process:
//!
//! * the desktop app sets it from the choice in a linked material's panel
//!   (`material-link-allowed.txt` beside the settings, only the word `on`, written only by that
//!   check box);
//! * the command line turns it on only for `run` and `batch`, and only with `--material-link`.
//!
//! Commands from an agent channel (MCP, the JSON-lines `serve` loop, the app's control channel)
//! never start it, even when it is on. The program is `freehold-material-cli` next to this program,
//! or the one `MATERIALCRAFT_CLI` names (Open in Freehold Material: `freehold-material`, or
//! `MATERIALCRAFT`); never a program found on `PATH`. It gets no control token, and a cook that
//! runs past [`cook_timeout`] is stopped.
//!
//! The library starts with the switch on, so upstream's own link tests run unchanged; both
//! programs call [`start_with_material_link_off`] first thing.
//! Written by brandkit.

use std::cell::Cell;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::{EngineError, Result};

static ON: AtomicBool = AtomicBool::new(true);
static AGENT_PROCESS: AtomicBool = AtomicBool::new(false);
static TIMEOUT_MS: AtomicU64 = AtomicU64::new(120_000);

thread_local! {
    static AGENT_HERE: Cell<bool> = const { Cell::new(false) };
}

/// Freehold Material programs started (cooks, and Open in Freehold Material), counted for tests.
pub static STARTS: AtomicUsize = AtomicUsize::new(0);

/// The control channel's token variable, which the material program never gets.
const TOKEN_VAR: &str = "TEXTURECRAFT_CONTROL_TOKEN";

/// The most of the program's error output kept for the message.
const MAX_STDERR: usize = 64 * 1024;

/// Why a linked material didn't cook.
pub const OFF: &str = "cooking linked materials is off: it runs the material's graph in Freehold Material, a separate program, so it stays off until you turn it on (the check box in the material's panel, or --material-link with the command line's run or batch)";
/// Why an agent can't cook one.
pub const NOT_FROM_AN_AGENT: &str = "linked materials cook only when a person asks: an agent channel (MCP, serve, the control channel) never starts Freehold Material";

/// Both programs call this first: no linked material cooks until a person says so.
pub fn start_with_material_link_off() {
    ON.store(false, Ordering::SeqCst);
}

/// A person's choice (the check box in a linked material's panel, or `--material-link`).
pub fn set_material_link(on: bool) {
    ON.store(on, Ordering::SeqCst);
}

pub fn material_link_on() -> bool {
    ON.load(Ordering::SeqCst)
}

/// Set by the command line for its agent channels (MCP and `serve`): the whole process.
pub fn set_agent_channel(on: bool) {
    AGENT_PROCESS.store(on, Ordering::SeqCst);
}

/// Whether the command running on this thread came from an agent channel.
pub fn agent_channel() -> bool {
    AGENT_PROCESS.load(Ordering::SeqCst) || AGENT_HERE.with(Cell::get)
}

/// Runs `f` as an agent's request on this thread (the app's control channel): nothing it does
/// starts Freehold Material.
pub fn as_agent<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            AGENT_HERE.with(|a| a.set(self.0));
        }
    }
    let _restore = Restore(AGENT_HERE.with(|a| a.replace(true)));
    f()
}

/// May Freehold Material start now?
pub fn may_start_material() -> Result<()> {
    if !material_link_on() {
        return Err(EngineError::Other(OFF.into()));
    }
    if agent_channel() {
        return Err(EngineError::Other(NOT_FROM_AN_AGENT.into()));
    }
    Ok(())
}

/// How long a cook may run before it is stopped.
pub fn cook_timeout() -> Duration {
    Duration::from_millis(TIMEOUT_MS.load(Ordering::SeqCst))
}

pub fn set_cook_timeout(d: Duration) {
    TIMEOUT_MS.store(u64::try_from(d.as_millis()).unwrap_or(u64::MAX).max(1), Ordering::SeqCst);
}

static PROGRAM: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// A setting naming the Freehold Material program to start for both cooks and Open (tests use
/// it); `None` goes back to the variable or the program next to this one.
pub fn set_material_program(path: Option<PathBuf>) {
    *PROGRAM.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = path;
}

/// A Freehold Material program: the one the setting or `env` names, else `name` next to this
/// program. Never a program found on `PATH`: an empty path, which fails to start, when this
/// program's own folder is unknown.
pub fn material_tool(name: &str, env: &str) -> PathBuf {
    if let Some(p) = PROGRAM.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
        return p;
    }
    if let Some(p) = std::env::var_os(env).filter(|p| !p.is_empty()) {
        return p.into();
    }
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(exe))).unwrap_or_default()
}

/// Runs a cook (`cmd`, Freehold Material's command line) without the control token, as
/// `Command::output` did but within [`cook_timeout`]: a cook still running then is stopped and
/// reported as failed, with what it wrote to its error output.
pub fn run_material_cli(cmd: &mut Command) -> std::io::Result<Output> {
    may_start_material().map_err(|e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e.to_string()))?;
    let mut child = cmd.env_remove(TOKEN_VAR).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    STARTS.fetch_add(1, Ordering::SeqCst);
    let stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut e) = stderr {
            let mut buf = [0u8; 8192];
            while let Ok(n) = e.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let room = MAX_STDERR.saturating_sub(kept.len());
                kept.extend_from_slice(&buf[..n.min(room)]);
            }
        }
        kept
    });
    let limit = cook_timeout();
    let started = Instant::now();
    let (status, stopped) = loop {
        if let Some(status) = child.try_wait()? {
            break (status, false);
        }
        if started.elapsed() >= limit {
            let _ = child.kill();
            break (child.wait()?, true);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stderr = reader.join().unwrap_or_default();
    if stopped {
        stderr.extend_from_slice(format!("\nthe cook ran longer than {} s, so it was stopped", limit.as_secs_f32()).as_bytes());
    }
    Ok(Output { status, stdout: Vec::new(), stderr })
}

/// Starts the Freehold Material app (`cmd`) without the control token.
pub fn spawn_material_app(cmd: &mut Command) -> std::io::Result<()> {
    cmd.env_remove(TOKEN_VAR).spawn()?;
    STARTS.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// Whether `ext` (no dot) is a smart material's in the shelves: Freehold's, or the old app's.
pub fn is_smart_material_ext(ext: &std::ffi::OsStr) -> bool {
    ext == crate::material_lib::SMART_MATERIAL_EXT || (ext == crate::material_lib::OLD_SMART_MATERIAL_EXT && texturecraft_core::reads_old("extension:tcmat"))
}

/// Whether `ext` (no dot) is a brush preset's in the shelves: Freehold's, or the old app's.
pub fn is_brush_ext(ext: &std::ffi::OsStr) -> bool {
    ext == crate::brush_preset_cmds::BRUSH_EXT || (ext == crate::brush_preset_cmds::OLD_BRUSH_EXT && texturecraft_core::reads_old("extension:tcbrush"))
}
