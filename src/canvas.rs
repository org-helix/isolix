//! The drawing surface: paints the scene and turns the mouse into edits.

use crate::app::{App, Tool};
use crate::i18n::tr;
use crate::iso::UNIT;
use crate::model::{Id, Link};
use crate::scene::{self, Builder, Font, Item, Shape};
use crate::theme::{self, pal};
use eframe::egui::{
    self, Color32, FontId, Mesh, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2,
    vec2,
};
use std::collections::BTreeSet;

const MIN_ZOOM: f32 = 0.15;
const MAX_ZOOM: f32 = 4.0;
const TOUCH: bool = cfg!(target_os = "android");

/// What the primary button is doing.
pub enum Drag {
    /// Moving the selection; the cell already applied.
    Move([i32; 2]),
    /// Panning with one finger.
    Pan,
    /// Selecting everything in a screen rectangle.
    Band(Pos2),
    /// Drawing a zone from this cell.
    Zone([i32; 2]),
}

/// Paints shapes given in page coordinates: screen = `origin` + page × `zoom`.
pub fn paint(painter: &Painter, items: &[Item], origin: Pos2, zoom: f32) {
    let at = |p: [f32; 2]| origin + vec2(p[0], p[1]) * zoom;
    // Lay out every text first: the font atlas may grow, and its size scales the UVs.
    let galleys: Vec<_> = items
        .iter()
        .map(|item| match &item.shape {
            Shape::Text {
                text,
                size,
                color,
                font,
                ..
            } => {
                let px = (size * zoom).round().clamp(1.0, 160.0);
                let family = match font {
                    Font::Text => theme::medium(),
                    Font::Display => theme::display(),
                    Font::Icon => theme::icon_font(),
                };
                let galley = painter.layout_no_wrap(text.clone(), FontId::new(px, family), *color);
                Some((galley, size * zoom / px))
            }
            _ => None,
        })
        .collect();
    let atlas = painter.fonts_mut(|f| f.font_image_size());
    let (aw, ah) = (atlas[0] as f32, atlas[1] as f32);

    for (item, galley) in items.iter().zip(galleys) {
        match &item.shape {
            Shape::Polygon { points, fill, edge } => {
                painter.add(egui::Shape::convex_polygon(
                    points.iter().map(|&p| at(p)).collect(),
                    *fill,
                    Stroke::new(0.6 * zoom, *edge),
                ));
            }
            Shape::Line {
                points,
                color,
                width,
                dashed,
            } => {
                let points: Vec<Pos2> = points.iter().map(|&p| at(p)).collect();
                let stroke = Stroke::new((width * zoom).max(0.5), *color);
                if *dashed {
                    painter.extend(egui::Shape::dashed_line(
                        &points,
                        stroke,
                        8.0 * zoom,
                        5.0 * zoom,
                    ));
                } else {
                    painter.add(egui::Shape::line(points, stroke));
                }
            }
            Shape::Text {
                at: centre,
                x_axis,
                y_axis,
                ..
            } => {
                let Some((galley, scale)) = galley else {
                    continue;
                };
                // egui only rotates text: lay it flat on the floor by moving its vertices.
                let centre = at(*centre);
                let middle = galley.rect.center().to_vec2();
                let x = vec2(x_axis[0], x_axis[1]) * scale;
                let y = vec2(y_axis[0], y_axis[1]) * scale;
                let mut mesh = Mesh::default();
                for row in &galley.rows {
                    let base = mesh.vertices.len() as u32;
                    for v in &row.visuals.mesh.vertices {
                        let local = v.pos + row.pos.to_vec2() - middle;
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos: centre + x * local.x + y * local.y,
                            uv: pos2(v.uv.x / aw, v.uv.y / ah),
                            color: v.color,
                        });
                    }
                    mesh.indices
                        .extend(row.visuals.mesh.indices.iter().map(|i| base + i));
                }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
    }
}

fn inside(polygon: &[[f32; 2]], p: [f32; 2]) -> bool {
    let n = polygon.len();
    let (mut left, mut right) = (false, false);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        left |= cross < 0.0;
        right |= cross > 0.0;
    }
    n > 2 && !(left && right)
}

