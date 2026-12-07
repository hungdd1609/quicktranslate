use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use objc2_app_kit::NSWorkspace;
use tauri::{AppHandle, Emitter, Manager};

use crate::clipboard_guard::{
    restore_clipboard_snapshot, snapshot_clipboard, ClipboardBackend, TauriClipboardBackend,
};
use crate::input_watcher::{
    is_non_printable_macos_keycode, should_ignore_leading_char, InputWatcherState,
    ACTIVATION_BUFFER_MS,
};
use crate::orchestrator;

type CGEventSourceRef = *mut c_void;
type CGEventRef = *mut c_void;
type CGEventTapProxy = *mut c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CFStringRef = *const c_void;
type CFTypeRef = *const c_void;
type CFBooleanRef = *const c_void;
type AXUIElementRef = *mut c_void;

type CGEventTapCallBack = extern "C" fn(
    proxy: CGEventTapProxy,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct CFRange {
    location: isize,
    length: isize,
}

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_SESSION_EVENT_TAP: u32 = 1;
const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;

const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_KEY_DOWN: u32 = 10;
const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;

const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
const K_CG_MOUSE_EVENT_CLICK_STATE: u32 = 1;
const K_CG_EVENT_SOURCE_STATE_PRIVATE: i32 = -1;
const K_VK_ANSI_C: u16 = 0x08;
const K_CG_EVENT_FLAG_MASK_CONTROL: u64 = 1 << 18;
const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 1 << 19;
const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 1 << 20;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_AX_ERROR_SUCCESS: i32 = 0;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: CGEventTapCallBack,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetFlags(event: CGEventRef) -> u64;
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    fn CGEventKeyboardGetUnicodeString(
        event: CGEventRef,
        max_string_length: usize,
        actual_string_length: *mut usize,
        unicode_string: *mut u16,
    );
    fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    fn CGEventSourceCreate(state_id: i32) -> CGEventSourceRef;
    fn CGEventCreateKeyboardEvent(
        source: CGEventSourceRef,
        virtual_key: u16,
        key_down: bool,
    ) -> CGEventRef;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventPost(tap: u32, event: CGEventRef);

    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, timeout_in_seconds: f32) -> i32;
    fn AXUIElementIsAttributeSettable(
        element: AXUIElementRef,
        attribute: CFStringRef,
        settable: *mut bool,
    ) -> i32;
    fn AXUIElementCopyElementAtPosition(
        application: AXUIElementRef,
        x: f32,
        y: f32,
        element: *mut AXUIElementRef,
    ) -> i32;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: AXUIElementRef,
        parameterized_attribute: CFStringRef,
        parameter: CFTypeRef,
        result: *mut CFTypeRef,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: CFStringRef;
    static kCFBooleanTrue: CFBooleanRef;

    fn CFMachPortCreateRunLoopSource(
        allocator: *const c_void,
        port: CFMachPortRef,
        order: isize,
    ) -> CFRunLoopSourceRef;
    fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    fn CFRunLoopRun();

    fn CFStringCreateWithBytes(
        alloc: *const c_void,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external_representation: bool,
    ) -> CFStringRef;
    fn CFStringGetLength(the_string: CFStringRef) -> isize;
    fn CFStringGetCharacters(the_string: CFStringRef, range: CFRange, buffer: *mut u16);
    fn CFBooleanGetValue(boolean: CFBooleanRef) -> bool;
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFRelease(cf: CFTypeRef);
}

struct CfGuard(CFTypeRef);

impl CfGuard {
    fn new(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }
}

impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a retained CoreFoundation object owned by this guard.
            unsafe { CFRelease(self.0) };
        }
    }
}

fn make_cf_string(s: &str) -> Option<CfGuard> {
    // SAFETY: `s.as_ptr()` is valid UTF-8 for `s.len()` bytes.
    let ptr = unsafe {
        CFStringCreateWithBytes(
            ptr::null(),
            s.as_ptr(),
            s.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
            false,
        )
    };
    CfGuard::new(ptr as CFTypeRef)
}

fn copy_ax_attribute(element: AXUIElementRef, attr_name: &str) -> Option<CfGuard> {
    let attr = make_cf_string(attr_name)?;
    let mut value: CFTypeRef = ptr::null();
    // SAFETY: `element` and `attr.0` are valid CF/AX refs.
    let err = unsafe { AXUIElementCopyAttributeValue(element, attr.0 as CFStringRef, &mut value) };
    if err != K_AX_ERROR_SUCCESS {
        return None;
    }
    CfGuard::new(value)
}

