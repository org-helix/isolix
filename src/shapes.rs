//! The catalogue of blocks, each drawn in its own unit cube.

use crate::model::Kind;
use crate::scene::{Builder, disc, rect, shade};
use eframe::egui::{Color32, Rgba};
use lucide_icons::Icon;

fn prism(b: &mut Builder, footprint: &[[f32; 2]], z: [f32; 2], color: Color32) {
    b.solid(footprint, footprint, z[0], z[1], color);
}

fn slab(b: &mut Builder, [x0, y0, x1, y1]: [f32; 4], z: [f32; 2], color: Color32) {
    prism(b, &rect(x0, y0, x1, y1), z, color);
}

fn screen(b: &mut Builder, [x0, x1]: [f32; 2], y: f32, [z0, z1]: [f32; 2], color: Color32) {
    if b.view.iso {
        b.face(
            &[[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
            shade(color, 0.40),
        );
    }
}

pub fn draw(b: &mut Builder, kind: Kind, color: Color32) {
    let dark = shade(color, 0.72);
    let (icon, [x, y, z], size) = match kind {
        Kind::Service => {
            let body = rect(0.19, 0.19, 0.81, 0.81);
            let lid = rect(0.26, 0.26, 0.74, 0.74);
            prism(b, &body, [0.0, 0.48], color);
            b.solid(&body, &lid, 0.48, 0.60, color);
            (Icon::Box, [0.50, 0.50, 0.60], 0.33)
        }
        Kind::Server => {
            let rack = rect(0.17, 0.24, 0.83, 0.76);
            let spacer = rect(0.21, 0.28, 0.79, 0.72);
            for z in [0.0, 0.24, 0.48] {
                prism(b, &spacer, [z, z + 0.05], dark);
                prism(b, &rack, [z + 0.05, z + 0.24], color);
            }
            (Icon::Server, [0.50, 0.50, 0.72], 0.34)
        }
        Kind::Database => {
            let drum = disc(0.50, 0.50, 0.31, 16);
            let seam = disc(0.50, 0.50, 0.28, 16);
            for z in [0.0, 0.25, 0.50] {
                prism(b, &seam, [z, z + 0.04], dark);
                prism(b, &drum, [z + 0.04, z + 0.25], color);
            }
            (Icon::Database, [0.50, 0.50, 0.75], 0.34)
        }
        Kind::Storage => {
            let foot = disc(0.50, 0.50, 0.22, 16);
            let mouth = disc(0.50, 0.50, 0.34, 16);
            b.solid(&foot, &mouth, 0.0, 0.49, color);
            prism(b, &mouth, [0.49, 0.55], shade(color, 1.34));
            let inset: Vec<_> = disc(0.50, 0.50, 0.28, 16)
                .into_iter()
                .map(|[x, y]| [x, y, 0.55])
                .collect();
            b.face(&inset, shade(color, 1.15));
            (Icon::Archive, [0.50, 0.50, 0.55], 0.33)
        }
        Kind::Function => {
            let base = disc(0.50, 0.50, 0.25, 6);
            let rim = disc(0.50, 0.50, 0.35, 6);
            b.solid(&base, &rim, 0.0, 0.13, dark);
            prism(b, &rim, [0.13, 0.37], color);
            (Icon::Zap, [0.50, 0.50, 0.37], 0.35)
        }
        Kind::Gateway => {
            slab(b, [0.15, 0.16, 0.85, 0.84], [0.0, 0.10], dark);
            slab(b, [0.17, 0.18, 0.83, 0.40], [0.10, 0.83], color);
            slab(b, [0.17, 0.60, 0.83, 0.82], [0.10, 0.83], color);
            (Icon::DoorOpen, [0.50, 0.71, 0.83], 0.21)
        }
        Kind::Balancer => {
            slab(b, [0.40, 0.16, 0.60, 0.53], [0.0, 0.15], dark);
            slab(b, [0.15, 0.53, 0.85, 0.76], [0.0, 0.15], dark);
            let hub = disc(0.50, 0.56, 0.28, 4);
            prism(b, &hub, [0.15, 0.44], color);
            (Icon::Network, [0.50, 0.56, 0.44], 0.27)
        }
        Kind::Queue => {
            for (x, h) in [(0.15, 0.29), (0.39, 0.42), (0.63, 0.55)] {
                slab(b, [x, 0.28, x + 0.22, 0.72], [0.0, h], color);
            }
            (Icon::ListOrdered, [0.74, 0.50, 0.55], 0.21)
        }
        Kind::Container => {
            slab(b, [0.16, 0.28, 0.84, 0.72], [0.0, 0.46], color);
            for x in [0.19, 0.74] {
                slab(b, [x, 0.26, x + 0.07, 0.74], [0.46, 0.50], dark);
            }
            (Icon::Container, [0.50, 0.50, 0.46], 0.33)
        }
        Kind::Cloud => {
            for (x, y, r, h) in [
                (0.35, 0.39, 0.20, 0.29),
                (0.66, 0.40, 0.19, 0.34),
                (0.53, 0.59, 0.25, 0.48),
            ] {
                let lobe = disc(x, y, r, 16);
                let crown = disc(x, y, r * 0.78, 16);
                prism(b, &lobe, [0.0, h - 0.11], color);
                b.solid(&lobe, &crown, h - 0.11, h, color);
            }
            (Icon::Cloud, [0.53, 0.59, 0.48], 0.28)
        }
        Kind::User => {
            let shoulders = disc(0.50, 0.50, 0.30, 8);
            let neck = disc(0.50, 0.50, 0.13, 8);
            let head = disc(0.50, 0.50, 0.20, 8);
            prism(b, &shoulders, [0.0, 0.25], color);
            b.solid(&shoulders, &neck, 0.25, 0.48, color);
            b.solid(&neck, &head, 0.48, 0.63, color);
            prism(b, &head, [0.63, 0.76], color);
            b.solid(&head, &neck, 0.76, 0.89, color);
            (Icon::UserRound, [0.50, 0.50, 0.89], 0.19)
        }
        Kind::Shield => {
            let shield = [
                [0.18, 0.21],
                [0.82, 0.21],
                [0.77, 0.58],
                [0.50, 0.84],
                [0.23, 0.58],
            ];
            let inset = shield.map(|[x, y]| [0.50 + (x - 0.50) * 0.84, 0.50 + (y - 0.50) * 0.84]);
            prism(b, &shield, [0.0, 0.32], dark);
            b.solid(&shield, &inset, 0.32, 0.43, color);
            (Icon::ShieldCheck, [0.50, 0.46, 0.43], 0.33)
        }
        Kind::Sensor => {
            slab(b, [0.33, 0.33, 0.67, 0.67], [0.0, 0.10], dark);
            let stem = disc(0.50, 0.50, 0.09, 12);
            prism(b, &stem, [0.10, 0.48], dark);
            let dish = disc(0.50, 0.50, 0.31, 12);
            b.solid(&stem, &dish, 0.48, 0.68, color);
            prism(b, &dish, [0.68, 0.72], color);
            (Icon::Radar, [0.50, 0.50, 0.72], 0.36)
        }
        Kind::Pipeline => {
            for (dx, z) in [(0.0, 0.0), (0.03, 0.17), (0.06, 0.34)] {
                let arrow = [
                    [0.15 + dx, 0.25],
                    [0.53 + dx, 0.25],
                    [0.78 + dx, 0.50],
                    [0.53 + dx, 0.75],
                    [0.15 + dx, 0.75],
                ];
                if z > 0.0 {
                    slab(b, [0.33 + dx, 0.37, 0.50 + dx, 0.63], [z - 0.04, z], dark);
                }
                prism(b, &arrow, [z, z + 0.13], color);
            }
            (Icon::ChevronsRight, [0.49, 0.50, 0.47], 0.35)
        }
        Kind::Monitor => {
            slab(b, [0.28, 0.28, 0.72, 0.76], [0.0, 0.09], dark);
            slab(b, [0.43, 0.43, 0.57, 0.57], [0.09, 0.31], dark);
            slab(b, [0.15, 0.39, 0.85, 0.63], [0.31, 0.77], color);
            screen(b, [0.19, 0.81], 0.63, [0.37, 0.72], color);
            (Icon::Activity, [0.50, 0.51, 0.77], 0.23)
        }
        Kind::Mobile => {
            slab(b, [0.30, 0.38, 0.70, 0.62], [0.0, 0.90], color);
            screen(b, [0.33, 0.67], 0.62, [0.09, 0.85], color);
            (Icon::Smartphone, [0.50, 0.50, 0.90], 0.23)
        }
    };

    let [r, g, bl, _] = Rgba::from(shade(color, 1.15)).to_array();
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
    let ink = if luminance > 0.179 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    b.symbol(x, y, z, char::from(icon), size, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{iso::View, scene::Shape};

    fn is_convex(points: &[[f32; 2]]) -> bool {
        let cross = |[ax, ay]: [f32; 2], [bx, by]: [f32; 2], [cx, cy]: [f32; 2]| {
            (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        };
        let area: f32 = points
            .windows(2)
            .map(|edge| cross(points[0], edge[0], edge[1]))
            .sum();
        points.len() >= 3
            && area.abs() > 1e-3
            && points.iter().enumerate().all(|(i, &a)| {
                let b = points[(i + 1) % points.len()];
                !points[..i].contains(&a)
                    && points
                        .iter()
                        .all(|&c| cross(a, b, c) * area.signum() >= -1e-3)
            })
    }

    #[test]
    fn shapes_are_convex_in_both_views() {
        for kind in Kind::ALL {
            for iso in [true, false] {
                let mut b = Builder::new(View { iso });
                draw(&mut b, kind, Color32::GRAY);
                let mut polygons = b
                    .items
                    .iter()
                    .filter_map(|item| match &item.shape {
                        Shape::Polygon { points, .. } => Some(points.as_slice()),
                        _ => None,
                    })
                    .peekable();
                assert!(
                    polygons.peek().is_some(),
                    "{kind:?}, iso={iso}: no polygons"
                );
                for points in polygons {
                    assert!(is_convex(points), "{kind:?}, iso={iso}: {points:?}");
                }
            }
        }
    }
}
