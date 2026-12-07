//! SVG and PNG export of the scene. Text is turned into paths, so the files look the same
//! on a machine without the fonts.

use crate::iso::View;
use crate::model::Diagram;
use crate::scene::{self, Font, Item, Shape};
use crate::tf;
use crate::theme;
use eframe::egui::{Color32, ColorImage};
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;
use std::sync::Arc;

const MARGIN: f32 = 24.0;
/// PNG pixels per page unit, lowered for very large diagrams.
const PNG_SCALE: f32 = 2.0;
const PNG_MAX_SIDE: f32 = 8192.0;

fn paint(c: Color32, attribute: &str) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let mut out = format!(r##"{attribute}="#{r:02x}{g:02x}{b:02x}""##);
    if a < 255 {
        let opacity = f32::from(a) / 255.0;
        let _ = write!(out, r#" {attribute}-opacity="{opacity:.3}""#);
    }
    out
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

fn points(list: &[[f32; 2]]) -> String {
    list.iter()
        .map(|p| format!("{:.2},{:.2}", p[0], p[1]))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The scene as SVG with live text.
fn markup(items: &[Item], page: Color32) -> (String, [f32; 2]) {
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in items.iter().flat_map(|i| i.shape.corners()) {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let (x, y) = (lo[0] - MARGIN, lo[1] - MARGIN);
    // Whole units: a size rounded apart from the viewBox leaves a see-through edge.
    let w = (hi[0] - lo[0] + 2.0 * MARGIN).ceil();
    let h = (hi[1] - lo[1] + 2.0 * MARGIN).ceil();
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}" viewBox="{x:.2} {y:.2} {w:.2} {h:.2}">"#
    );
    let _ = write!(
        s,
        r#"<rect x="{x:.2}" y="{y:.2}" width="{w:.2}" height="{h:.2}" {}/>"#,
        paint(page, "fill")
    );
    for item in items {
        match &item.shape {
            Shape::Polygon {
                points: p,
                fill,
                edge,
            } => {
                let _ = write!(
                    s,
                    r#"<polygon points="{}" {} {} stroke-width="0.6" stroke-linejoin="round"/>"#,
                    points(p),
                    paint(*fill, "fill"),
                    paint(*edge, "stroke"),
                );
            }
            Shape::Line {
                points: p,
                color,
                width,
                dashed,
            } => {
                let dash = if *dashed {
                    r#" stroke-dasharray="8 5""#
                } else {
                    ""
                };
                let _ = write!(
                    s,
                    r#"<polyline points="{}" fill="none" {} stroke-width="{width}"{dash}/>"#,
                    points(p),
                    paint(*color, "stroke"),
                );
            }
            Shape::Text {
                text,
                at,
                x_axis,
                y_axis,
                size,
                color,
                font,
            } => {
                let (family, weight) = match font {
                    Font::Text => ("Geist", 500),
                    Font::Display => ("Bricolage Grotesque Display", 600),
                    Font::Icon => ("lucide", 400),
                };
                let _ = write!(
                    s,
                    r#"<text transform="matrix({:.4} {:.4} {:.4} {:.4} {:.2} {:.2})" font-family="{family}" font-weight="{weight}" font-size="{size:.1}" text-anchor="middle" dominant-baseline="central" {}>{}</text>"#,
                    x_axis[0],
                    x_axis[1],
                    y_axis[0],
                    y_axis[1],
                    at[0],
                    at[1],
                    paint(*color, "fill"),
                    escape(text),
                );
            }
        }
    }
    s.push_str("</svg>");
    (s, [w, h])
}

fn tree(diagram: &Diagram, view: View, dark: bool) -> Result<usvg::Tree, String> {
    let board = theme::board(dark);
    let items = scene::build(diagram, view, board, &Default::default(), board.ink);
    let (svg, _) = markup(&items, board.page);
    let mut fonts = usvg::fontdb::Database::new();
    for bytes in [
        &include_bytes!("../assets/fonts/Geist-Medium.ttf")[..],
        &include_bytes!("../assets/fonts/BricolageGrotesqueDisplay-SemiBold.ttf")[..],
        lucide_icons::LUCIDE_FONT_BYTES,
    ] {
        fonts.load_font_data(bytes.to_vec());
    }
    let options = usvg::Options {
        fontdb: Arc::new(fonts),
        font_family: "Geist".into(),
        ..Default::default()
    };
    usvg::Tree::from_str(&svg, &options)
        .map_err(|e| tf!("Export impossible : {e}", "Couldn't export: {e}"))
}

pub fn svg(diagram: &Diagram, view: View, dark: bool) -> Result<String, String> {
    Ok(tree(diagram, view, dark)?.to_string(&usvg::WriteOptions::default()))
}

fn raster(diagram: &Diagram, view: View, dark: bool) -> Result<tiny_skia::Pixmap, String> {
    let tree = tree(diagram, view, dark)?;
    let size = tree.size();
    let scale = PNG_SCALE.min(PNG_MAX_SIDE / size.width().max(size.height()));
    let (w, h) = (
        (size.width() * scale).ceil() as u32,
        (size.height() * scale).ceil() as u32,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| tf!("Image trop grande.", "Image too large."))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

pub fn png(diagram: &Diagram, view: View, dark: bool) -> Result<Vec<u8>, String> {
    raster(diagram, view, dark)?
        .encode_png()
        .map_err(|e| tf!("Export impossible : {e}", "Couldn't export: {e}"))
}

/// The same picture as the PNG export, as pixels for the clipboard.
pub fn image(diagram: &Diagram, view: View, dark: bool) -> Result<ColorImage, String> {
    let pixmap = raster(diagram, view, dark)?;
    let size = [pixmap.width() as usize, pixmap.height() as usize];
    Ok(ColorImage::from_rgba_premultiplied(size, pixmap.data()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_the_example_with_text_as_paths() {
        let d = crate::example::build();
        for iso in [true, false] {
            let svg = svg(&d, View { iso }, false).unwrap();
            assert!(svg.contains("<path") && !svg.contains("<text"));
            let png = png(&d, View { iso }, true).unwrap();
            assert!(png.starts_with(b"\x89PNG"));
        }
    }

    #[test]
    fn the_clipboard_image_is_the_whole_opaque_page() {
        let image = image(&crate::example::build(), View { iso: true }, false).unwrap();
        assert!(image.width() > 500 && image.height() > 300);
        assert_eq!(image.pixels[0], theme::board(false).page);
        assert!(image.pixels.iter().all(|p| p.a() == 255));
    }

    #[test]
    fn names_cannot_inject_markup() {
        assert_eq!(escape("<a&b>\u{7}"), "&lt;a&amp;b&gt;");
    }

    /// `ISOLIX_SAMPLE=dir cargo test write_sample` writes the example as a file and as images.
    #[test]
    fn write_sample() {
        let Some(dir) = std::env::var_os("ISOLIX_SAMPLE") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let d = crate::example::build();
        std::fs::write(dir.join("example.isolix"), crate::io::to_string(&d)).unwrap();
        for (name, iso, dark) in [
            ("iso", true, false),
            ("dark", true, true),
            ("top", false, false),
        ] {
            let bytes = png(&d, View { iso }, dark).unwrap();
            std::fs::write(dir.join(format!("{name}.png")), bytes).unwrap();
        }
    }
}