fn cf_as_string(val: &CfGuard) -> Option<String> {
    // SAFETY: `val.0` is a valid CFTypeRef; we check its CFTypeID before reading as CFString.
    unsafe {
        if CFGetTypeID(val.0) != CFStringGetTypeID() {
            return None;
        }
        let cf_str = val.0 as CFStringRef;
        let len = CFStringGetLength(cf_str);
        if len <= 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; len as usize];
        CFStringGetCharacters(
            cf_str,
            CFRange {
                location: 0,
                length: len,
            },
            buf.as_mut_ptr(),
        );
        String::from_utf16(&buf).ok()
    }
}

fn cf_as_bool(val: &CfGuard) -> Option<bool> {
    // SAFETY: `val.0` is a valid CFTypeRef; we check its CFTypeID before reading as CFBoolean.
    unsafe {
        if CFGetTypeID(val.0) != CFBooleanGetTypeID() {
            return None;
        }
        Some(CFBooleanGetValue(val.0 as CFBooleanRef))
    }
}

fn frontmost_pid() -> Option<i32> {
    objc2::rc::autoreleasepool(|_| {
        // SAFETY: AppKit workspace query inside autorelease pool.
        unsafe {
            let ws = NSWorkspace::sharedWorkspace();
            let app = ws.frontmostApplication()?;
            let pid = app.processIdentifier();
            if pid > 0 {
                Some(pid)
            } else {
                None
            }
        }
    })
}

fn is_ax_attribute_settable(element: AXUIElementRef, attr_name: &str) -> bool {
    let Some(attr) = make_cf_string(attr_name) else {
        return false;
    };
    let mut settable = false;
    // SAFETY: `element` and `attr.0` are valid CF/AX refs.
    let err = unsafe {
        AXUIElementIsAttributeSettable(element, attr.0 as CFStringRef, &mut settable)
    };
    err == K_AX_ERROR_SUCCESS && settable
}

fn is_element_editable(el: AXUIElementRef) -> Option<bool> {
    if let Some(subrole) = copy_ax_attribute(el, "AXSubrole").and_then(|v| cf_as_string(&v)) {
        if subrole == "AXSecureTextField" {
            return Some(false);
        }
    }

    let role = copy_ax_attribute(el, "AXRole").and_then(|v| cf_as_string(&v));
    if let Some(ref role_str) = role {
        if matches!(
            role_str.as_str(),
            "AXTextField" | "AXTextArea" | "AXSearchField" | "AXComboBox"
        ) {
            return Some(true);
        }
    }

    if let Some(editable) = copy_ax_attribute(el, "AXEditable").and_then(|v| cf_as_bool(&v)) {
        if editable {
            return Some(true);
        }
    }

    if !matches!(
        role.as_deref(),
        Some("AXWebArea" | "AXWindow" | "AXApplication" | "AXScrollArea")
    ) {
        let value_settable = is_ax_attribute_settable(el, "AXValue");
        let _range_settable = is_ax_attribute_settable(el, "AXSelectedTextRange");
        if value_settable {
            return Some(true);
        }
    }

    None
}

fn is_editable_input_focused() -> bool {
    // SAFETY: `AXUIElementCreateSystemWide()` returns a retained AXUIElementRef.
    let Some(sys_guard) = CfGuard::new(unsafe { AXUIElementCreateSystemWide() } as CFTypeRef)
    else {
        return false;
    };

    // Cap IPC wait to 50ms so a busy target app never stalls the CGEventTap callback.
    // SAFETY: `sys_guard.0` is a valid system-wide AXUIElementRef.
    unsafe {
        let _ = AXUIElementSetMessagingTimeout(sys_guard.0 as AXUIElementRef, 0.05);
    }

    let mut current_guard =
        copy_ax_attribute(sys_guard.0 as AXUIElementRef, "AXFocusedUIElement");

    // Walk up to 10 ancestor levels so nested rich `contenteditable` editors (WhatsApp Web,
    // Teams, Gmail, Slack, Jira, Notion) are reliably detected.
    for _ in 0..10 {
        let Some(guard) = current_guard else {
            break;
        };
        let el = guard.0 as AXUIElementRef;
        if let Some(decision) = is_element_editable(el) {
            return decision;
        }
        current_guard = copy_ax_attribute(el, "AXParent");
    }

    false
}