fn distance(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let (a, b, p) = (pos2(a[0], a[1]), pos2(b[0], b[1]), pos2(p[0], p[1]));
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

/// Shape owners under a page point, front to back.
fn hits(items: &[Item], p: [f32; 2], reach: f32) -> impl Iterator<Item = Id> + '_ {
    items.iter().rev().filter_map(move |item| {
        let touched = match &item.shape {
            Shape::Polygon { points, .. } => inside(points, p),
            Shape::Line { points, .. } => {
                points.windows(2).any(|w| distance(w[0], w[1], p) <= reach)
            }
            shape @ Shape::Text { .. } => inside(&shape.corners(), p),
        };
        item.owner.filter(|_| touched)
    })
}

fn select_hit(
    mut hits: impl Iterator<Item = Id>,
    links: &[Link],
    selection: &BTreeSet<Id>,
    cycle: bool,
) -> Option<Id> {
    let top = hits.next()?;
    if !links.iter().any(|link| link.id == top) {
        return Some(top);
    }

    let mut candidates: BTreeSet<_> = std::iter::once(top).chain(hits).collect();
    candidates.retain(|id| links.iter().any(|link| link.id == *id));
    if let Some(&selected) = candidates.intersection(selection).next() {
        if !cycle {
            return Some(selected);
        }
        if let Some(&next) = candidates.iter().find(|&&id| id > selected) {
            return Some(next);
        }
    }
    candidates.first().copied()
}

fn fit(app: &mut App, items: &[Item], rect: Rect) {
    let mut bounds = Rect::NOTHING;
    for p in items.iter().flat_map(|i| i.shape.corners()) {
        bounds.extend_with(pos2(p[0], p[1]));
    }
    if !bounds.is_positive() {
        return;
    }
    let zoom = (rect.width() / bounds.width()).min(rect.height() / bounds.height()) * 0.92;
    app.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    app.offset = -bounds.center().to_vec2() * app.zoom;
}

fn pan_and_zoom(app: &mut App, ui: &Ui, bg: &egui::Response, rect: Rect) {
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    if bg.dragged_by(PointerButton::Middle)
        || bg.dragged_by(PointerButton::Secondary)
        || (space && bg.dragged_by(PointerButton::Primary))
    {
        app.offset += bg.drag_delta();
    }
    let Some(pointer) = bg.hover_pos() else {
        return;
    };
    let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
    zoom_at(app, pointer - rect.center(), pinch * (scroll / 400.0).exp());
}

