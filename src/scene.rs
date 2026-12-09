//! The diagram as flat 2D shapes in page coordinates, back to front.
//! The canvas and the SVG export both draw this list, so they cannot disagree.

use crate::iso::View;
use crate::model::{Arrows, Diagram, Id, Node};
use crate::theme::{self, Board};
use eframe::egui::Color32;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Text,
    Display,
    Icon,
}

#[derive(Clone, Debug)]
pub enum Shape {
    /// Always convex.
    Polygon {
        points: Vec<[f32; 2]>,
        fill: Color32,
        edge: Color32,
    },
    Line {
        points: Vec<[f32; 2]>,
        color: Color32,
        width: f32,
        dashed: bool,
    },
    /// Centred on `at`; the text's own x and y run along `x_axis` and `y_axis`.
    Text {
        text: String,
        at: [f32; 2],
        x_axis: [f32; 2],
        y_axis: [f32; 2],
        size: f32,
        color: Color32,
        font: Font,
    },
}

impl Shape {
    /// The points that bound the shape (a text's width is estimated).
    pub fn corners(&self) -> Vec<[f32; 2]> {
        match self {
            Shape::Polygon { points, .. } | Shape::Line { points, .. } => points.clone(),
            Shape::Text {
                text,
                at,
                x_axis,
                y_axis,
                size,
                ..
            } => {
                let w = text.chars().count().max(1) as f32 * size * 0.28;
                let h = size * 0.6;
                [[-w, -h], [w, -h], [w, h], [-w, h]]
                    .map(|[u, v]| {
                        [
                            at[0] + u * x_axis[0] + v * y_axis[0],
                            at[1] + u * x_axis[1] + v * y_axis[1],
                        ]
                    })
                    .to_vec()
            }
        }
    }
}

pub struct Item {
    /// The element a click on this shape selects.
    pub owner: Option<Id>,
    pub shape: Shape,
}