#[derive(Debug, Clone, Copy)]
struct SelectionGesture {
    down_x: f64,
    down_y: f64,
    up_x: f64,
    up_y: f64,
    click_state: i64,
}

struct TapContext {
    app: AppHandle,
    state: Arc<InputWatcherState>,
    tap: AtomicPtr<c_void>,
    last_external_pid: AtomicI32,
    mouse_down_x: AtomicU64,
    mouse_down_y: AtomicU64,
    ax_tx: SyncSender<i32>,
    selection_tx: SyncSender<SelectionGesture>,
}

extern "C" fn event_tap_callback(
    _proxy: CGEventTapProxy,
    event_type: u32,
    event: CGEventRef,
    user_info: *mut c_void,
) -> CGEventRef {
    if user_info.is_null() {
        return event;
    }

    // SAFETY: `user_info` points to a leaked `Box<TapContext>` that lives for the runloop lifetime.
    let ctx = unsafe { &*(user_info as *const TapContext) };

    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        handle_event(ctx, event_type, event)
    }));

    res.unwrap_or(event)
}

fn handle_event(ctx: &TapContext, event_type: u32, event: CGEventRef) -> CGEventRef {
    if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT
        || event_type == K_CG_EVENT_TAP_DISABLED_BY_USER_INPUT
    {
        let tap_ptr = ctx.tap.load(Ordering::Acquire);
        if !tap_ptr.is_null() {
            // SAFETY: Re-enables our active CGEventTap if macOS timed it out.
            unsafe { CGEventTapEnable(tap_ptr, true) };
        }
        return event;
    }

    let own_pid = std::process::id() as i32;

    if event_type == K_CG_EVENT_LEFT_MOUSE_DOWN {
        ctx.state.clear_bypass();
        // SAFETY: `event` is a valid CGEventRef.
        let pt = unsafe { CGEventGetLocation(event) };
        ctx.mouse_down_x.store(pt.x.to_bits(), Ordering::Relaxed);
        ctx.mouse_down_y.store(pt.y.to_bits(), Ordering::Relaxed);

        if let Some(pid) = frontmost_pid() {
            if pid != own_pid {
                ctx.last_external_pid.store(pid, Ordering::Relaxed);
                let _ = ctx.ax_tx.try_send(pid);

                if ctx.state.selection_tooltip_visible.load(Ordering::Relaxed) {
                    let app_clone = ctx.app.clone();
                    let _ = ctx.app.run_on_main_thread(move || {
                        if let Some(tip_win) = app_clone.get_webview_window("selection-tooltip") {
                            if tip_win.is_visible().unwrap_or(false) {
                                let scale = tip_win
                                    .current_monitor()
                                    .ok()
                                    .flatten()
                                    .map(|m| m.scale_factor())
                                    .or_else(|| tip_win.scale_factor().ok())
                                    .unwrap_or(1.0)
                                    .max(0.5);
                                let inside = match (tip_win.outer_position(), tip_win.outer_size())
                                {
                                    (Ok(pos), Ok(size)) => {
                                        let px = pt.x * scale;
                                        let py = pt.y * scale;
                                        px >= pos.x as f64
                                            && px <= (pos.x + size.width as i32) as f64
                                            && py >= pos.y as f64
                                            && py <= (pos.y + size.height as i32) as f64
                                    }
                                    _ => false,
                                };
                                if !inside {
                                    orchestrator::dismiss_selection_tooltip(&app_clone);
                                }
                            }
                        }
                    });
                }
            }
        }
        return event;
    }

    if event_type == K_CG_EVENT_LEFT_MOUSE_UP {
        ctx.state.clear_bypass();
        if ctx.state.selection_enabled.load(Ordering::Relaxed) {
            if let Some(pid) = frontmost_pid() {
                if pid != own_pid {
                    // SAFETY: `event` is a valid mouse CGEventRef.
                    let up_pt = unsafe { CGEventGetLocation(event) };
                    let click_state =
                        unsafe { CGEventGetIntegerValueField(event, K_CG_MOUSE_EVENT_CLICK_STATE) };
                    let down_x = f64::from_bits(ctx.mouse_down_x.load(Ordering::Relaxed));
                    let down_y = f64::from_bits(ctx.mouse_down_y.load(Ordering::Relaxed));
                    let dist = (up_pt.x - down_x).hypot(up_pt.y - down_y);
                    if dist >= 6.0 || (2..=3).contains(&click_state) {
                        let _ = ctx.selection_tx.try_send(SelectionGesture {
                            down_x,
                            down_y,
                            up_x: up_pt.x,
                            up_y: up_pt.y,
                            click_state,
                        });
                    }
                }
            }
        }
        return event;
    }

    if event_type != K_CG_EVENT_KEY_DOWN {
        return event;
    }

    // SAFETY: `event` is a valid keyboard CGEventRef.
    let keycode = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) };
    if keycode == 53 && ctx.state.selection_tooltip_visible.load(Ordering::Relaxed) {
        let app_clone = ctx.app.clone();
        let _ = ctx.app.run_on_main_thread(move || {
            orchestrator::dismiss_selection_tooltip(&app_clone);
        });
    }

    if !ctx.state.enabled.load(Ordering::Relaxed) {
        return event;
    }

    let active_pid = frontmost_pid();
    if active_pid == Some(own_pid) {
        ctx.state.activating_until_ms.store(0, Ordering::Relaxed);
        return event;
    }

    if let Some(pid) = active_pid {
        let prev = ctx.last_external_pid.swap(pid, Ordering::Relaxed);
        if prev != pid {
            ctx.state.clear_bypass();
            let _ = ctx.ax_tx.try_send(pid);
        }
    }

    // SAFETY: `event` is a valid CGEventRef for `K_CG_EVENT_KEY_DOWN`.
    let flags = unsafe { CGEventGetFlags(event) };
    if (flags
        & (K_CG_EVENT_FLAG_MASK_COMMAND
            | K_CG_EVENT_FLAG_MASK_CONTROL
            | K_CG_EVENT_FLAG_MASK_ALTERNATE))
        != 0
    {
        return event;
    }

    if matches!(keycode, 36 | 76 | 48) {
        // Submitting a chat message (Return/Keypad Enter) or moving fields (Tab)
        // clears any Esc bypass so the next message triggers normally.
        ctx.state.clear_bypass();
        return event;
    }
    if is_non_printable_macos_keycode(keycode) {
        return event;
    }

    if ctx.state.bypass_until_next_click.load(Ordering::Relaxed) {
        return event;
    }

    let mut actual_len: usize = 0;
    let mut utf16_buf = [0u16; 16];
    // SAFETY: `utf16_buf` can hold 16 UTF-16 code units.
    unsafe {
        CGEventKeyboardGetUnicodeString(
            event,
            utf16_buf.len(),
            &mut actual_len,
            utf16_buf.as_mut_ptr(),
        );
    }
    let count = actual_len.min(utf16_buf.len());
    if count == 0 {
        return event;
    }
    let Ok(captured_text) = String::from_utf16(&utf16_buf[..count]) else {
        return event;
    };
    if captured_text.is_empty() || captured_text.chars().any(|c| c.is_control()) {
        return event;
    }

    let now = InputWatcherState::now_ms();
    let activating_until = ctx.state.activating_until_ms.load(Ordering::Relaxed);
    if now < activating_until {
        let _ = ctx
            .app
            .emit(orchestrator::EVENT_APPEND_CAPTURED_TEXT, captured_text);
        return ptr::null_mut();
    }

    // Self-healing guard: if an external app is frontmost and activation window elapsed,
    // `bar_visible` must never stay stuck `true`.
    if ctx.state.bar_visible.load(Ordering::Relaxed) {
        ctx.state.set_bar_visible(false);
        let app_clone = ctx.app.clone();
        let _ = ctx.app.run_on_main_thread(move || {
            if let Some(w) = app_clone.get_webview_window("floating-bar") {
                let _ = w.hide();
            }
        });
    }

    if should_ignore_leading_char(&captured_text, keycode) {
        return event;
    }

    if is_editable_input_focused() {
        ctx.state
            .activating_until_ms
            .store(now.saturating_add(ACTIVATION_BUFFER_MS), Ordering::Relaxed);
        ctx.state.set_bar_visible(true);

        // SAFETY: `event` is a valid CGEventRef.
        let pt = unsafe { CGEventGetLocation(event) };
        let app_clone = ctx.app.clone();
        let initial_text = captured_text;
        let _ = ctx.app.run_on_main_thread(move || {
            orchestrator::open_from_input_intercept(&app_clone, initial_text, Some((pt.x, pt.y)));
        });

        return ptr::null_mut();
    }

    event
}

