//! `MASON_BATCH_PROTOCOL v1` executor for `mason-linux` (GTK4).
//!
//! Decodes batches with [`mason_core::batch::BatchIter`] and applies all 15 opcodes directly
//! against GTK4 [`Element`] / [`gtk::ScrolledWindow`] / [`TextNode`] / foreign widgets without
//! per-property JS-to-C FFI crossings.

use crate::content;
use crate::element::{foreign_leaf, Element, Kind, LAYOUT_KEYS};
use crate::engine::{self, mason};
use crate::events;
use crate::textnode::TextNode;
use gtk::glib;
use gtk::prelude::*;
use mason_core::batch::{
    commit_state_u128, BatchCmd, BatchIter, BatchNodeKind, EVENT_MASK_FOCUS_BLUR,
    EVENT_MASK_HOVER, EVENT_MASK_INPUT_CHANGE, EVENT_MASK_KEY, EVENT_MASK_LAYOUT,
    EVENT_MASK_POINTER, EVENT_MASK_SCROLL, EVENT_MASK_TAP_CLICK, INPUT_PROP_CHECKED,
    INPUT_PROP_DISABLED, INPUT_PROP_FOCUS, INPUT_PROP_MAX_LENGTH, INPUT_PROP_MULTILINE,
    INPUT_PROP_PLACEHOLDER, INPUT_PROP_READONLY, INPUT_PROP_SECURE, INPUT_PROP_VALUE,
    NODE_FLAG_ANONYMOUS, SCROLL_FLAG_SHOW_INDICATOR, SCROLL_FLAG_X, SCROLL_FLAG_Y,
};
use mason_core::style::StyleKeys;
use mason_core::AvailableSpace;
use std::collections::HashMap;

enum BatchEntry {
    Element(Element),
    Scroll {
        window: gtk::ScrolledWindow,
        content: Element,
    },
    TextNode(TextNode),
    Foreign(gtk::Widget),
}

impl BatchEntry {
    fn widget(&self) -> Option<gtk::Widget> {
        match self {
            Self::Element(el) => Some(el.clone().upcast()),
            Self::Scroll { window, .. } => Some(window.clone().upcast()),
            Self::TextNode(_) => None,
            Self::Foreign(w) => Some(w.clone()),
        }
    }

    fn element(&self) -> Option<&Element> {
        match self {
            Self::Element(el) => Some(el),
            Self::Scroll { content, .. } => Some(content),
            _ => None,
        }
    }

    fn object(&self) -> glib::Object {
        match self {
            Self::Element(el) => el.clone().upcast(),
            Self::Scroll { window, .. } => window.clone().upcast(),
            Self::TextNode(tn) => tn.clone().upcast(),
            Self::Foreign(w) => w.clone().upcast(),
        }
    }
}

/// Stateful node table for executing `MASON_BATCH_PROTOCOL v1` batches on the GTK main thread.
#[derive(Default)]
pub struct BatchContext {
    nodes: HashMap<u32, BatchEntry>,
    /// Installed listener `(event_name, listener_id)` per node for `OP_SET_EVENT_MASK`.
    event_listeners: HashMap<u32, (u32, Vec<(&'static str, i32)>)>,
}

const EVENT_MASK_GROUPS: [(u32, &[&str]); 8] = [
    (EVENT_MASK_TAP_CLICK, &["click", "tap"]),
    (EVENT_MASK_POINTER, &["pointerdown", "pointermove", "pointerup", "pointercancel"]),
    (EVENT_MASK_HOVER, &["mouseenter", "mouseleave"]),
    (EVENT_MASK_INPUT_CHANGE, &["input", "change"]),
    (EVENT_MASK_FOCUS_BLUR, &["focus", "blur"]),
    (EVENT_MASK_SCROLL, &["scroll"]),
    (EVENT_MASK_LAYOUT, &["mason:layout"]),
    (EVENT_MASK_KEY, &["keydown", "keyup"]),
];

fn aria_prop_name(prop_id: u16) -> Option<&'static str> {
    match prop_id {
        1 => Some("aria-label"),
        2 => Some("role"),
        3 => Some("aria-hidden"),
        4 => Some("aria-description"),
        5 => Some("aria-live"),
        6 => Some("aria-expanded"),
        7 => Some("aria-selected"),
        8 => Some("aria-checked"),
        9 => Some("aria-disabled"),
        10 => Some("aria-valuenow"),
        11 => Some("aria-valuetext"),
        12 => Some("aria-valuemin"),
        13 => Some("aria-valuemax"),
        14 => Some("aria-required"),
        15 => Some("aria-invalid"),
        _ => None,
    }
}

impl BatchContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn widget(&self, node_id: u32) -> Option<gtk::Widget> {
        self.nodes.get(&node_id).and_then(BatchEntry::widget)
    }