fn zoom_at(app: &mut App, anchor: Vec2, factor: f32) {
    if (factor - 1.0).abs() > f32::EPSILON {
        let old = app.zoom;
        let new = (old * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        // Keep the page point under the anchor fixed.
        app.offset = anchor - (anchor - app.offset) * (new / old);
        app.zoom = new;
    }
}

fn touch_gate(
    mut contacts: usize,
    mut blocked: bool,
    phases: impl Iterator<Item = egui::TouchPhase>,
) -> (usize, bool) {
    for phase in phases {
        match phase {
            egui::TouchPhase::Start => contacts += 1,
            egui::TouchPhase::End | egui::TouchPhase::Cancel => {
                contacts = contacts.saturating_sub(1);
            }
            egui::TouchPhase::Move => {}
        }
        blocked |= contacts >= 2;
    }
    (contacts, blocked)
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let bg = ui.allocate_rect(rect, Sense::click_and_drag());
    let colors = theme::board(app.dark);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors.page);

    let view = app.view();
    let build = |app: &App| scene::build(&app.doc, view, colors, &app.selection, pal().accent);
    let items = build(app);
    if app.fit_requested {
        app.fit_requested = false;
        fit(app, &items, rect);
    }
    let (blocked, touching) = if TOUCH {
        let id = bg.id.with("touch");
        let (contacts, blocked) = ui.data_mut(|d| d.get_temp(id).unwrap_or((0, false)));
        let (multi, touching, (contacts, blocked)) = ui.input(|i| {
            // A quick second touch can start and end between frames.
            let phases = i.raw.events.iter().filter_map(|event| match event {
                egui::Event::Touch { phase, .. } => Some(*phase),
                _ => None,
            });
            let multi = i.multi_touch();
            (
                multi,
                i.any_touches(),
                touch_gate(contacts, blocked || multi.is_some(), phases),
            )
        });
        // Suppress the release frame too, then re-enable edits for the next tap.
        ui.data_mut(|d| {
            d.insert_temp(
                id,
                (if touching { contacts } else { 0 }, blocked && touching),
            )
        });
        if let Some(touch) = multi.filter(|touch| rect.contains(touch.start_pos)) {
            app.offset += touch.translation_delta;
            zoom_at(app, touch.center_pos - rect.center(), touch.zoom_delta);
        }
        (blocked, touching)
    } else {
        (false, false)
    };
    if blocked {
        app.drag = None;
    } else {
        pan_and_zoom(app, ui, &bg, rect);
    }
    let origin = rect.center() + app.offset;
    let zoom = app.zoom;
    let page = |origin: Pos2, p: Pos2| {
        let v = (p - origin) / zoom;
        [v.x, v.y]
    };

    if !blocked {
        handle(app, ui, &bg, &items, &|p| page(origin, p));
    }
    let origin = rect.center() + app.offset;
    app.centre_cell = view.cell_at(page(origin, rect.center()));

    // Build again: the input above may have changed the diagram.
    paint(&painter, &build(app), origin, zoom);

    // Previews of what the current tool would do.
    let pointer = bg.hover_pos().or_else(|| bg.interact_pointer_pos());
    let screen = |w: [f32; 2]| {
        let p = view.project(w[0], w[1], 0.0);
        origin + vec2(p[0], p[1]) * zoom
    };
    let outline = |a: [i32; 2], b: [i32; 2]| {
        let (x0, y0) = (a[0].min(b[0]) as f32, a[1].min(b[1]) as f32);
        let (x1, y1) = ((a[0].max(b[0]) + 1) as f32, (a[1].max(b[1]) + 1) as f32);
        let points = scene::rect(x0, y0, x1, y1)
            .into_iter()
            .map(screen)
            .collect();
        painter.add(egui::Shape::closed_line(
            points,
            Stroke::new(2.0, pal().accent),
        ));
    };
    if (!TOUCH || (touching && !blocked))
        && let Some(pointer) = pointer
    {
        let cell = view.cell_at(page(origin, pointer));
        match app.tool {
            Tool::Place(kind) => {
                outline(cell, cell);
                if app.doc.is_free(cell, 1) {
                    let mut ghost = Builder::new(view);
                    ghost.origin = [cell[0] as f32, cell[1] as f32];
                    crate::shapes::draw(&mut ghost, kind, theme::tint(kind.default_tint()));
                    let mut faded = painter.clone();
                    faded.multiply_opacity(0.55);
                    paint(&faded, &ghost.items, origin, zoom);
                }
            }
            Tool::Zone => match app.drag {
                Some(Drag::Zone(start)) => outline(start, cell),
                _ => outline(cell, cell),
            },
            Tool::Text => outline(cell, cell),
            Tool::Link => {
                if let Some(n) = app.link_from.and_then(|id| app.doc.node(id)) {
                    let h = f32::from(n.size) / 2.0;
                    let from = screen([n.cell[0] as f32 + h, n.cell[1] as f32 + h]);
                    painter.line_segment([from, pointer], Stroke::new(2.0, pal().accent));
                }
            }
            Tool::Select => {}
        }
        if let Some(Drag::Band(start)) = app.drag {
            let band = Rect::from_two_pos(start, pointer);
            let [r, g, b, _] = pal().accent.to_array();
            painter.rect_filled(band, 4.0, Color32::from_rgba_unmultiplied(r, g, b, 30));
            painter.rect_stroke(
                band,
                4.0,
                Stroke::new(1.0, pal().accent),
                egui::StrokeKind::Middle,
            );
        }
    }

    let hint = match app.tool {
        Tool::Place(_) if TOUCH => tr("Touchez pour placer", "Tap to place"),
        Tool::Place(_) => tr(
            "Cliquez pour placer (ou Entrée) · Échap pour terminer",
            "Click to place (or Enter) · Esc to finish",
        ),
        Tool::Link if TOUCH => tr(
            "Touchez le bloc de départ, puis celui d'arrivée",
            "Tap the first block, then the second",
        ),
        Tool::Link => tr(
            "Cliquez sur le bloc de départ puis d'arrivée · Échap pour terminer",
            "Click the first block, then the second · Esc to finish",
        ),
        Tool::Zone => tr("Glissez pour dessiner une zone", "Drag to draw a zone"),
        Tool::Text if TOUCH => tr("Touchez pour écrire au sol", "Tap to write on the floor"),
        Tool::Text => tr("Cliquez pour écrire au sol", "Click to write on the floor"),
        Tool::Select if app.doc.all_ids().is_empty() => tr(
            "Choisissez un bloc à gauche, ou ouvrez l'exemple dans le menu Fichier",
            "Pick a block on the left, or open the example from the File menu",
        ),
        Tool::Select => "",
    };
    let status = app
        .status
        .as_ref()
        .filter(|s| app.now - s.at < 4.0)
        .map(|s| (s.text.as_str(), s.error));
    if status.is_some() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
    let (text, error) = status.unwrap_or((hint, false));
    if !text.is_empty() {
        let c = pal();
        let (fill, fg) = if error {
            (c.error, c.on_status)
        } else {
            (c.inverse, c.on_inverse)
        };
        let galley = painter.layout(
            text.to_owned(),
            FontId::new(13.0, theme::medium()),
            fg,
            rect.width() - 48.0,
        );
        let pill = Rect::from_center_size(
            pos2(rect.center().x, rect.bottom() - 28.0),
            galley.size() + Vec2::new(24.0, 12.0),
        );
        painter.rect_filled(pill, 12.0, fill);
        painter.galley(pill.center() - galley.size() / 2.0, galley, fg);
    }
}

