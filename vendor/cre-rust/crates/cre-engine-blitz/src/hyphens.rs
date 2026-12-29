//! Hyphens at the ends of lines that break a word. The layout text has none, so they are added while painting.

use super::{BlitzDocument, BlitzNode, PositionedLayoutItem, Scene};
use anyrender::{Glyph, recording::RenderCommand};

/// A hyphen to draw after a glyph, in document coordinates.
struct Hyphen {
    x: f64,
    y: f64,
    /// How far after the last glyph's start it goes.
    advance: f64,
    glyph: u32,
}

fn hyphen_glyph(font: &super::FontData) -> Option<u32> {
    use skrifa::MetadataProvider as _;
    let face = skrifa::FontRef::from_index(font.data.as_ref(), font.index).ok()?;
    let letters = face.charmap();
    letters.map('\u{2010}').or_else(|| letters.map('-')).map(|glyph| glyph.to_u32())
}

fn collect(node: BlitzNode<'_>, top: f64, bottom: f64, out: &mut Vec<Hyphen>) {
    if let Some(inline_layout) = node.0.element_data().and_then(|element| element.inline_layout_data.as_deref()) {
        let root_layout = node.0.unrounded_layout();
        let inset = root_layout.padding + root_layout.border;
        let origin_y = inset.top + inline_layout.block_offset;
        for line in inline_layout.layout.lines() {
            let at = |x: f32, y: f32| node.0.absolute_position(inset.left + x, origin_y + y);
            let line_top = f64::from(at(0.0, line.metrics().block_min_coord).y);
            let line_bottom = f64::from(at(0.0, line.metrics().block_max_coord).y);
            if line_bottom < top || line_top > bottom || !parley_web::is_break(&inline_layout.text, line.text_range().end) {
                continue;
            }
            let last = line.items().filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(run) => {
                    let end = run.positioned_glyphs().last()?;
                    Some((end.x, end.y, run.offset() + run.advance(), hyphen_glyph(run.run().font())?))
                }
                _ => None,
            });
            if let Some((x, y, end, glyph)) = last.last() {
                let place = at(x, y);
                out.push(Hyphen { x: place.x.into(), y: place.y.into(), advance: (end - x).into(), glyph });
            }
        }
    }
    if let Some(children) = node.0.layout_children.borrow().as_ref() {
        for child in children.iter() {
            collect(BlitzNode::new(node.0.with(*child)), top, bottom, out);
        }
    }
}

/// Adds hyphens to the runs of glyphs they follow, so they look the same.
pub(crate) fn add(doc: &BlitzDocument, scene: &mut Scene, height: f64) {
    let scale = f64::from(doc.viewport().scale());
    let scroll = doc.viewport_scroll();
    let mut hyphens = Vec::new();
    collect(BlitzNode::new(doc.root_element()), scroll.y, scroll.y + height / scale, &mut hyphens);
    if hyphens.is_empty() {
        return;
    }
    for command in &mut scene.commands {
        let RenderCommand::GlyphRun(run) = command else { continue };
        let Some(last) = run.glyphs.last().copied() else { continue };
        let place = run.transform * kurbo::Point::new(last.x.into(), last.y.into());
        let found = hyphens.iter().find(|hyphen| {
            let (x, y) = ((hyphen.x - scroll.x) * scale, (hyphen.y - scroll.y) * scale);
            (place.x - x).abs() < 1.0 && (place.y - y).abs() < 1.0
        });
        if let Some(hyphen) = found {
            let run_scale = run.transform.as_coeffs()[0].abs().max(0.01);
            let x = last.x + (hyphen.advance * scale / run_scale) as f32;
            run.glyphs.push(Glyph { id: hyphen.glyph, x, y: last.y });
        }
    }
}