    pub fn register_foreign(&mut self, node_id: u32, widget: gtk::Widget) {
        let _ = foreign_leaf(&widget);
        self.nodes.insert(node_id, BatchEntry::Foreign(widget));
    }

    /// Returns `(x, y, width, height)` for `node_id` from its latest Mason layout.
    pub fn get_rect(&self, node_id: u32) -> Option<[f32; 4]> {
        let entry = self.nodes.get(&node_id)?;
        let id = match entry {
            BatchEntry::Element(el) | BatchEntry::Scroll { content: el, .. } => el.node_id()?,
            BatchEntry::Foreign(w) => foreign_leaf(w).id(),
            BatchEntry::TextNode(_) => return None,
        };
        let l = engine::layout(id);
        Some([l.location.x, l.location.y, l.size.width, l.size.height])
    }

    /// Decodes and executes a `MASON_BATCH_PROTOCOL v1` command buffer.
    ///
    /// Returns the number of commands executed on success, or a negative error code on failure.
    pub fn exec(&mut self, cmds: &[u8], strings: &[u8]) -> i32 {
        let iter = match BatchIter::new(cmds, strings) {
            Ok(it) => it,
            Err(_) => return -1,
        };

        let mut count: i32 = 0;
        for item in iter {
            let cmd = match item {
                Ok(c) => c,
                Err(_) => return -2,
            };
            self.apply(cmd);
            count = count.saturating_add(1);
        }
        count
    }

    fn apply(&mut self, cmd: BatchCmd<'_>) {
        match cmd {
            BatchCmd::CreateNode {
                node_id,
                kind,
                subkind,
                node_flags,
                ..
            } => self.op_create_node(node_id, kind, subkind, node_flags),

            BatchCmd::DestroyNode { node_id } => self.op_destroy_node(node_id),

            BatchCmd::InsertChild {
                node_id,
                child_id,
                index,
            } => {
                let Some(parent_el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
                    return;
                };
                let Some(child_obj) = self.nodes.get(&child_id).map(BatchEntry::object) else {
                    return;
                };
                content::insert(&parent_el, &child_obj, index);
            }

            BatchCmd::RemoveChild { node_id, child_id } => {
                let Some(parent_el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
                    return;
                };
                let Some(child_obj) = self.nodes.get(&child_id).map(BatchEntry::object) else {
                    return;
                };
                content::remove(&parent_el, &child_obj);
            }

            BatchCmd::WriteStyleBytes {
                node_id,
                style_offset,
                bytes,
            } => {
                let Some(entry) = self.nodes.get(&node_id) else {
                    return;
                };
                let buf = match entry {
                    BatchEntry::Element(el) | BatchEntry::Scroll { content: el, .. } => {
                        engine::style_mut(&el.node())
                    }
                    BatchEntry::Foreign(w) => engine::style_mut(&foreign_leaf(w)),
                    BatchEntry::TextNode(_) => return,
                };
                let start = style_offset as usize;
                let end = start + bytes.len();
                if end <= buf.len() {
                    buf[start..end].copy_from_slice(bytes);
                }
            }

            BatchCmd::CommitStyle {
                node_id,
                state_low_lo,
                state_low_hi,
                state_high_lo,
                state_high_hi,
            } => {
                let dirty = commit_state_u128(state_low_lo, state_low_hi, state_high_lo, state_high_hi);
                match self.nodes.get(&node_id) {
                    Some(BatchEntry::Element(el) | BatchEntry::Scroll { content: el, .. }) => {
                        el.style_synced(dirty);
                    }
                    Some(BatchEntry::Foreign(w)) => {
                        if dirty & LAYOUT_KEYS != 0 {
                            let leaf = foreign_leaf(w);
                            mason().mark_dirty(leaf.id());
                            content::foreign_synced(w);
                            if let Some(parent) = Element::mason_parent(w) {
                                parent.invalidate_layout();
                            }
                        }
                    }
                    _ => {}
                }
            }

            BatchCmd::ApplyCssDecls { node_id, decls } => self.op_apply_css_decls(node_id, decls),

            BatchCmd::SetText { node_id, text } => match self.nodes.get(&node_id) {
                Some(BatchEntry::TextNode(tn)) => tn.set_data(text),
                Some(BatchEntry::Element(el)) if el.kind().is_text() => {
                    crate::text::set_content(el, text);
                }
                _ => {}
            },

            BatchCmd::SetImageSrc { node_id, src } => {
                if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                    crate::image::set_source(el, src);
                }
            }

            BatchCmd::SetScrollOptions {
                node_id,
                apply_scroll_to,
                scroll_flags,
                scroll_x,
                scroll_y,
            } => self.op_set_scroll_options(node_id, apply_scroll_to, scroll_flags, scroll_x, scroll_y),

            BatchCmd::SetInputProp {
                node_id,
                prop_id,
                int_val,
                str_val,
            } => self.op_set_input_prop(node_id, prop_id, int_val, str_val),

            BatchCmd::SetEventMask {
                node_id,
                event_mask,
            } => self.op_set_event_mask(node_id, event_mask),

            BatchCmd::LayoutRoot {
                node_id,
                avail_width,
                avail_height,
                dpi_scale: _,
            } => {
                if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                    let w = if avail_width < 0.0 || !avail_width.is_finite() {
                        AvailableSpace::MaxContent
                    } else {
                        AvailableSpace::Definite(avail_width)
                    };
                    let h = if avail_height < 0.0 || !avail_height.is_finite() {
                        AvailableSpace::MaxContent
                    } else {
                        AvailableSpace::Definite(avail_height)
                    };
                    el.compute(w, h);
                }
            }