fn handle(
    app: &mut App,
    ui: &Ui,
    bg: &egui::Response,
    items: &[Item],
    page: &impl Fn(Pos2) -> [f32; 2],
) {
    let view = app.view();
    let space = ui.input(|i| i.key_down(egui::Key::Space));
    let toggle = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl || i.modifiers.command);
    let reach = (if TOUCH { 16.0 } else { 6.0 }) / app.zoom;
    let Some(pointer) = bg.interact_pointer_pos() else {
        app.drag = None;
        return;
    };

    // Where the button went down, not where the drag was recognised.
    if bg.drag_started_by(PointerButton::Primary) && !space {
        let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
        let cell = view.cell_at(page(start));
        app.drag = match app.tool {
            Tool::Zone => Some(Drag::Zone(cell)),
            Tool::Select => {
                let mut targets = hits(items, page(start), reach);
                if let Some(id) = targets.next() {
                    if !app.selection.contains(&id)
                        && !targets.any(|id| app.selection.contains(&id))
                    {
                        if !toggle {
                            app.selection.clear();
                        }
                        app.selection.insert(id);
                    }
                    Some(Drag::Move(cell))
                } else if TOUCH {
                    app.offset += pointer - start;
                    Some(Drag::Pan)
                } else {
                    Some(Drag::Band(start))
                }
            }
            _ => None,
        };
    } else if TOUCH && matches!(app.drag, Some(Drag::Pan)) && bg.dragged_by(PointerButton::Primary)
    {
        app.offset += bg.drag_delta();
    }

    if bg.dragged_by(PointerButton::Primary)
        && let Some(Drag::Move(last)) = app.drag
    {
        let cell = view.cell_at(page(pointer));
        let delta = [cell[0] - last[0], cell[1] - last[1]];
        if delta != [0, 0] && app.doc.shift(&app.selection, delta) {
            app.drag = Some(Drag::Move(cell));
        }
    }

    if bg.drag_stopped_by(PointerButton::Primary) {
        match app.drag.take() {
            Some(Drag::Zone(start)) => {
                let id = app.doc.add_zone(start, view.cell_at(page(pointer)));
                app.select_new(id);
            }
            Some(Drag::Band(start)) => {
                let band = Rect::from_two_pos(start, pointer);
                if !toggle {
                    app.selection.clear();
                }
                app.selection.extend(in_band(app, band, page));
            }
            _ => {}
        }
    }

    if !bg.clicked_by(PointerButton::Primary) {
        return;
    }
    let cell = view.cell_at(page(pointer));
    let mut targets = hits(items, page(pointer), reach);
    let rename = bg.double_clicked();
    match app.tool {
        Tool::Select => {
            match select_hit(targets, &app.doc.links, &app.selection, !toggle && !rename) {
                Some(id) if toggle => {
                    if !app.selection.remove(&id) {
                        app.selection.insert(id);
                    }
                }
                Some(id) => {
                    app.selection = [id].into();
                    app.focus_name = rename;
                }
                None => app.selection.clear(),
            }
        }
        Tool::Place(kind) => app.place(kind, cell),
        Tool::Link => {
            let node = targets.next().filter(|&id| app.doc.node(id).is_some());
            match (app.link_from, node) {
                (Some(from), Some(to)) => {
                    app.connect(from, to);
                    app.link_from = None;
                }
                (_, node) => app.link_from = node,
            }
        }
        Tool::Zone => {
            let id = app.doc.add_zone(cell, cell);
            app.select_new(id);
        }
        Tool::Text => {
            let id = app.doc.add_text(cell);
            app.select_new(id);
        }
    }
}

