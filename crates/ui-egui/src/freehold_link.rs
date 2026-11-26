//! Freehold (FH-21): the person's switch for cooking linked materials (see
//! `texturecraft_engine::freehold`). It sits in a linked material's panel; the choice is kept in
//! `material-link-allowed.txt` beside the settings (only the word `on`), and only this check box
//! writes that file: not the control channel's `ui.set`, which can't reach it.
//! Written by brandkit.

use std::path::PathBuf;
use std::sync::OnceLock;

use egui::{RichText, Ui};

use crate::TextureCraftApp;
use crate::theme::Tokens;

static CHOICE_FILE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// At start: the remembered choice from `file` (none for scripted runs, which keep it off).
pub fn load_choice(file: Option<PathBuf>) {
    let on = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|t| t.trim() == "on");
    texturecraft_engine::freehold::set_material_link(on);
    let _ = CHOICE_FILE.set(file);
}

fn remember(on: bool) {
    let Some(Some(file)) = CHOICE_FILE.get() else { return };
    if on {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, "on");
    } else {
        let _ = std::fs::remove_file(file);
    }
}

/// The check box, and while it is off, why.
pub fn switch(app: &mut TextureCraftApp, ui: &mut Ui) {
    let tk = Tokens::get(ui.ctx());
    let mut on = texturecraft_engine::freehold::material_link_on();
    let tip = "Cooking runs this material's graph in Freehold Material, a separate program. It stays off until you turn it on.";
    if ui.checkbox(&mut on, "Let Freehold Material cook linked materials").on_hover_text(tip).changed() {
        texturecraft_engine::freehold::set_material_link(on);
        remember(on);
        if on {
            app.toast("Linked materials cook in Freehold Material now", false);
        }
    }
    if !on {
        ui.label(RichText::new(tip).size(10.0).color(tk.text_dim));
    }
}
