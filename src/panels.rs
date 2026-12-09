//! The block library (left) and the properties of the selection (right).

use crate::app::{App, Tool};
use crate::canvas;
use crate::i18n::tr;
use crate::iso::View;
use crate::model::{Arrows, Id, Kind, LIMIT, Tint};
use crate::scene::Builder;
use crate::tf;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Button, CornerRadius, DragValue, FontId, Response, Role, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, vec2,
};

pub fn library(app: &mut App, ui: &mut Ui) {
    ui.label(theme::eyebrow(tr("Outils", "Tools")));
    for (tool, key, name) in [
        (Tool::Select, "V", tr("Sélection", "Select")),
        (Tool::Link, "L", tr("Lien", "Link")),
        (Tool::Zone, "Z", "Zone"),
        (Tool::Text, "T", tr("Texte au sol", "Floor text")),
    ] {
        let button = Button::selectable(app.tool == tool, name)
            .shortcut_text(key)
            .min_size(vec2(ui.available_width(), 28.0));
        if ui.add(button).clicked() {
            app.set_tool(tool);
        }
    }
    ui.add_space(8.0);
    ui.label(theme::eyebrow(tr("Blocs", "Blocks")));
    ui.add(
        TextEdit::singleline(&mut app.search)
            .hint_text(tr("Rechercher…", "Search…"))
            .desired_width(f32::INFINITY),
    );
    let query = app.search.to_lowercase();
    ScrollArea::vertical().show(ui, |ui| {
        for kind in Kind::ALL {
            if kind.name().to_lowercase().contains(&query) && block_row(ui, app, kind).clicked() {
                app.set_tool(Tool::Place(kind));
            }
        }
    });
}

fn block_row(ui: &mut Ui, app: &App, kind: Kind) -> Response {
    let c = pal();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, kind.name()));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let selected = app.tool == Tool::Place(kind);
    let fill = if selected {
        Some(c.selected)
    } else if resp.hovered() {
        Some(c.fill_hover)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(2.0, c.ring),
            StrokeKind::Inside,
        );
    }
    // A miniature of the block itself.
    let view = View { iso: true };
    let mut preview = Builder::new(view);
    preview.origin = [-0.5, -0.5];
    crate::shapes::draw(&mut preview, kind, theme::tint(kind.default_tint()));
    let centre = rect.left_center() + vec2(24.0, 8.0);
    canvas::paint(ui.painter(), &preview.items, centre, 0.55);
    ui.painter().text(
        rect.left_center() + vec2(52.0, 0.0),
        Align2::LEFT_CENTER,
        kind.name(),
        FontId::new(13.0, theme::medium()),
        c.text,
    );
    resp
}

fn swatches(ui: &mut Ui, current: Option<Tint>) -> Option<Tint> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for tint in Tint::ALL {
            let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
            let on = current == Some(tint);
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, tint.name()));
            ui.painter()
                .rect_filled(rect.shrink(3.0), CornerRadius::same(6), theme::tint(tint));
            if on || resp.has_focus() {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(2.0, pal().ring),
                    StrokeKind::Inside,
                );
            }
            if resp.on_hover_text(tint.name()).clicked() {
                picked = Some(tint);
            }
        }
    });
    picked
}

