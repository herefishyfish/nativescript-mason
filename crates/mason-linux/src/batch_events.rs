//! Event callback routing and JSON serialization for `mason-linux` `MASON_BATCH_PROTOCOL v1`.

use crate::element::Element;
use crate::engine;
use crate::events;
use gtk::glib;
use gtk::glib::translate::from_glib_none;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, CString};

/// C callback invoked when an `OP_SET_EVENT_MASK`-subscribed event fires on a batch node.
/// Parameters: `(node_id, event_type_utf8, payload_json_utf8)`.
pub type BatchEventFn = extern "C" fn(u32, *const c_char, *const c_char);

#[derive(Clone, Copy)]
struct ListenerTarget {
    ctx_id: u64,
    node_id: u32,
}

thread_local! {
    static NEXT_CTX_ID: Cell<u64> = const { Cell::new(1) };
    static CALLBACKS: RefCell<HashMap<u64, BatchEventFn>> = RefCell::new(HashMap::new());
    static LISTENERS: RefCell<HashMap<i32, ListenerTarget>> = RefCell::new(HashMap::new());
}

pub(crate) fn next_ctx_id() -> u64 {
    NEXT_CTX_ID.with(|c| {
        let id = c.get();
        c.set(id.wrapping_add(1).max(1));
        id
    })
}

pub(crate) fn set_callback(ctx_id: u64, cb: Option<BatchEventFn>) {
    CALLBACKS.with(|map| {
        let mut map = map.borrow_mut();
        match cb {
            Some(f) => {
                map.insert(ctx_id, f);
            }
            None => {
                map.remove(&ctx_id);
            }
        }
    });
    if cb.is_some() {
        events::set_dispatcher(Some(dispatch_batch_event));
    }
}

pub(crate) fn register_listener(listener_id: i32, ctx_id: u64, node_id: u32) {
    LISTENERS.with(|map| {
        map.borrow_mut()
            .insert(listener_id, ListenerTarget { ctx_id, node_id });
    });
}

pub(crate) fn unregister_listener(listener_id: i32) {
    LISTENERS.with(|map| {
        map.borrow_mut().remove(&listener_id);
    });
}

