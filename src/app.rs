//! Application state, menus, file handling and keyboard shortcuts.

use crate::canvas::Drag;
use crate::files::{self, ANDROID};
use crate::history::History;
use crate::i18n::{self, Lang, tr};
use crate::iso::View;
use crate::model::{Diagram, Id, Kind};
use crate::{canvas, example, export, io, panels, tf, theme, titlebar};
use eframe::egui::{
    self, Button, CentralPanel, Event, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, Ui,
    Vec2, ViewportCommand,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Place(Kind),
    Link,
    Zone,
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    New,
    Open,
    Example,
    Quit,
}

pub struct Status {
    pub text: String,
    pub error: bool,
    pub at: f64,
}

pub struct App {
    pub doc: Diagram,
    history: History,
    /// `doc` as it is on disk (or as created): `dirty` is `doc != saved`.
    saved: Diagram,
    path: Option<PathBuf>,
    pub dirty: bool,
    pub tool: Tool,
    pub selection: BTreeSet<Id>,
    pub drag: Option<Drag>,
    pub link_from: Option<Id>,
    pub offset: Vec2,
    pub zoom: f32,
    pub fit_requested: bool,
    /// The cell in the middle of the canvas, for placing with the keyboard.
    pub centre_cell: [i32; 2],
    iso: bool,
    pub dark: bool,
    pub search: String,
    /// Move the keyboard to the name field of the selection.
    pub focus_name: bool,
    pub status: Option<Status>,
    pub now: f64,
    pending: Option<Pending>,
    allow_close: bool,
    last_title: String,
    /// Android: the diagrams offered by "Open".
    browser: Option<Vec<PathBuf>>,
    /// Android: where the work in progress is kept, and what is there.
    draft: Option<PathBuf>,
    drafted: (Diagram, Option<PathBuf>),
}

const PREFS_KEY: &str = "isolix-prefs";

/// Settings kept between sessions (eframe's app storage).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Prefs {
    lang: Lang,
    dark: bool,
    iso: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            lang: i18n::system_lang(),
            dark: true,
            iso: true,
        }
    }
}

const fn cmd(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}

const fn cmd_shift(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), key)
}