            BatchCmd::SetPseudoState {
                node_id,
                pseudo_mask,
            } => self.op_set_pseudo_state(node_id, pseudo_mask),

            BatchCmd::SetAria {
                node_id,
                prop_id,
                value,
            } => {
                if let (Some(el), Some(name)) = (
                    self.nodes.get(&node_id).and_then(BatchEntry::element),
                    aria_prop_name(prop_id),
                ) {
                    crate::aria::set(el, name, value);
                }
            }
        }
    }

    fn op_create_node(&mut self, node_id: u32, kind: u8, subkind: u8, node_flags: u16) {
        let Some(kind) = BatchNodeKind::from_u8(kind) else {
            return;
        };
        let entry = match kind {
            BatchNodeKind::View => BatchEntry::Element(Element::new(Kind::View)),
            BatchNodeKind::Text => {
                let el = Element::new(Kind::Text);
                if (node_flags & NODE_FLAG_ANONYMOUS) != 0 {
                    if let Some(s) = el.text_state_mut().as_mut() {
                        s.is_anonymous = true;
                    }
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::TextNode => BatchEntry::TextNode(TextNode::new()),
            BatchNodeKind::Image => BatchEntry::Element(Element::new(Kind::Image)),
            BatchNodeKind::Scroll => {
                let content = Element::new(Kind::View);
                let window = crate::ffi::create_scroll_window(content.upcast_ref());
                BatchEntry::Scroll { window, content }
            }
            BatchNodeKind::Button => BatchEntry::Element(Element::new(Kind::Button)),
            BatchNodeKind::Input => {
                let el = Element::new(Kind::Input);
                if subkind != 0 {
                    crate::input::set_kind(&el, subkind as i32);
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::TextArea => BatchEntry::Element(Element::new(Kind::TextArea)),
            BatchNodeKind::List => {
                let el = Element::new(Kind::List);
                if subkind != 0 {
                    el.set_list_ordered(true);
                }
                BatchEntry::Element(el)
            }
            BatchNodeKind::Li => BatchEntry::Element(Element::new(Kind::Li)),
            BatchNodeKind::Br => BatchEntry::Element(Element::new(Kind::Br)),
            BatchNodeKind::Foreign => {
                // Foreign widgets are attached via `mason_linux_batch_register_foreign`.
                return;
            }
        };
        self.nodes.insert(node_id, entry);
    }

    fn op_destroy_node(&mut self, node_id: u32) {
        if let Some((_, listeners)) = self.event_listeners.remove(&node_id) {
            if let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) {
                for (name, id) in listeners {
                    events::remove_listener(el, name, id);
                }
            }
        }
        if let Some(entry) = self.nodes.remove(&node_id) {
            if let Some(w) = entry.widget() {
                Element::release_widget(&w);
            }
        }
    }

    fn op_apply_css_decls(&self, node_id: u32, decls: &str) {
        use mason_core::css::box_values::BoxBasis;
        use mason_core::css::declarations::apply_block;
        use mason_core::css::filter::LengthBasis;

        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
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
        let buf = engine::style_mut(&el.node());
        let at = StyleKeys::FONT_COLOR as usize;
        let current = buf
            .get(at..at + 4)
            .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
        let current = if current == 0 { 0xff00_0000 } else { current };
        let basis = BoxBasis {
            lengths: LengthBasis { em, rem: 16.0, viewport },
            scale: 1.0,
        };
        let applied = apply_block(decls, &basis, current, buf);
        if applied.state != 0 {
            el.style_synced(applied.state);
        }
        for (prop, value) in &applied.rest {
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
            }
        }
    }

    fn op_set_scroll_options(
        &self,
        node_id: u32,
        apply_scroll_to: bool,
        scroll_flags: u32,
        scroll_x: f32,
        scroll_y: f32,
    ) {
        let Some(entry) = self.nodes.get(&node_id) else {
            return;
        };
        match entry {
            BatchEntry::Scroll { window, content } => {
                #[cfg(not(target_env = "ohos"))]
                {
                    let sx = (scroll_flags & SCROLL_FLAG_X) != 0;
                    let sy = (scroll_flags & SCROLL_FLAG_Y) != 0;
                    let show_ind = (scroll_flags & SCROLL_FLAG_SHOW_INDICATOR) != 0;
                    let active_policy = if show_ind {
                        gtk::PolicyType::Automatic
                    } else {
                        gtk::PolicyType::External
                    };
                    window.set_policy(
                        if sx { active_policy } else { gtk::PolicyType::Never },
                        if sy { active_policy } else { gtk::PolicyType::Never },
                    );
                }
                #[cfg(target_env = "ohos")]
                let _ = (window, scroll_flags);
                if apply_scroll_to {
                    content.flush_layout();
                    let left = crate::scroll::web_left(content, scroll_x as f64, true);
                    crate::scroll::web_scroll_to(content, left, scroll_y as f64, false, false);
                }
            }
            BatchEntry::Element(el) => {
                if apply_scroll_to {
                    el.flush_layout();
                    let left = crate::scroll::web_left(el, scroll_x as f64, true);
                    crate::scroll::web_scroll_to(el, left, scroll_y as f64, false, false);
                }
            }
            _ => {}
        }
    }

    fn op_set_input_prop(&self, node_id: u32, prop_id: u16, int_val: u16, str_val: &str) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
        match prop_id {
            INPUT_PROP_VALUE => crate::input::set_value(el, str_val),
            INPUT_PROP_PLACEHOLDER => crate::input::set_placeholder(el, str_val),
            INPUT_PROP_DISABLED => el.set_sensitive(int_val == 0),
            INPUT_PROP_READONLY => crate::input::set_read_only(el, int_val != 0),
            INPUT_PROP_SECURE => {
                let kind = if int_val != 0 {
                    crate::controls::PASSWORD
                } else {
                    crate::controls::TEXT
                };
                crate::input::set_kind(el, kind);
            }
            INPUT_PROP_MULTILINE => {}
            INPUT_PROP_MAX_LENGTH => crate::input::set_int(el, "max", int_val as i32),
            INPUT_PROP_CHECKED => crate::input::set_checked(el, int_val != 0),
            INPUT_PROP_FOCUS => {
                if int_val != 0 {
                    if el.input_state().is_some() {
                        crate::input::focus(el);
                    } else {
                        crate::focus::focus(el);
                    }
                } else {
                    crate::focus::blur(el);
                }
            }
            _ => {}
        }
    }

    fn op_set_event_mask(&mut self, node_id: u32, event_mask: u32) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element).cloned() else {
            return;
        };
        if let Some((prev_mask, _)) = self.event_listeners.get(&node_id) {
            if *prev_mask == event_mask {
                return;
            }
        }
        if let Some((_, old)) = self.event_listeners.remove(&node_id) {
            for (name, id) in old {
                events::remove_listener(&el, name, id);
            }
        }
        if event_mask == 0 {
            return;
        }
        let mut installed = Vec::new();
        for &(bit, names) in &EVENT_MASK_GROUPS {
            if (event_mask & bit) != 0 {
                for &name in names {
                    let id = events::add_listener(&el, name);
                    if id != 0 {
                        installed.push((name, id));
                    }
                }
            }
        }
        self.event_listeners.insert(node_id, (event_mask, installed));
    }

    fn op_set_pseudo_state(&self, node_id: u32, pseudo_mask: u16) {
        let Some(el) = self.nodes.get(&node_id).and_then(BatchEntry::element) else {
            return;
        };
        let Some(id) = el.node_id() else {
            return;
        };
        let (ptr, len) = mason().node_state_data_raw_mut(id);
        if !ptr.is_null() && len >= 5 {
            unsafe {
                let slice = std::slice::from_raw_parts_mut(ptr, len);
                let prev = u16::from_le_bytes([slice[3], slice[4]]);
                if prev != pseudo_mask {
                    let bytes = pseudo_mask.to_le_bytes();
                    slice[3] = bytes[0];
                    slice[4] = bytes[1];
                    mason().mark_dirty(id);
                    el.queue_draw();
                }
            }
        }
    }
}