pub(crate) fn unregister_context(ctx_id: u64) {
    CALLBACKS.with(|map| {
        map.borrow_mut().remove(&ctx_id);
    });
    LISTENERS.with(|map| {
        map.borrow_mut().retain(|_, target| target.ctx_id != ctx_id);
    });
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_f64(out: &mut String, v: f64) {
    if v.is_finite() {
        out.push_str(&format!("{v}"));
    } else {
        out.push('0');
    }
}

pub(crate) fn element_scroll_offset(el: &Element) -> (f64, f64) {
    let ((raw_x, raw_y), _, _) = crate::scroll::range(el);
    let x = crate::scroll::web_left(el, raw_x, false);
    (x, raw_y)
}

fn serialize_event(ev: &events::Event) -> (&'static str, String) {
    let init = ev.init();
    let raw_kind = init.kind.as_str();
    let target = ev.current_target().or_else(|| ev.target());

    let mut json = String::with_capacity(160);
    json.push_str("{\"type\":");

    if raw_kind == "mason:layout" {
        push_json_str(&mut json, "layoutChanged");
        let (x, y, w, h) = target
            .as_ref()
            .and_then(Element::node_id)
            .map(|id| {
                let l = engine::layout(id);
                (
                    l.location.x as f64,
                    l.location.y as f64,
                    l.size.width as f64,
                    l.size.height as f64,
                )
            })
            .unwrap_or((0.0, 0.0, 0.0, 0.0));
        json.push_str(",\"x\":");
        push_json_f64(&mut json, x);
        json.push_str(",\"y\":");
        push_json_f64(&mut json, y);
        json.push_str(",\"width\":");
        push_json_f64(&mut json, w);
        json.push_str(",\"height\":");
        push_json_f64(&mut json, h);
        json.push('}');
        return ("layoutChanged", json);
    }

    let emitted_kind: &'static str = match raw_kind {
        "click" => "click",
        "tap" => "tap",
        "pointerdown" => "pointerdown",
        "pointermove" => "pointermove",
        "pointerup" => "pointerup",
        "pointercancel" => "pointercancel",
        "pointerenter" | "mouseenter" => "pointerenter",
        "pointerleave" | "mouseleave" => "pointerleave",
        "wheel" => "wheel",
        "scroll" => "scroll",
        "input" => "input",
        "change" => "change",
        "focus" => "focus",
        "blur" => "blur",
        "keydown" => "keydown",
        "keyup" => "keyup",
        _ => "event",
    };

    push_json_str(&mut json, emitted_kind);
    json.push_str(",\"timeStamp\":");
    push_json_f64(&mut json, ev.time());

    match emitted_kind {
        "pointerdown" | "pointermove" | "pointerup" | "pointercancel" | "pointerenter"
        | "pointerleave" | "click" | "tap" => {
            json.push_str(&format!(",\"pointerId\":{}", init.pointer_id.max(1)));
            json.push_str(",\"pointerType\":");
            push_json_str(
                &mut json,
                if init.pointer_type.is_empty() {
                    "mouse"
                } else {
                    &init.pointer_type
                },
            );
            json.push_str(",\"isPrimary\":");
            json.push_str(if init.is_primary { "true" } else { "false" });
            let cx = if init.client_x != 0.0 || init.x == 0.0 {
                init.client_x
            } else {
                init.x
            };
            let cy = if init.client_y != 0.0 || init.y == 0.0 {
                init.client_y
            } else {
                init.y
            };
            json.push_str(",\"clientX\":");
            push_json_f64(&mut json, cx);
            json.push_str(",\"clientY\":");
            push_json_f64(&mut json, cy);
            json.push_str(",\"offsetX\":");
            push_json_f64(&mut json, init.offset_x);
            json.push_str(",\"offsetY\":");
            push_json_f64(&mut json, init.offset_y);
            json.push_str(&format!(",\"button\":{}", init.button.max(0)));
            json.push_str(&format!(",\"buttons\":{}", init.buttons));
            json.push_str(",\"pressure\":");
            push_json_f64(&mut json, init.pressure);
            json.push_str(&format!(
                ",\"ctrlKey\":{},\"shiftKey\":{},\"altKey\":{},\"metaKey\":{}",
                init.ctrl, init.shift, init.alt, init.meta
            ));
        }
        "wheel" => {
            json.push_str(",\"deltaX\":");
            push_json_f64(&mut json, init.x);
            json.push_str(",\"deltaY\":");
            push_json_f64(&mut json, init.y);
            json.push_str(&format!(
                ",\"ctrlKey\":{},\"shiftKey\":{},\"altKey\":{},\"metaKey\":{}",
                init.ctrl, init.shift, init.alt, init.meta
            ));
        }
        "scroll" => {
            let (sx, sy) = target
                .as_ref()
                .map(element_scroll_offset)
                .unwrap_or((0.0, 0.0));
            json.push_str(",\"scrollX\":");
            push_json_f64(&mut json, sx);
            json.push_str(",\"scrollY\":");
            push_json_f64(&mut json, sy);
            json.push_str(",\"scrollLeft\":");
            push_json_f64(&mut json, sx);
            json.push_str(",\"scrollTop\":");
            push_json_f64(&mut json, sy);
        }
        "input" | "change" => {
            let val = target
                .as_ref()
                .filter(|el| el.input_state().is_some())
                .map(crate::input::value)
                .unwrap_or_else(|| init.data.clone());
            json.push_str(",\"value\":");
            push_json_str(&mut json, &val);
            if let Some(el) = target.as_ref() {
                if let Some(state) = el.input_state().as_ref() {
                    json.push_str(",\"checked\":");
                    json.push_str(if state.checked.get() { "true" } else { "false" });
                }
            }
            if !init.data.is_empty() {
                json.push_str(",\"data\":");
                push_json_str(&mut json, &init.data);
            }
            if !init.input_type.is_empty() {
                json.push_str(",\"inputType\":");
                push_json_str(&mut json, &init.input_type);
            }
        }
        "keydown" | "keyup" => {
            json.push_str(",\"key\":");
            push_json_str(&mut json, &init.key);
            json.push_str(",\"code\":");
            push_json_str(&mut json, &init.code);
            json.push_str(&format!(
                ",\"repeat\":{},\"ctrlKey\":{},\"shiftKey\":{},\"altKey\":{},\"metaKey\":{}",
                init.repeat, init.ctrl, init.shift, init.alt, init.meta
            ));
        }
        _ => {}
    }

    json.push('}');
    (emitted_kind, json)
}

extern "C" fn dispatch_batch_event(listener_id: i32, ev_ptr: *mut glib::gobject_ffi::GObject) {
    if ev_ptr.is_null() {
        return;
    }
    let Some(target) = LISTENERS.with(|map| map.borrow().get(&listener_id).copied()) else {
        return;
    };
    let Some(cb) = CALLBACKS.with(|map| map.borrow().get(&target.ctx_id).copied()) else {
        return;
    };
    let obj: glib::Object = unsafe { from_glib_none(ev_ptr) };
    let Ok(ev) = obj.downcast::<events::Event>() else {
        return;
    };
    let (event_type, json) = serialize_event(&ev);
    let Ok(type_c) = CString::new(event_type) else {
        return;
    };
    let clean_json = json.replace('\0', "");
    let Ok(json_c) = CString::new(clean_json) else {
        return;
    };
    cb(target.node_id, type_c.as_ptr(), json_c.as_ptr());
}