fn item(ui: &mut Ui, enabled: bool, text: &str, shortcut: Option<KeyboardShortcut>) -> bool {
    let mut button = Button::new(text);
    if let Some(s) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(&s));
    }
    ui.add_enabled(enabled, button).clicked()
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        open: Option<PathBuf>,
        draft: Option<PathBuf>,
    ) -> Self {
        let prefs: Prefs = cc
            .storage
            .and_then(|s| eframe::get_value(s, PREFS_KEY))
            .unwrap_or_default();
        i18n::set_lang(prefs.lang);
        theme::install(&cc.egui_ctx, prefs.dark);
        let mut app = Self {
            doc: Diagram::default(),
            history: History::new(&Diagram::default()),
            saved: Diagram::default(),
            path: None,
            dirty: false,
            tool: Tool::Select,
            selection: BTreeSet::new(),
            drag: None,
            link_from: None,
            offset: Vec2::ZERO,
            zoom: 1.0,
            fit_requested: true,
            centre_cell: [0, 0],
            iso: prefs.iso,
            dark: prefs.dark,
            search: String::new(),
            focus_name: false,
            status: None,
            now: 0.0,
            pending: None,
            allow_close: false,
            last_title: String::new(),
            browser: None,
            draft,
            drafted: Default::default(),
        };
        if let Some(path) = open {
            app.open_path(path);
        } else if let Some((doc, path)) = app.draft.as_deref().and_then(io::load_draft) {
            // Unsaved only where it differs from its file (or from nothing, without one).
            let saved = path.as_deref().and_then(|p| io::load(p).ok());
            app.replace(saved.unwrap_or_default(), path.clone());
            app.drafted = (doc.clone(), path);
            app.history.reset(&doc);
            app.doc = doc;
        }
        app
    }

    pub fn view(&self) -> View {
        View { iso: self.iso }
    }

    pub fn file_name(&self) -> String {
        match &self.path {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => tr("Sans titre", "Untitled").to_owned(),
        }
    }

    pub fn set_status(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status {
            text: text.into(),
            error,
            at: self.now,
        });
    }

    // ── Editing ────────────────────────────────────────────────────────────

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.link_from = None;
        self.drag = None;
    }

    /// Selects an element just drawn and goes back to the selection tool.
    pub fn select_new(&mut self, id: Id) {
        self.selection = [id].into();
        self.set_tool(Tool::Select);
        self.focus_name = true;
    }

    pub fn place(&mut self, kind: Kind, cell: [i32; 2]) {
        match self.doc.add_node(kind, cell) {
            Some(id) => self.selection = [id].into(),
            None => self.set_status(
                tr("Cette case est déjà occupée.", "That cell is taken."),
                true,
            ),
        }
    }

    pub fn connect(&mut self, from: Id, to: Id) {
        match self.doc.connect(from, to) {
            Some(id) => self.selection = [id].into(),
            None => self.set_status(
                tr(
                    "Reliez deux blocs différents qui ne le sont pas déjà.",
                    "Link two different blocks that are not linked yet.",
                ),
                true,
            ),
        }
    }

    pub fn delete_selection(&mut self) {
        self.doc.remove(&self.selection);
        self.selection.clear();
    }

    pub fn duplicate(&mut self) {
        let copy = self.doc.subset(&self.selection);
        self.selection = self.doc.paste(&copy);
    }

    pub fn undo_redo(&mut self, undo: bool) {
        let step = if undo {
            self.history.undo(&self.doc)
        } else {
            self.history.redo(&self.doc)
        };
        if let Some(doc) = step {
            self.doc = doc;
            let ids = self.doc.all_ids();
            self.selection.retain(|id| ids.contains(id));
            self.link_from = None;
            self.drag = None;
        }
    }

    /// Selects the element after (or before) the current one, for keyboard users.
    fn cycle(&mut self, forward: bool) {
        let ids: Vec<Id> = self.doc.all_ids().into_iter().collect();
        if ids.is_empty() {
            return;
        }
        let at = self
            .selection
            .first()
            .and_then(|id| ids.iter().position(|i| i == id));
        let next = match at {
            Some(i) if forward => (i + 1) % ids.len(),
            Some(i) => (i + ids.len() - 1) % ids.len(),
            None => 0,
        };
        self.selection = [ids[next]].into();
    }

    /// Moves the selection by one cell in a screen direction.
    fn nudge(&mut self, dx: i32, dy: i32) {
        // In the isometric view the grid axes are the diagonals: right is +x, down is +y.
        if !self.selection.is_empty() && !self.doc.shift(&self.selection, [dx, dy]) {
            self.set_status(
                tr("Cette case est déjà occupée.", "That cell is taken."),
                true,
            );
        }
    }

    // ── Files ──────────────────────────────────────────────────────────────

    fn replace(&mut self, doc: Diagram, path: Option<PathBuf>) {
        self.history.reset(&doc);
        self.saved = doc.clone();
        self.doc = doc;
        self.path = path;
        self.dirty = false;
        self.selection.clear();
        self.set_tool(Tool::Select);
        self.fit_requested = true;
    }

    fn request(&mut self, action: Pending, ctx: &egui::Context) {
        if self.dirty {
            self.pending = Some(action);
        } else {
            self.perform(action, ctx);
        }
    }

    fn perform(&mut self, action: Pending, ctx: &egui::Context) {
        match action {
            Pending::New => self.replace(Diagram::default(), None),
            Pending::Open if ANDROID => self.browser = Some(files::saved(io::EXTENSION)),
            Pending::Open => {
                if let Some(path) = files::pick(filter_name(), io::EXTENSION) {
                    self.open_path(path);
                }
            }
            Pending::Example => self.replace(example::build(), None),
            Pending::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match io::load(&path) {
            Ok(doc) => {
                self.replace(doc, Some(path));
                let name = self.file_name();
                self.set_status(tf!("Ouvert : {name}", "Opened {name}"), false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    /// Returns true when the diagram ended up on disk.
    fn save(&mut self) -> bool {
        match self.path.clone() {
            Some(path) => self.save_to(path),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) -> bool {
        let name = self.name_as(io::EXTENSION);
        files::save_as(&name, filter_name(), io::EXTENSION).is_some_and(|path| self.save_to(path))
    }

    fn save_to(&mut self, path: PathBuf) -> bool {
        match io::write(&path, io::to_string(&self.doc).as_bytes()) {
            Ok(()) => {
                self.path = Some(path);
                self.saved = self.doc.clone();
                self.dirty = false;
                let name = self.file_name();
                self.set_status(tf!("Enregistré : {name}", "Saved {name}"), false);
                true
            }
            Err(e) => {
                self.set_status(e, true);
                false
            }
        }
    }

    fn name_as(&self, extension: &str) -> String {
        let name = self.file_name();
        let stem = name
            .strip_suffix(&format!(".{}", io::EXTENSION))
            .unwrap_or(&name);
        format!("{stem}.{extension}")
    }

    fn export(&mut self, extension: &str) {
        let name = self.name_as(extension);
        let Some(path) = files::save_as(&name, &extension.to_uppercase(), extension) else {
            return;
        };
        let bytes = if extension == "svg" {
            export::svg(&self.doc, self.view(), self.dark).map(String::into_bytes)
        } else {
            export::png(&self.doc, self.view(), self.dark)
        };
        match bytes.and_then(|b| io::write(&path, &b)) {
            Ok(()) => {
                let p = path.display();
                self.set_status(tf!("Exporté : {p}", "Exported {p}"), false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    fn copy_image(&mut self, ctx: &egui::Context) {
        match export::image(&self.doc, self.view(), self.dark) {
            Ok(image) => {
                ctx.copy_image(image);
                self.set_status(tr("Image copiée.", "Image copied."), false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    // ── Keyboard ───────────────────────────────────────────────────────────

    fn clipboard(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                Event::Copy | Event::Cut if !self.selection.is_empty() => {
                    ctx.copy_text(io::to_string(&self.doc.subset(&self.selection)));
                    if matches!(event, Event::Cut) {
                        self.delete_selection();
                    }
                }
                Event::Paste(text) if io::looks_like_diagram(&text) => match io::from_str(&text) {
                    Ok(other) => self.selection = self.doc.paste(&other),
                    Err(e) => self.set_status(e, true),
                },
                _ => {}
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let used = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));
        if used(cmd_shift(Key::S)) {
            self.save_as();
        } else if used(cmd(Key::S)) {
            self.save();
        }
        if used(cmd(Key::O)) {
            self.request(Pending::Open, ctx);
        }
        if used(cmd(Key::N)) {
            self.request(Pending::New, ctx);
        }
        if used(cmd(Key::E)) {
            self.export("png");
        }
        // Plain Ctrl+C copies the selected elements; with Shift, the picture.
        if used(cmd_shift(Key::C)) {
            self.copy_image(ctx);
        }
        // Text fields keep their own undo, copy and arrow keys.
        if typing {
            return;
        }
        if used(cmd_shift(Key::Z)) || used(cmd(Key::Y)) {
            self.undo_redo(false);
        } else if used(cmd(Key::Z)) {
            self.undo_redo(true);
        }
        if used(cmd(Key::A)) {
            self.selection = self.doc.all_ids();
        }
        if used(cmd(Key::D)) {
            self.duplicate();
        }
        self.clipboard(ctx);

        let pressed = |k| ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none());
        if pressed(Key::Escape) {
            if self.tool == Tool::Select {
                self.selection.clear();
            }
            self.set_tool(Tool::Select);
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.delete_selection();
        }
        if pressed(Key::V) {
            self.set_tool(Tool::Select);
        }
        if pressed(Key::L) {
            // With two blocks selected, link them at once.
            let nodes: Vec<Id> = self
                .selection
                .iter()
                .copied()
                .filter(|&id| self.doc.node(id).is_some())
                .collect();
            match nodes[..] {
                [a, b] => self.connect(a, b),
                _ => self.set_tool(Tool::Link),
            }
        }
        if pressed(Key::Z) {
            self.set_tool(Tool::Zone);
        }
        if pressed(Key::T) {
            self.set_tool(Tool::Text);
        }
        if pressed(Key::F) {
            self.fit_requested = true;
        }
        if pressed(Key::I) {
            self.iso = !self.iso;
            self.fit_requested = true;
        }
        if pressed(Key::Enter) && ctx.memory(|m| m.focused().is_none()) {
            if let Tool::Place(kind) = self.tool {
                self.place(kind, self.doc.free_near(self.centre_cell));
            } else {
                self.focus_name = true;
            }
        }
        if pressed(Key::PageDown) {
            self.cycle(true);
        }
        if pressed(Key::PageUp) {
            self.cycle(false);
        }
        for (key, dx, dy) in [
            (Key::ArrowLeft, -1, 0),
            (Key::ArrowRight, 1, 0),
            (Key::ArrowUp, 0, -1),
            (Key::ArrowDown, 0, 1),
        ] {
            if pressed(key) && ctx.memory(|m| m.focused().is_none()) {
                self.nudge(dx, dy);
            }
        }
    }

    // ── Menus and dialogs ──────────────────────────────────────────────────

    /// The File / Edit / View / Help menus (laid out by the title bar).
    pub fn menus(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.menu_button(tr("Fichier", "File"), |ui| {
            if item(ui, true, tr("Nouveau", "New"), Some(cmd(Key::N))) {
                self.request(Pending::New, &ctx);
            }
            if item(ui, true, tr("Ouvrir…", "Open…"), Some(cmd(Key::O))) {
                self.request(Pending::Open, &ctx);
            }
            if item(ui, true, tr("Ouvrir l'exemple", "Open the example"), None) {
                self.request(Pending::Example, &ctx);
            }
            ui.separator();
            if item(ui, true, tr("Enregistrer", "Save"), Some(cmd(Key::S))) {
                self.save();
            }
            let save_as = tr("Enregistrer sous…", "Save as…");
            if item(ui, true, save_as, Some(cmd_shift(Key::S))) {
                self.save_as();
            }
            ui.separator();
            let copy = tr("Copier l'image", "Copy image");
            // egui has no image clipboard on Android.
            if !ANDROID && item(ui, true, copy, Some(cmd_shift(Key::C))) {
                self.copy_image(&ctx);
            }
            let png = tr("Exporter en PNG…", "Export as PNG…");
            if item(ui, true, png, Some(cmd(Key::E))) {
                self.export("png");
            }
            if item(ui, true, tr("Exporter en SVG…", "Export as SVG…"), None) {
                self.export("svg");
            }
            if !ANDROID && item(ui, true, tr("Quitter", "Quit"), None) {
                self.request(Pending::Quit, &ctx);
            }
        });
        ui.menu_button(tr("Édition", "Edit"), |ui| {
            let undo = self.history.can_undo(&self.doc);
            if item(ui, undo, tr("Annuler", "Undo"), Some(cmd(Key::Z))) {
                self.undo_redo(true);
            }
            let redo = self.history.can_redo();
            if item(ui, redo, tr("Rétablir", "Redo"), Some(cmd(Key::Y))) {
                self.undo_redo(false);
            }
            ui.separator();
            let some = !self.selection.is_empty();
            if item(ui, some, tr("Dupliquer", "Duplicate"), Some(cmd(Key::D))) {
                self.duplicate();
            }
            if item(
                ui,
                true,
                tr("Tout sélectionner", "Select all"),
                Some(cmd(Key::A)),
            ) {
                self.selection = self.doc.all_ids();
            }
            if item(ui, some, tr("Supprimer", "Delete"), None) {
                self.delete_selection();
            }
        });
        ui.menu_button(tr("Affichage", "View"), |ui| {
            if item(
                ui,
                true,
                tr("Tout afficher (F)", "Show everything (F)"),
                None,
            ) {
                self.fit_requested = true;
            }
            let mut top = !self.iso;
            if ui
                .checkbox(&mut top, tr("Vue de dessus (I)", "Top view (I)"))
                .changed()
            {
                self.iso = !top;
                self.fit_requested = true;
            }
            if ui
                .checkbox(&mut self.dark, tr("Mode sombre", "Dark mode"))
                .changed()
            {
                theme::apply(&ctx, self.dark);
            }
            ui.separator();
            ui.menu_button(tr("Langue", "Language"), |ui| {
                for lang in Lang::ALL {
                    if ui.radio(i18n::lang() == lang, lang.native_name()).clicked() {
                        i18n::set_lang(lang);
                        ui.close();
                    }
                }
            });
        });
        ui.menu_button(tr("Aide", "Help"), |ui| {
            ui.label(theme::muted(tr(
                "isolix — schémas isométriques",
                "isolix — isometric diagrams",
            )));
            ui.label(theme::muted(format!(
                "Version {}",
                env!("CARGO_PKG_VERSION")
            )));
            ui.label(theme::muted(tr(
                "Un projet Helix. Logiciel libre sous licence GNU GPL v3.",
                "A Helix project. Free software under the GNU GPL v3.",
            )));
            ui.hyperlink_to(
                tr("Code source", "Source code"),
                env!("CARGO_PKG_REPOSITORY"),
            );
        });
    }

    fn browser_modal(&mut self, ctx: &egui::Context) {
        let Some(list) = &self.browser else { return };
        let mut chosen = None;
        let modal = egui::Modal::new(egui::Id::unique("isolix-open")).show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.label(theme::title(tr("Ouvrir", "Open")));
            if list.is_empty() {
                ui.label(theme::muted(tr(
                    "Aucun schéma dans Download/isolix.",
                    "No diagram in Download/isolix.",
                )));
            }
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    for path in list {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if ui.button(name).clicked() {
                            chosen = Some(path.clone());
                        }
                    }
                });
            ui.add_space(8.0);
            theme::ghost_button(ui, tr("Annuler", "Cancel")).clicked()
        });
        let closed = modal.inner || modal.should_close();
        if let Some(path) = chosen {
            self.browser = None;
            self.open_path(path);
        } else if closed {
            self.browser = None;
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo(&self.doc)
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    fn pending_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending else { return };
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("isolix-unsaved")).show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.label(theme::title(tr(
                "Enregistrer les modifications ?",
                "Save changes?",
            )));
            ui.add_space(4.0);
            let name = self.file_name();
            ui.label(theme::muted(tf!(
                "{name} contient des modifications non enregistrées. Elles seront perdues si \
                 vous ne les enregistrez pas.",
                "{name} has unsaved changes. They will be lost if you don't save them."
            )));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if theme::primary_button(ui, tr("Enregistrer", "Save")).clicked() {
                    choice = Some(true);
                }
                let discard = Button::new(tr("Ne pas enregistrer", "Don't save"))
                    .min_size(egui::vec2(0.0, 36.0));
                if ui.add(discard).clicked() {
                    choice = Some(false);
                }
                if theme::ghost_button(ui, tr("Annuler", "Cancel")).clicked()
                    || ui.input(|i| i.key_pressed(Key::Escape))
                {
                    self.pending = None;
                }
            });
        });
        match choice {
            Some(true) => {
                self.pending = None;
                if self.save() {
                    self.perform(action, ctx);
                }
            }
            Some(false) => {
                self.pending = None;
                self.dirty = false;
                self.perform(action, ctx);
            }
            None => {}
        }
    }
}

fn filter_name() -> &'static str {
    tr("Schéma isolix", "isolix diagram")
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let prefs = Prefs {
            lang: i18n::lang(),
            dark: self.dark,
            iso: self.iso,
        };
        eframe::set_value(storage, PREFS_KEY, &prefs);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
        self.shortcuts(&ctx);
        let title = format!(
            "{}{} — isolix",
            self.file_name(),
            if self.dirty { " •" } else { "" }
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }

        let window = ui.max_rect();
        let side = || {
            Frame::new()
                .fill(theme::pal().panel)
                .inner_margin(Margin::same(12))
        };
        // No panel separators: egui draws them in an unpainted gap, black in light mode.
        Panel::top("titlebar")
            .show_separator_line(false)
            .exact_size(titlebar::HEIGHT)
            .frame(Frame::new().fill(theme::pal().panel))
            .show(ui, |ui| titlebar::show(self, ui));
        Panel::left("library")
            .show_separator_line(false)
            .resizable(false)
            .exact_size(208.0)
            .frame(side())
            .show(ui, |ui| panels::library(self, ui));
        // A narrow screen (tablet held upright) shows the properties only when they matter.
        if window.width() >= 900.0 || !self.selection.is_empty() {
            Panel::right("properties")
                .show_separator_line(false)
                .resizable(false)
                .exact_size(236.0)
                .frame(side())
                .show(ui, |ui| panels::properties(self, ui));
        }
        CentralPanel::no_frame().show(ui, |ui| canvas::show(self, ui));
        titlebar::resize_edges(ui, window);
        self.pending_modal(&ctx);
        self.browser_modal(&ctx);

        if let Some(draft) = &self.draft
            && (self.doc != self.drafted.0 || self.path != self.drafted.1)
            && !ctx.input(|i| i.pointer.any_down())
        {
            match io::write_draft(draft, &self.doc, self.path.as_deref()) {
                Ok(()) => self.drafted = (self.doc.clone(), self.path.clone()),
                Err(e) => self.set_status(e, true),
            }
        }

        // One undo step per settled edit: not in the middle of a drag or of typing.
        let settled = !ctx.input(|i| i.pointer.any_down()) && !ctx.egui_wants_keyboard_input();
        if settled {
            self.history.commit(&self.doc);
        }
        self.dirty = self.doc != self.saved;
    }
}