fn enable_manual_accessibility_for_pid(pid: i32) {
    // SAFETY: Creates AXUIElement for `pid` and enables `AXManualAccessibility` and
    // `AXEnhancedUserInterface` for Chromium/Electron apps.
    let Some(app_guard) = CfGuard::new(unsafe { AXUIElementCreateApplication(pid) } as CFTypeRef)
    else {
        return;
    };
    for attr_name in ["AXManualAccessibility", "AXEnhancedUserInterface"] {
        if let Some(attr) = make_cf_string(attr_name) {
            unsafe {
                let _ = AXUIElementSetAttributeValue(
                    app_guard.0 as AXUIElementRef,
                    attr.0 as CFStringRef,
                    kCFBooleanTrue as CFTypeRef,
                );
            }
        }
    }
}

fn is_secure_element(el: AXUIElementRef) -> bool {
    if let Some(subrole) = copy_ax_attribute(el, "AXSubrole").and_then(|v| cf_as_string(&v)) {
        if subrole == "AXSecureTextField" {
            return true;
        }
    }
    if let Some(role) = copy_ax_attribute(el, "AXRole").and_then(|v| cf_as_string(&v)) {
        if role == "AXSecureTextField" {
            return true;
        }
    }
    false
}

fn copy_ax_parameterized_attribute(
    element: AXUIElementRef,
    param_attr_name: &str,
    param: CFTypeRef,
) -> Option<CfGuard> {
    let attr = make_cf_string(param_attr_name)?;
    let mut value: CFTypeRef = ptr::null();
    // SAFETY: `element`, `attr.0`, and `param` are valid CF/AX refs.
    let err = unsafe {
        AXUIElementCopyParameterizedAttributeValue(
            element,
            attr.0 as CFStringRef,
            param,
            &mut value,
        )
    };
    if err != K_AX_ERROR_SUCCESS {
        return None;
    }
    CfGuard::new(value)
}