pub fn shade(c: Color32, f: f32) -> Color32 {
    let ch = |v: u8| {
        let v = f32::from(v);
        let v = if f <= 1.0 {
            v * f
        } else {
            v + (255.0 - v) * (f - 1.0)
        };
        v.round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

/// Footprint of a box, from (`x0`, `y0`) to (`x1`, `y1`), in the order `solid` expects.
pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<[f32; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Footprint of a cylinder (or, with few sides, a prism), in the order `solid` expects.
pub fn disc(cx: f32, cy: f32, r: f32, sides: usize) -> Vec<[f32; 2]> {
    (0..sides)
        .map(|i| {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

/// Thinner than a page unit: invisible, but egui's anti-aliasing turns its sharp corners
/// into long spikes.
fn is_sliver(points: &[[f32; 2]]) -> bool {
    let (mut area, mut longest) = (0.0_f32, 0.0_f32);
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        area += a[0] * b[1] - b[0] * a[1];
        longest = longest.max((b[0] - a[0]).hypot(b[1] - a[1]));
    }
    area.abs() / 2.0 <= longest
}

/// Collects shapes from world coordinates. `origin` and `scale` place a block's own
/// unit cube (0..1 on each axis) on the grid.
pub struct Builder {
    pub view: View,
    pub items: Vec<Item>,
    pub owner: Option<Id>,
    pub origin: [f32; 2],
    pub scale: f32,
}

impl Builder {
    pub fn new(view: View) -> Self {
        Self {
            view,
            items: Vec::new(),
            owner: None,
            origin: [0.0, 0.0],
            scale: 1.0,
        }
    }

    fn point(&self, x: f32, y: f32, z: f32) -> [f32; 2] {
        self.view.project(
            self.origin[0] + x * self.scale,
            self.origin[1] + y * self.scale,
            z * self.scale,
        )
    }

    fn push(&mut self, shape: Shape) {
        self.items.push(Item {
            owner: self.owner,
            shape,
        });
    }

    /// A flat convex face.
    pub fn face(&mut self, points: &[[f32; 3]], fill: Color32) {
        let points: Vec<[f32; 2]> = points
            .iter()
            .map(|p| self.point(p[0], p[1], p[2]))
            .collect();
        if is_sliver(&points) {
            return;
        }
        self.push(Shape::Polygon {
            points,
            fill,
            edge: if fill.is_opaque() {
                shade(fill, 0.8)
            } else {
                Color32::TRANSPARENT
            },
        });
    }

    /// A solid rising from the convex footprint `base` at `z0` to `top` at `z1` (same number
    /// of points: shrink `top` for a cone, widen it for a bucket). Only the faces the viewer
    /// sees are kept, lit from the left. Emit lower solids before the ones resting on them.
    pub fn solid(&mut self, base: &[[f32; 2]], top: &[[f32; 2]], z0: f32, z1: f32, color: Color32) {
        debug_assert_eq!(base.len(), top.len());
        if self.view.iso {
            let n = base.len();
            for i in 0..n {
                let j = (i + 1) % n;
                // Outward normal of the edge.
                let (nx, ny) = (base[j][1] - base[i][1], base[i][0] - base[j][0]);
                // Faces seen edge-on are slivers that egui's anti-aliasing turns into spikes.
                if nx + ny <= 0.05 * (nx * nx + ny * ny).sqrt() {
                    continue;
                }
                let (px, py) = (nx.max(0.0), ny.max(0.0));
                let light = (0.62 * px + 0.88 * py) / (px + py).max(1e-4);
                self.face(
                    &[
                        [base[i][0], base[i][1], z0],
                        [base[j][0], base[j][1], z0],
                        [top[j][0], top[j][1], z1],
                        [top[i][0], top[i][1], z1],
                    ],
                    shade(color, light),
                );
            }
        }
        let cap: Vec<[f32; 3]> = top.iter().map(|p| [p[0], p[1], z1]).collect();
        self.face(&cap, shade(color, 1.15));
    }

    /// A Lucide glyph lying flat at height `z`, centred on (`x`, `y`), `size` in cells.
    pub fn symbol(&mut self, x: f32, y: f32, z: f32, glyph: char, size: f32, color: Color32) {
        let at = self.point(x, y, z);
        let (x_axis, y_axis) = self.view.text_axes(false);
        self.push(Shape::Text {
            text: glyph.to_string(),
            at,
            x_axis,
            y_axis,
            size: size * self.scale * crate::iso::UNIT * 1.2,
            color,
            font: Font::Icon,
        });
    }

    fn line(&mut self, points: &[[f32; 2]], color: Color32, width: f32, dashed: bool) {
        let points = points.iter().map(|p| self.point(p[0], p[1], 0.0)).collect();
        self.push(Shape::Line {
            points,
            color,
            width,
            dashed,
        });
    }

    /// Slides an opaque plate under the text pushed last.
    fn plate_last(&mut self, fill: Color32) {
        if let Some(text) = self.items.pop() {
            self.push(Shape::Polygon {
                points: text.shape.corners(),
                fill,
                edge: Color32::TRANSPARENT,
            });
            self.items.push(text);
        }
    }

    fn floor_text(
        &mut self,
        text: &str,
        at: [f32; 2],
        turned: bool,
        size: f32,
        color: Color32,
        font: Font,
    ) {
        if text.is_empty() {
            return;
        }
        let at = self.point(at[0], at[1], 0.0);
        let (x_axis, y_axis) = self.view.text_axes(turned);
        self.push(Shape::Text {
            text: text.to_owned(),
            at,
            x_axis,
            y_axis,
            size,
            color,
            font,
        });
    }
}

/// Cells covered by the platform: everything in the diagram plus a margin.
pub fn board_cells(d: &Diagram) -> ([i32; 2], [i32; 2]) {
    let nodes = d.nodes.iter().map(|n| (n.cell, [i32::from(n.size); 2]));
    let zones = d.zones.iter().map(|z| (z.cell, z.size));
    let texts = d.texts.iter().map(|t| (t.cell, [1, 1]));
    let mut bounds: Option<([i32; 2], [i32; 2])> = None;
    for (cell, size) in nodes.chain(zones).chain(texts) {
        let end = [cell[0] + size[0], cell[1] + size[1]];
        let (lo, hi) = bounds.unwrap_or((cell, end));
        bounds = Some((
            [lo[0].min(cell[0]), lo[1].min(cell[1])],
            [hi[0].max(end[0]), hi[1].max(end[1])],
        ));
    }
    match bounds {
        Some((lo, hi)) => ([lo[0] - 2, lo[1] - 2], [hi[0] + 2, hi[1] + 2]),
        None => ([-6, -5], [6, 5]),
    }
}

/// World points a link goes through: along one grid axis, then the other.
fn route(a: &Node, b: &Node, flip: bool) -> Option<Vec<[f32; 2]>> {
    let centre = |cell: [i32; 2], size: u8| {
        let h = f32::from(size) / 2.0;
        [cell[0] as f32 + h, cell[1] as f32 + h]
    };
    let (p, q) = (centre(a.cell, a.size), centre(b.cell, b.size));
    let elbow = if flip { [p[0], q[1]] } else { [q[0], p[1]] };
    let mut points = vec![p, elbow, q];
    points.dedup_by(|x, y| (x[0] - y[0]).abs() + (x[1] - y[1]).abs() < 1e-3);
    if points.len() < 2 {
        return None;
    }
    // Stop short of the blocks so the arrow heads stay visible.
    let trim = |from: [f32; 2], toward: [f32; 2], by: f32| {
        let (dx, dy) = (toward[0] - from[0], toward[1] - from[1]);
        let len = (dx * dx + dy * dy).sqrt();
        let t = (by / len).min(0.45);
        [from[0] + dx * t, from[1] + dy * t]
    };
    let last = points.len() - 1;
    points[0] = trim(points[0], points[1], f32::from(a.size) / 2.0);
    points[last] = trim(points[last], points[last - 1], f32::from(b.size) / 2.0);
    Some(points)
}

/// Where a block's name goes: in front of it, on a side no link comes out of.
fn label_place(n: &Node, ends: &[[f32; 2]]) -> ([f32; 2], bool) {
    let h = f32::from(n.size) / 2.0;
    let centre = [n.cell[0] as f32 + h, n.cell[1] as f32 + h];
    let out = h + 0.22;
    // Front left, front right, back right, back left.
    let sides = [
        ([0.0, 1.0], false),
        ([1.0, 0.0], true),
        ([0.0, -1.0], false),
        ([-1.0, 0.0], true),
    ];
    let free = sides.iter().find(|(side, _)| {
        !ends
            .iter()
            .any(|e| (e[0] - centre[0]) * side[0] + (e[1] - centre[1]) * side[1] > h * 0.5)
    });
    let (side, turned) = *free.unwrap_or(&sides[0]);
    // Behind, the name must clear the height of the block, which hides the floor there.
    let out = if side[0] + side[1] < 0.0 {
        out + f32::from(n.size) * 0.7
    } else {
        out
    };
    (
        [centre[0] + side[0] * out, centre[1] + side[1] * out],
        turned,
    )
}

fn arrow_head(b: &mut Builder, tip: [f32; 2], from: [f32; 2], color: Color32) {
    let (dx, dy) = (tip[0] - from[0], tip[1] - from[1]);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let (bx, by) = (tip[0] - ux * 0.24, tip[1] - uy * 0.24);
    b.face(
        &[
            [tip[0], tip[1], 0.0],
            [bx - uy * 0.11, by + ux * 0.11, 0.0],
            [bx + uy * 0.11, by - ux * 0.11, 0.0],
        ],
        color,
    );
}

fn outline(b: &mut Builder, cell: [i32; 2], size: [i32; 2], color: Color32, width: f32) {
    let (x, y) = (cell[0] as f32, cell[1] as f32);
    let mut points = rect(x, y, x + size[0] as f32, y + size[1] as f32);
    points.push(points[0]);
    b.line(&points, color, width, false);
}

pub fn build(
    d: &Diagram,
    view: View,
    colors: &Board,
    selection: &BTreeSet<Id>,
    accent: Color32,
) -> Vec<Item> {
    let mut b = Builder::new(view);

    // Platform, its thickness and its grid.
    let (lo, hi) = board_cells(d);
    let (x0, y0, x1, y1) = (lo[0] as f32, lo[1] as f32, hi[0] as f32, hi[1] as f32);
    let floor = rect(x0, y0, x1, y1);
    b.solid(&floor, &floor, -0.18, 0.0, colors.side);
    b.face(
        &[[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
        colors.platform,
    );
    for x in lo[0]..=hi[0] {
        b.line(&[[x as f32, y0], [x as f32, y1]], colors.grid, 1.0, false);
    }
    for y in lo[1]..=hi[1] {
        b.line(&[[x0, y as f32], [x1, y as f32]], colors.grid, 1.0, false);
    }

    for z in &d.zones {
        b.owner = Some(z.id);
        let color = theme::tint(z.tint);
        let (x, y) = (z.cell[0] as f32, z.cell[1] as f32);
        let (w, h) = (z.size[0] as f32, z.size[1] as f32);
        let [r, g, bl, _] = color.to_array();
        b.face(
            &[
                [x, y, 0.0],
                [x + w, y, 0.0],
                [x + w, y + h, 0.0],
                [x, y + h, 0.0],
            ],
            Color32::from_rgba_unmultiplied(r, g, bl, 40),
        );
        let (edge, width) = if selection.contains(&z.id) {
            (accent, 3.0)
        } else {
            (color, 1.5)
        };
        outline(&mut b, z.cell, z.size, edge, width);
        b.floor_text(
            &z.label,
            [x + w - 0.4, y + h / 2.0],
            true,
            15.0,
            colors.ink,
            Font::Text,
        );
    }

    for t in &d.texts {
        b.owner = Some(t.id);
        let at = [t.cell[0] as f32 + 0.5, t.cell[1] as f32 + 0.5];
        let size = [15.0, 22.0, 32.0][usize::from(t.size.clamp(1, 3)) - 1];
        if selection.contains(&t.id) {
            outline(&mut b, t.cell, [1, 1], accent, 2.0);
        }
        b.floor_text(&t.text, at, t.turned, size, colors.ink, Font::Display);
    }

    let nodes_by_id: HashMap<_, _> = d.nodes.iter().map(|n| (n.id, n)).collect();
    let mut link_ends: HashMap<Id, Vec<[f32; 2]>> = HashMap::new();
    let (selected_links, other_links): (Vec<_>, Vec<_>) = d
        .links
        .iter()
        .filter_map(|l| {
            let points = route(nodes_by_id.get(&l.from)?, nodes_by_id.get(&l.to)?, l.flip)?;
            link_ends.entry(l.from).or_default().push(points[0]);
            link_ends
                .entry(l.to)
                .or_default()
                .push(points[points.len() - 1]);
            Some((l, points))
        })
        .partition(|(l, _)| selection.contains(&l.id));
    for ((l, points), selected) in other_links
        .into_iter()
        .map(|l| (l, false))
        .chain(selected_links.into_iter().map(|l| (l, true)))
    {
        let last = points.len() - 1;
        b.owner = Some(l.id);
        let color = if selected { accent } else { colors.ink };
        let width = if selected { 3.5 } else { 1.8 };
        b.line(&points, color, width, l.dashed);
        if l.arrows != Arrows::None {
            arrow_head(&mut b, points[last], points[last - 1], color);
        }
        if l.arrows == Arrows::Both {
            arrow_head(&mut b, points[0], points[1], color);
        }
        // The label sits in the middle of the longest leg.
        let leg = |w: &&[[f32; 2]]| ((w[1][0] - w[0][0]).abs() + (w[1][1] - w[0][1]).abs()) as u32;
        if let Some(w) = points.windows(2).max_by_key(leg) {
            let turned = (w[1][1] - w[0][1]).abs() > (w[1][0] - w[0][0]).abs();
            let mut mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
            mid[usize::from(!turned)] -= 0.22;
            b.floor_text(&l.label, mid, turned, 12.0, colors.ink, Font::Text);
        }
    }

    // Names first, so a block in front hides the name behind it rather than the reverse.
    let mut nodes: Vec<_> = d.nodes.iter().collect();
    nodes.sort_by_key(|n| (n.cell[0] + n.cell[1] + i32::from(n.size), n.cell[0]));
    for n in &nodes {
        b.owner = Some(n.id);
        if selection.contains(&n.id) {
            outline(&mut b, n.cell, [i32::from(n.size); 2], accent, 3.0);
        }
        let ends = link_ends.get(&n.id).map_or(&[][..], Vec::as_slice);
        let (at, turned) = label_place(n, ends);
        b.floor_text(&n.label, at, turned, 15.0, colors.label, Font::Text);
        if !n.label.is_empty() {
            b.plate_last(colors.platform);
        }
    }
    for n in nodes {
        b.owner = Some(n.id);
        b.origin = [n.cell[0] as f32, n.cell[1] as f32];
        b.scale = f32::from(n.size);
        crate::shapes::draw(&mut b, n.kind, theme::tint(n.tint));
    }
    b.items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn a_name_avoids_the_side_a_link_uses() {
        let mut d = Diagram::default();
        let a = d.add_node(Kind::Server, [0, 0]).unwrap();
        let view = View { iso: false };
        let name = |d: &Diagram| {
            build(
                d,
                view,
                theme::board(false),
                &Default::default(),
                Color32::RED,
            )
            .into_iter()
            .find_map(|item| match item.shape {
                Shape::Text {
                    at,
                    x_axis,
                    font: Font::Text,
                    ..
                } if item.owner == Some(a) => Some((view.unproject(at), x_axis)),
                _ => None,
            })
            .unwrap()
        };
        assert_eq!(name(&d).1, [1.0, 0.0]);
        let front = d.add_node(Kind::Server, [0, 3]).unwrap();
        d.connect(a, front);
        let (at, x_axis) = name(&d);
        assert_eq!(x_axis, [0.0, -1.0]);
        assert!(at[0] > 1.0);
    }
}
