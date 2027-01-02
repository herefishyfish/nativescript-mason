//! CSS declaration block & rest-property application for `mason-linux` `MASON_BATCH_PROTOCOL v1`.

use crate::content;
use crate::element::Element;
use crate::engine::{self, mason};
use gtk::prelude::*;
use mason_core::css::background::BgProperty;
use mason_core::css::box_values::BoxBasis;
use mason_core::css::buffer_keys::color_flag;
use mason_core::css::declarations::apply_block;
use mason_core::css::filter::LengthBasis;
use mason_core::style::{StateKeys, StyleKeys};

#[inline]
fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
    buf.get(offset..offset + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn parse_opacity(value: &str) -> Option<f64> {
    let trimmed = value.trim();
    let v = if let Some(pct) = trimmed.strip_suffix('%') {
        pct.trim().parse::<f64>().ok()? / 100.0
    } else {
        trimmed.parse::<f64>().ok()?
    };
    v.is_finite().then(|| v.clamp(0.0, 1.0))
}

pub(crate) fn apply_css_decls(el: &Element, decls: &str) {
    let viewport = if decls.contains('v') {
        el.root()
            .map_or((0.0, 0.0), |r| (r.width() as f32, r.height() as f32))
    } else {
        (0.0, 0.0)
    };
    let em = if decls.contains("em") {
        crate::text::resolve_style(el).size
    } else {
        16.0
    };
    let rem = 16.0;
    let buf = engine::style_mut(&el.node());
    let current = read_u32_le(buf, StyleKeys::FONT_COLOR as usize);
    let current = if current == 0 { 0xff00_0000 } else { current };
    let basis = BoxBasis {
        lengths: LengthBasis { em, rem, viewport },
        scale: 1.0,
    };
    let applied = apply_block(decls, &basis, current, buf);
    if applied.state != 0 {
        el.style_synced(applied.state);
    }
    let resolved_color = {
        let c = read_u32_le(engine::style(&el.node()), StyleKeys::FONT_COLOR as usize);
        if c == 0 { current } else { c }
    };
    let mut mask_lh = mason_core::css::mask::MaskLonghands::default();
    let mut has_mask_prop = false;
    let mut has_grid_prop = false;
    for (prop, value) in &applied.rest {
        if assign_mask_longhand(&mut mask_lh, prop, value) {
            has_mask_prop = true;
        } else if apply_grid_css_prop(el, prop, value) {
            has_grid_prop = true;
        } else {
            apply_rest_css_prop(el, prop, value, resolved_color, em, rem);
        }
    }
    if has_mask_prop {
        crate::mask::apply_mask_longhands(el, &mask_lh);
    }
    if has_grid_prop {
        el.invalidate_layout();
    }
}

fn apply_rest_css_prop(
    el: &Element,
    prop: &str,
    value: &str,
    current_color: u32,
    em: f32,
    rem: f32,
) {
    if prop.eq_ignore_ascii_case("font-family") {
        if el.input_state().is_some() {
            crate::input::set_font_family(el, value);
        } else {
            if el.kind().is_text() {
                crate::text::set_font_family(el, value);
            }
            content::set_font_family(el, value);
        }
    } else if prop.eq_ignore_ascii_case("cursor") {
        crate::hover::set_cursor(el, value);
    } else if prop.eq_ignore_ascii_case("opacity") {
        if let Some(op) = parse_opacity(value) {
            el.set_opacity(op);
            el.queue_draw();
        }
    } else if prop.eq_ignore_ascii_case("pointer-events") {
        let pe = if value.trim().eq_ignore_ascii_case("none") { 1 } else { 0 };
        el.set_pointer_events(pe);
    } else if prop.eq_ignore_ascii_case("background-color") {
        if let Some(c) = mason_core::css::color::parse_color_str(value) {
            let argb = match c {
                mason_core::css::color::CssColor::Argb(v) => v,
                mason_core::css::color::CssColor::CurrentColor => current_color,
            };
            let buf = engine::style_mut(&el.node());
            let at = StyleKeys::BACKGROUND_COLOR as usize;
            if at + 4 <= buf.len() {
                buf[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                el.style_synced(StateKeys::BACKGROUND_COLOR.bits());
            }
        }
    } else if let Some(bg_prop) = background_prop_from_name(prop) {
        if let Some((flags, color)) = crate::ffi::apply_background_prop(el, bg_prop, value) {
            if bg_prop == BgProperty::Shorthand {
                let argb = if flags & color_flag::SET as u32 == 0 {
                    0
                } else if flags & color_flag::CURRENT_COLOR as u32 != 0 {
                    current_color
                } else {
                    color
                };
                let buf = engine::style_mut(&el.node());
                let at = StyleKeys::BACKGROUND_COLOR as usize;
                if at + 4 <= buf.len() {
                    buf[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                    el.style_synced(StateKeys::BACKGROUND_COLOR.bits());
                }
            }
        }
    } else if prop.eq_ignore_ascii_case("box-shadow") {
        crate::ffi::apply_box_shadow(el, value, current_color, em, rem);
    } else if prop.eq_ignore_ascii_case("text-shadow") {
        crate::ffi::apply_text_shadow(el, value, current_color, em, rem);
    } else if prop.eq_ignore_ascii_case("filter") {
        crate::ffi::apply_filter(el, value, false, current_color, em, rem);
    } else if prop.eq_ignore_ascii_case("backdrop-filter") {
        crate::ffi::apply_filter(el, value, true, current_color, em, rem);
    } else if prop.eq_ignore_ascii_case("transform") {
        let (w, h) = el.layout_size();
        crate::ffi::apply_transform(el, value, w as f64, h as f64, em, rem);
    } else if prop.eq_ignore_ascii_case("clip-path") {
        crate::mask::apply_clip_path(el, value);
    } else if prop.eq_ignore_ascii_case("caret-color") {
        let trimmed = value.trim();
        if trimmed.eq_ignore_ascii_case("auto") {
            let buf = engine::style_mut(&el.node());
            buf[StyleKeys::CARET_COLOR_STATE as usize] = 0;
            crate::input::set_caret_color(el, None);
            el.style_synced(StateKeys::CARET_COLOR.bits());
        } else if let Some(c) = mason_core::css::color::parse_color_str(trimmed) {
            let argb = match c {
                mason_core::css::color::CssColor::Argb(v) => v,
                mason_core::css::color::CssColor::CurrentColor => current_color,
            };
            let buf = engine::style_mut(&el.node());
            let at = StyleKeys::CARET_COLOR as usize;
            if at + 4 <= buf.len() {
                buf[at..at + 4].copy_from_slice(&argb.to_le_bytes());
                buf[StyleKeys::CARET_COLOR_STATE as usize] = 1;
            }
            crate::input::set_caret_color(el, Some(argb));
            el.style_synced(StateKeys::CARET_COLOR.bits());
        }
    } else if prop.eq_ignore_ascii_case("line-clamp")
        || prop.eq_ignore_ascii_case("-webkit-line-clamp")
    {
        let trimmed = value.trim();
        let parsed = if trimmed.eq_ignore_ascii_case("none") {
            Some(0i32)
        } else {
            trimmed.parse::<i32>().ok().map(|n| n.max(0))
        };
        if let Some(lines) = parsed {
            let buf = engine::style_mut(&el.node());
            let at = StyleKeys::LINE_CLAMP as usize;
            if at + 4 <= buf.len() {
                buf[at..at + 4].copy_from_slice(&lines.to_le_bytes());
                buf[StyleKeys::LINE_CLAMP_STATE as usize] = u8::from(lines > 0);
                el.style_synced(StateKeys::LINE_CLAMP.bits());
            }
        }
    }
}

fn background_prop_from_name(prop: &str) -> Option<BgProperty> {
    if prop.eq_ignore_ascii_case("background") {
        Some(BgProperty::Shorthand)
    } else if prop.eq_ignore_ascii_case("background-image") {
        Some(BgProperty::Image)
    } else if prop.eq_ignore_ascii_case("background-size") {
        Some(BgProperty::Size)
    } else if prop.eq_ignore_ascii_case("background-position") {
        Some(BgProperty::Position)
    } else if prop.eq_ignore_ascii_case("background-repeat") {
        Some(BgProperty::Repeat)
    } else if prop.eq_ignore_ascii_case("background-origin") {
        Some(BgProperty::Origin)
    } else if prop.eq_ignore_ascii_case("background-clip") {
        Some(BgProperty::Clip)
    } else if prop.eq_ignore_ascii_case("background-attachment") {
        Some(BgProperty::Attachment)
    } else {
        None
    }
}

fn assign_mask_longhand<'a>(
    lh: &mut mason_core::css::mask::MaskLonghands<'a>,
    prop: &str,
    value: &'a str,
) -> bool {
    if prop.eq_ignore_ascii_case("mask")
        || prop.eq_ignore_ascii_case("mask-image")
        || prop.eq_ignore_ascii_case("-webkit-mask")
        || prop.eq_ignore_ascii_case("-webkit-mask-image")
    {
        lh.image = value;
    } else if prop.eq_ignore_ascii_case("mask-size") || prop.eq_ignore_ascii_case("-webkit-mask-size") {
        lh.size = value;
    } else if prop.eq_ignore_ascii_case("mask-position") || prop.eq_ignore_ascii_case("-webkit-mask-position") {
        lh.position = value;
    } else if prop.eq_ignore_ascii_case("mask-repeat") || prop.eq_ignore_ascii_case("-webkit-mask-repeat") {
        lh.repeat = value;
    } else if prop.eq_ignore_ascii_case("mask-origin") || prop.eq_ignore_ascii_case("-webkit-mask-origin") {
        lh.origin = value;
    } else if prop.eq_ignore_ascii_case("mask-clip") || prop.eq_ignore_ascii_case("-webkit-mask-clip") {
        lh.clip = value;
    } else if prop.eq_ignore_ascii_case("mask-mode") {
        lh.mode = value;
    } else if prop.eq_ignore_ascii_case("mask-composite") {
        lh.composite = value;
    } else {
        return false;
    }
    true
}

fn apply_grid_css_prop(el: &Element, prop: &str, value: &str) -> bool {
    let Some(id) = el.node_id() else {
        return false;
    };
    let mut handled = true;
    mason().with_style_mut(id, |style| {
        if prop.eq_ignore_ascii_case("grid-template-columns") {
            style.set_grid_template_columns_css(value);
        } else if prop.eq_ignore_ascii_case("grid-template-rows") {
            style.set_grid_template_rows_css(value);
        } else if prop.eq_ignore_ascii_case("grid-template-areas") {
            style.set_grid_template_areas_css(value);
        } else if prop.eq_ignore_ascii_case("grid-auto-rows") {
            style.set_grid_auto_rows_css(value);
        } else if prop.eq_ignore_ascii_case("grid-auto-columns") {
            style.set_grid_auto_columns_css(value);
        } else if prop.eq_ignore_ascii_case("grid-area") {
            if !value.trim().is_empty() {
                style.set_grid_area(value);
            }
        } else if prop.eq_ignore_ascii_case("grid-column") {
            style.set_grid_column_css(value);
        } else if prop.eq_ignore_ascii_case("grid-column-start") {
            style.set_grid_column_start_css(value);
        } else if prop.eq_ignore_ascii_case("grid-column-end") {
            style.set_grid_column_end_css(value);
        } else if prop.eq_ignore_ascii_case("grid-row") {
            style.set_grid_row_css(value);
        } else if prop.eq_ignore_ascii_case("grid-row-start") {
            style.set_grid_row_start_css(value);
        } else if prop.eq_ignore_ascii_case("grid-row-end") {
            style.set_grid_row_end_css(value);
        } else {
            handled = false;
        }
    });
    handled
}