fn read_selected_text_from_element_chain(start: AXUIElementRef, max_hops: usize) -> Option<String> {
    let mut current: Option<CfGuard> = None;
    for hop in 0..=max_hops {
        let el = if hop == 0 {
            start
        } else {
            let Some(ref g) = current else {
                break;
            };
            g.0 as AXUIElementRef
        };

        if is_secure_element(el) {
            return None;
        }

        if let Some(role) = copy_ax_attribute(el, "AXRole").and_then(|v| cf_as_string(&v)) {
            if matches!(role.as_str(), "AXApplication" | "AXWindow") && hop > 0 {
                break;
            }
        }

        if let Some(selected) =
            copy_ax_attribute(el, "AXSelectedText").and_then(|v| cf_as_string(&v))
        {
            if !selected.trim().is_empty() {
                return Some(selected);
            }
        }

        // WebKit / Safari / Mail / Notes fallback: `AXSelectedTextMarkerRange` -> `AXStringForTextMarkerRange`
        if let Some(marker_range) = copy_ax_attribute(el, "AXSelectedTextMarkerRange") {
            if let Some(marker_text) =
                copy_ax_parameterized_attribute(el, "AXStringForTextMarkerRange", marker_range.0)
                    .and_then(|v| cf_as_string(&v))
            {
                if !marker_text.trim().is_empty() {
                    return Some(marker_text);
                }
            }
        }

        current = copy_ax_attribute(el, "AXParent");
    }
    None
}