/// Elements whose centre is in the screen rectangle; links follow both of their blocks.
fn in_band(app: &App, band: Rect, page: &impl Fn(Pos2) -> [f32; 2]) -> BTreeSet<Id> {
    let view = app.view();
    let (a, b) = (page(band.min), page(band.max));
    let area = Rect::from_two_pos(pos2(a[0], a[1]), pos2(b[0], b[1]));
    let within = |cell: [i32; 2], size: [f32; 2]| {
        let p = view.project(
            cell[0] as f32 + size[0] / 2.0,
            cell[1] as f32 + size[1] / 2.0,
            0.0,
        );
        // A block's picture rises above its floor centre.
        area.contains(pos2(p[0], p[1])) || area.contains(pos2(p[0], p[1] - 0.3 * UNIT))
    };
    let d = &app.doc;
    let mut found: BTreeSet<Id> = d
        .nodes
        .iter()
        .filter(|n| within(n.cell, [f32::from(n.size); 2]))
        .map(|n| n.id)
        .collect();
    let links: Vec<Id> = d
        .links
        .iter()
        .filter(|l| found.contains(&l.from) && found.contains(&l.to))
        .map(|l| l.id)
        .collect();
    found.extend(links);
    found.extend(
        d.zones
            .iter()
            .filter(|z| within(z.cell, [z.size[0] as f32, z.size[1] as f32]))
            .map(|z| z.id),
    );
    found.extend(
        d.texts
            .iter()
            .filter(|t| within(t.cell, [1.0, 1.0]))
            .map(|t| t.id),
    );
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iso::View;
    use crate::model::{Diagram, Kind};

    #[test]
    fn a_pinch_blocks_edits_through_the_last_release() {
        use egui::TouchPhase::{End, Start};

        assert_eq!(touch_gate(0, false, [Start].into_iter()), (1, false));
        assert_eq!(touch_gate(1, false, [Start, End].into_iter()), (1, true));
        assert_eq!(touch_gate(1, true, [End].into_iter()), (0, true));
        assert_eq!(touch_gate(0, false, [Start, End].into_iter()), (0, false));
        assert_eq!(
            touch_gate(0, false, [Start, Start, End, End].into_iter()),
            (0, true)
        );
    }

    #[test]
    fn a_click_picks_the_block_under_it() {
        let mut d = Diagram::default();
        let id = d.add_node(Kind::Server, [0, 0]).unwrap();
        for iso in [true, false] {
            let view = View { iso };
            let items = scene::build(
                &d,
                view,
                theme::board(false),
                &Default::default(),
                Color32::RED,
            );
            assert_eq!(
                hits(&items, view.project(0.5, 0.5, 0.0), 3.0).next(),
                Some(id)
            );
            assert_eq!(
                hits(&items, view.project(-1.5, -1.5, 0.0), 3.0).next(),
                None
            );
        }
    }

    #[test]
    fn overlapping_links_cycle_by_id() {
        let mut d = Diagram::default();
        let from = d.add_node(Kind::Server, [0, 0]).unwrap();
        let straight = d.add_node(Kind::Server, [5, 0]).unwrap();
        let around = d.add_node(Kind::Server, [5, 4]).unwrap();
        let first = d.connect(from, straight).unwrap();
        let second = d.connect(from, around).unwrap();
        let view = View { iso: false };
        let point = view.project(2.5, 0.5, 0.0);

        let pick = |selection: BTreeSet<Id>, cycle| {
            let items = scene::build(&d, view, theme::board(false), &selection, Color32::RED);
            let targets = hits(&items, point, 3.0);
            if let Some(&selected) = selection.first() {
                assert_eq!(hits(&items, point, 3.0).next(), Some(selected));
            }
            select_hit(targets, &d.links, &selection, cycle)
        };
        assert_eq!(pick(BTreeSet::new(), true), Some(first));
        assert_eq!(pick([first].into(), true), Some(second));
        assert_eq!(pick([second].into(), true), Some(first));
        assert_eq!(pick([second].into(), false), Some(second));
    }
}