fn name_field(ui: &mut Ui, focus: &mut bool, label: &str, value: &mut String) {
    let title = ui.label(theme::eyebrow(label));
    let field = ui
        .add(
            TextEdit::singleline(value)
                .char_limit(80)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(title.id);
    if std::mem::take(focus) {
        field.request_focus();
    }
}

pub fn properties(app: &mut App, ui: &mut Ui) {
    let single = (app.selection.len() == 1)
        .then(|| app.selection.first().copied())
        .flatten();
    match single {
        Some(id) => one(app, ui, id),
        None if app.selection.is_empty() => nothing(app, ui),
        None => several(app, ui),
    }
    if !app.selection.is_empty() {
        ui.add_space(12.0);
        ui.separator();
        if ui.button(tr("Dupliquer", "Duplicate")).clicked() {
            app.duplicate();
        }
        if ui.button(tr("Supprimer", "Delete")).clicked() {
            app.delete_selection();
        }
    }
}

fn one(app: &mut App, ui: &mut Ui, id: Id) {
    let mut focus = std::mem::take(&mut app.focus_name);
    let mut refused = false;
    if let Some(i) = app.doc.nodes.iter().position(|n| n.id == id) {
        let mut node = app.doc.nodes[i].clone();
        ui.label(theme::title(node.kind.name()));
        name_field(ui, &mut focus, tr("Nom", "Name"), &mut node.label);
        ui.label(theme::eyebrow(tr("Type", "Type")));
        egui::ComboBox::from_id_salt("kind")
            .selected_text(node.kind.name())
            .show_ui(ui, |ui| {
                for kind in Kind::ALL {
                    ui.selectable_value(&mut node.kind, kind, kind.name());
                }
            });
        ui.label(theme::eyebrow(tr("Taille", "Size")));
        ui.horizontal(|ui| {
            for size in 1..=3 {
                if ui
                    .selectable_label(node.size == size, format!("{size} × {size}"))
                    .clicked()
                {
                    let mut others = app.doc.clone();
                    others.remove(&[id].into());
                    if others.is_free(node.cell, size) {
                        node.size = size;
                    } else {
                        refused = true;
                    }
                }
            }
        });
        ui.label(theme::eyebrow(tr("Couleur", "Colour")));
        if let Some(tint) = swatches(ui, Some(node.tint)) {
            node.tint = tint;
        }
        app.doc.nodes[i] = node;
    } else if let Some(link) = app.doc.links.iter_mut().find(|l| l.id == id) {
        ui.label(theme::title(tr("Lien", "Link")));
        name_field(ui, &mut focus, tr("Libellé", "Label"), &mut link.label);
        ui.checkbox(&mut link.dashed, tr("Pointillé", "Dashed"));
        ui.label(theme::eyebrow(tr("Flèches", "Arrows")));
        for (arrows, name) in [
            (Arrows::None, tr("Aucune", "None")),
            (Arrows::End, tr("À l'arrivée", "At the end")),
            (Arrows::Both, tr("Des deux côtés", "Both ends")),
        ] {
            ui.radio_value(&mut link.arrows, arrows, name);
        }
        ui.checkbox(&mut link.flip, tr("Autre chemin", "Other route"));
        if ui.button(tr("Inverser le sens", "Reverse")).clicked() {
            std::mem::swap(&mut link.from, &mut link.to);
            link.flip = !link.flip;
        }
    } else if let Some(zone) = app.doc.zones.iter_mut().find(|z| z.id == id) {
        ui.label(theme::title("Zone"));
        name_field(ui, &mut focus, tr("Nom", "Name"), &mut zone.label);
        ui.label(theme::eyebrow(tr("Dimensions (cases)", "Size (cells)")));
        ui.horizontal(|ui| {
            for side in &mut zone.size {
                ui.add(DragValue::new(side).range(1..=2 * LIMIT + 1).speed(0.1));
            }
        });
        ui.label(theme::eyebrow(tr("Couleur", "Colour")));
        if let Some(tint) = swatches(ui, Some(zone.tint)) {
            zone.tint = tint;
        }
    } else if let Some(text) = app.doc.texts.iter_mut().find(|t| t.id == id) {
        ui.label(theme::title(tr("Texte au sol", "Floor text")));
        name_field(ui, &mut focus, tr("Texte", "Text"), &mut text.text);
        ui.label(theme::eyebrow(tr("Taille", "Size")));
        ui.horizontal(|ui| {
            for (size, name) in [(1, "S"), (2, "M"), (3, "L")] {
                ui.selectable_value(&mut text.size, size, name);
            }
        });
        ui.checkbox(&mut text.turned, tr("Autre axe", "Other axis"));
    }
    if refused {
        app.set_status(
            tr("Pas assez de place autour.", "Not enough room around it."),
            true,
        );
    }
}

fn several(app: &mut App, ui: &mut Ui) {
    let n = app.selection.len();
    ui.label(theme::title(tf!("{n} éléments", "{n} elements")));
    ui.label(theme::eyebrow(tr("Couleur", "Colour")));
    if let Some(tint) = swatches(ui, None) {
        for node in &mut app.doc.nodes {
            if app.selection.contains(&node.id) {
                node.tint = tint;
            }
        }
        for zone in &mut app.doc.zones {
            if app.selection.contains(&zone.id) {
                zone.tint = tint;
            }
        }
    }
}

fn nothing(app: &App, ui: &mut Ui) {
    ui.label(theme::title(tr("Schéma", "Diagram")));
    let (n, l, z) = (
        app.doc.nodes.len(),
        app.doc.links.len(),
        app.doc.zones.len(),
    );
    ui.label(theme::muted(tf!(
        "Blocs : {n} · liens : {l} · zones : {z}",
        "Blocks: {n} · links: {l} · zones: {z}"
    )));
    ui.add_space(8.0);
    let touch = [
        tr("Pincer : zoomer", "Pinch: zoom"),
        tr(
            "Glisser le fond : déplacer la vue",
            "Drag the background: pan",
        ),
        tr("Glisser un bloc : le déplacer", "Drag a block: move it"),
    ];
    let desktop = [
        tr("Molette : zoomer", "Scroll: zoom"),
        tr("Clic droit glissé : déplacer la vue", "Right drag: pan"),
        tr(
            "Clics successifs au même endroit : sélectionner tour à tour les liens superposés",
            "Click the same spot again to cycle through overlapping links",
        ),
        tr(
            "Flèches : déplacer la sélection",
            "Arrows: move the selection",
        ),
        tr("Page ↑ ↓ : élément suivant", "Page ↑ ↓: next element"),
        tr("F : tout afficher", "F: show everything"),
        tr("I : isométrique / dessus", "I: isometric / top"),
    ];
    let tips: &[&str] = if cfg!(target_os = "android") {
        &touch
    } else {
        &desktop
    };
    for tip in tips {
        ui.label(theme::muted(*tip));
    }
}