fn read_selected_text_ax_once(pid: i32, up_x: f64, up_y: f64) -> Option<String> {
    // 1. Try AXSystemWide -> AXFocusedUIElement
    if let Some(sys_guard) = CfGuard::new(unsafe { AXUIElementCreateSystemWide() } as CFTypeRef) {
        unsafe {
            let _ = AXUIElementSetMessagingTimeout(sys_guard.0 as AXUIElementRef, 0.05);
        }
        if let Some(focused_guard) =
            copy_ax_attribute(sys_guard.0 as AXUIElementRef, "AXFocusedUIElement")
        {
            if let Some(text) =
                read_selected_text_from_element_chain(focused_guard.0 as AXUIElementRef, 6)
            {
                return Some(text);
            }
        }
    }

    // 2. Fallback: hit-test element at mouse-up coordinates inside the active app
    if let Some(app_guard) = CfGuard::new(unsafe { AXUIElementCreateApplication(pid) } as CFTypeRef)
    {
        unsafe {
            let _ = AXUIElementSetMessagingTimeout(app_guard.0 as AXUIElementRef, 0.05);
        }
        let mut hit_el: AXUIElementRef = ptr::null_mut();
        let err = unsafe {
            AXUIElementCopyElementAtPosition(
                app_guard.0 as AXUIElementRef,
                up_x as f32,
                up_y as f32,
                &mut hit_el,
            )
        };
        if err == K_AX_ERROR_SUCCESS {
            if let Some(hit_guard) = CfGuard::new(hit_el as CFTypeRef) {
                if let Some(text) =
                    read_selected_text_from_element_chain(hit_guard.0 as AXUIElementRef, 8)
                {
                    return Some(text);
                }
            }
        }
    }

    None
}

fn read_selected_text_ax(pid: i32, up_x: f64, up_y: f64) -> Option<String> {
    if let Some(text) = read_selected_text_ax_once(pid, up_x, up_y) {
        return Some(text);
    }

    // Enable Chromium/Electron WebArea accessibility on first highlight and retry once.
    enable_manual_accessibility_for_pid(pid);
    thread::sleep(Duration::from_millis(45));
    read_selected_text_ax_once(pid, up_x, up_y)
}

fn frontmost_bundle_id() -> Option<String> {
    objc2::rc::autoreleasepool(|_| unsafe {
        let ws = NSWorkspace::sharedWorkspace();
        let app = ws.frontmostApplication()?;
        app.bundleIdentifier().map(|s| s.to_string())
    })
}

fn pasteboard_change_count() -> isize {
    objc2::rc::autoreleasepool(|_| unsafe {
        let cls = objc2::class!(NSPasteboard);
        let pb: *mut objc2::runtime::AnyObject = objc2::msg_send![cls, generalPasteboard];
        if pb.is_null() {
            0
        } else {
            objc2::msg_send![pb, changeCount]
        }
    })
}

fn post_cmd_c() -> bool {
    unsafe {
        let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_PRIVATE);
        if source.is_null() {
            return false;
        }
        let key_down = CGEventCreateKeyboardEvent(source, K_VK_ANSI_C, true);
        let key_up = CGEventCreateKeyboardEvent(source, K_VK_ANSI_C, false);
        if key_down.is_null() || key_up.is_null() {
            if !key_down.is_null() {
                CFRelease(key_down as CFTypeRef);
            }
            if !key_up.is_null() {
                CFRelease(key_up as CFTypeRef);
            }
            CFRelease(source as CFTypeRef);
            return false;
        }
        CGEventSetFlags(key_down, K_CG_EVENT_FLAG_MASK_COMMAND);
        CGEventSetFlags(key_up, K_CG_EVENT_FLAG_MASK_COMMAND);
        CGEventPost(K_CG_SESSION_EVENT_TAP, key_down);
        thread::sleep(Duration::from_millis(8));
        CGEventPost(K_CG_SESSION_EVENT_TAP, key_up);
        CFRelease(key_down as CFTypeRef);
        CFRelease(key_up as CFTypeRef);
        CFRelease(source as CFTypeRef);
        true
    }
}

fn is_disallowed_chrome_at_point(pid: i32, x: f64, y: f64) -> bool {
    let Some(app_guard) = CfGuard::new(unsafe { AXUIElementCreateApplication(pid) } as CFTypeRef)
    else {
        return false;
    };
    unsafe {
        let _ = AXUIElementSetMessagingTimeout(app_guard.0 as AXUIElementRef, 0.04);
    }
    let mut hit_el: AXUIElementRef = ptr::null_mut();
    let err = unsafe {
        AXUIElementCopyElementAtPosition(
            app_guard.0 as AXUIElementRef,
            x as f32,
            y as f32,
            &mut hit_el,
        )
    };
    if err != K_AX_ERROR_SUCCESS {
        return false;
    }
    let Some(hit_guard) = CfGuard::new(hit_el as CFTypeRef) else {
        return false;
    };
    let el = hit_guard.0 as AXUIElementRef;
    if is_secure_element(el) {
        return true;
    }
    if let Some(subrole) = copy_ax_attribute(el, "AXSubrole").and_then(|v| cf_as_string(&v)) {
        if matches!(
            subrole.as_str(),
            "AXCloseButton" | "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton"
        ) {
            return true;
        }
    }
    if let Some(role) = copy_ax_attribute(el, "AXRole").and_then(|v| cf_as_string(&v)) {
        if matches!(
            role.as_str(),
            "AXScrollBar"
                | "AXValueIndicator"
                | "AXSlider"
                | "AXSplitter"
                | "AXToolbar"
                | "AXMenuBar"
                | "AXMenuBarItem"
                | "AXMenuItem"
                | "AXMenu"
                | "AXGrowArea"
                | "AXDockItem"
        ) {
            return true;
        }
    }
    false
}

fn should_attempt_copy_fallback(pid: i32, gesture: SelectionGesture) -> bool {
    let dist = (gesture.up_x - gesture.down_x).hypot(gesture.up_y - gesture.down_y);
    if dist < 10.0 && !(2..=3).contains(&gesture.click_state) {
        return false;
    }
    if let Some(bundle) = frontmost_bundle_id() {
        if matches!(
            bundle.as_str(),
            "com.apple.dock"
                | "com.apple.controlcenter"
                | "com.apple.systemuiserver"
                | "com.apple.notificationcenterui"
                | "com.apple.WindowManager"
                | "com.apple.finder"
        ) {
            return false;
        }
    }
    if is_disallowed_chrome_at_point(pid, gesture.up_x, gesture.up_y)
        || is_disallowed_chrome_at_point(pid, gesture.down_x, gesture.down_y)
    {
        return false;
    }
    true
}

/// Safe Stage-2 fallback used by Bob/Easydict/PopClip for Electron, Firefox, PDF, and canvas views
/// where macOS `AXSelectedText` returns empty: snapshots clipboard, posts `Cmd+C`, verifies
/// `NSPasteboard.changeCount` incremented, reads the selection, and immediately restores clipboard.
fn read_selected_text_via_copy_fallback(
    app: &AppHandle,
    pid: i32,
    gesture: SelectionGesture,
) -> Option<String> {
    if !should_attempt_copy_fallback(pid, gesture) {
        return None;
    }
    let backend = TauriClipboardBackend::new(app.clone());
    let snapshot = snapshot_clipboard(&backend);
    let before_count = pasteboard_change_count();

    if !post_cmd_c() {
        return None;
    }

    let mut changed = false;
    for _ in 0..7 {
        thread::sleep(Duration::from_millis(15));
        if pasteboard_change_count() != before_count {
            changed = true;
            break;
        }
    }

    if !changed {
        return None;
    }

    let copied = backend.read_text().ok().flatten();
    let _ = restore_clipboard_snapshot(&backend, snapshot);
    copied.filter(|s| !s.trim().is_empty())
}

pub fn start(app: AppHandle, state: Arc<InputWatcherState>) {
    let (ax_tx, ax_rx) = mpsc::sync_channel::<i32>(4);
    let (selection_tx, selection_rx) = mpsc::sync_channel::<SelectionGesture>(4);

    thread::Builder::new()
        .name("qt-ax-manual".into())
        .spawn(move || {
            while let Ok(pid) = ax_rx.recv() {
                enable_manual_accessibility_for_pid(pid);
            }
        })
        .ok();

    let sel_app = app.clone();
    let sel_state = Arc::clone(&state);
    thread::Builder::new()
        .name("qt-selection-worker".into())
        .spawn(move || {
            let own_pid = std::process::id() as i32;
            let mut last_trigger: Option<(String, i32, i32, Instant)> = None;

            while let Ok(mut gesture) = selection_rx.recv() {
                while let Ok(newer) = selection_rx.try_recv() {
                    gesture = newer;
                }

                thread::sleep(Duration::from_millis(75));

                while let Ok(newer) = selection_rx.try_recv() {
                    gesture = newer;
                }

                if !sel_state.selection_enabled.load(Ordering::Relaxed) {
                    continue;
                }
                let Some(pid) = frontmost_pid() else {
                    continue;
                };
                if pid == own_pid {
                    continue;
                }

                let raw_selected = read_selected_text_ax(pid, gesture.up_x, gesture.up_y)
                    .or_else(|| read_selected_text_via_copy_fallback(&sel_app, pid, gesture));
                let Some(raw_selected) = raw_selected else {
                    continue;
                };
                let cleaned = raw_selected.trim().to_string();
                let char_count = cleaned.chars().count();
                if cleaned.is_empty()
                    || char_count > 4000
                    || !cleaned.chars().any(|c| c.is_alphanumeric())
                {
                    continue;
                }

                let rx = gesture.up_x.round() as i32;
                let ry = gesture.up_y.round() as i32;
                let now = Instant::now();
                let is_dup = last_trigger.as_ref().is_some_and(|(prev_txt, px, py, at)| {
                    prev_txt == &cleaned
                        && (rx - *px).abs() <= 4
                        && (ry - *py).abs() <= 4
                        && now.duration_since(*at) < Duration::from_millis(600)
                });
                if is_dup {
                    continue;
                }
                last_trigger = Some((cleaned.clone(), rx, ry, now));

                let pt = (gesture.up_x, gesture.up_y);
                let app_for_main = sel_app.clone();
                let _ = sel_app.run_on_main_thread(move || {
                    orchestrator::open_selection_tooltip(&app_for_main, cleaned, Some(pt));
                });
            }
        })
        .ok();

    thread::Builder::new()
        .name("qt-macos-input-watcher".into())
        .spawn(move || {
            loop {
                let (trusted, needs_relaunch) = crate::os_focus::macos::check_accessibility_trust_live();
                if trusted && needs_relaunch {
                    app.restart();
                }
                if !trusted {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }

                let mask = (1u64 << K_CG_EVENT_LEFT_MOUSE_DOWN)
                    | (1u64 << K_CG_EVENT_LEFT_MOUSE_UP)
                    | (1u64 << K_CG_EVENT_KEY_DOWN);

                let ctx = Box::new(TapContext {
                    app: app.clone(),
                    state: Arc::clone(&state),
                    tap: AtomicPtr::new(ptr::null_mut()),
                    last_external_pid: AtomicI32::new(0),
                    mouse_down_x: AtomicU64::new(0),
                    mouse_down_y: AtomicU64::new(0),
                    ax_tx: ax_tx.clone(),
                    selection_tx: selection_tx.clone(),
                });
                let ctx_ptr = Box::into_raw(ctx);

                // SAFETY: Installs active CGEventTap on current user GUI session (compatible with
                // Karabiner-Elements and macOS Device Control / Accessibility), falling back to HID tap.
                let mut tap = unsafe {
                    CGEventTapCreate(
                        K_CG_SESSION_EVENT_TAP,
                        K_CG_HEAD_INSERT_EVENT_TAP,
                        K_CG_EVENT_TAP_OPTION_DEFAULT,
                        mask,
                        event_tap_callback,
                        ctx_ptr.cast::<c_void>(),
                    )
                };
                if tap.is_null() {
                    tap = unsafe {
                        CGEventTapCreate(
                            K_CG_HID_EVENT_TAP,
                            K_CG_HEAD_INSERT_EVENT_TAP,
                            K_CG_EVENT_TAP_OPTION_DEFAULT,
                            mask,
                            event_tap_callback,
                            ctx_ptr.cast::<c_void>(),
                        )
                    };
                }

                if tap.is_null() {
                    // Reclaim context cleanly and retry once permissions are granted.
                    // SAFETY: `ctx_ptr` was never registered with a live tap.
                    unsafe { drop(Box::from_raw(ctx_ptr)) };
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }

                // SAFETY: `ctx_ptr` owns the heap allocation for the rest of this loop.
                unsafe {
                    (*ctx_ptr).tap.store(tap, Ordering::Release);
                    let source = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
                    if !source.is_null() {
                        let run_loop = CFRunLoopGetCurrent();
                        CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
                        CGEventTapEnable(tap, true);
                        CFRelease(source as CFTypeRef);
                        CFRunLoopRun();
                    }
                    CFRelease(tap as CFTypeRef);
                    drop(Box::from_raw(ctx_ptr));
                }

                thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();
}
