use crate::input::InputEvent;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum CapturedEvent {
    /// Local mouse moved while controlling local screen (for edge-switch detection)
    LocalMousePos { x: i32, y: i32, modifier_held: bool },
    /// Intercepted event while controlling a remote peer
    RemoteInput(InputEvent),
    /// User pressed emergency/toggle hotkey (Ctrl+Alt+L) to lock/return control to local screen
    ToggleScreenLockHotkey,
}

/// Shared state controlling whether global input capture intercepts events for remote control.
#[derive(Clone)]
pub struct CaptureControl {
    pub remote_active: Arc<AtomicBool>,
    pub stop_flag: Arc<AtomicBool>,
    pub permission_granted: Arc<AtomicBool>,
}

impl CaptureControl {
    pub fn new() -> Self {
        Self {
            remote_active: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            permission_granted: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn set_remote_active(&self, active: bool) {
        self.remote_active.store(active, Ordering::SeqCst);
        platform::set_cursor_hidden(active);
    }

    pub fn is_remote_active(&self) -> bool {
        self.remote_active.load(Ordering::SeqCst)
    }
}

/// Spawns the OS-native global keyboard & mouse hook on a dedicated thread.
pub fn spawn_capture_thread(
    control: CaptureControl,
    tx: mpsc::UnboundedSender<CapturedEvent>,
) {
    std::thread::Builder::new()
        .name("sharemouse-input-capture".to_string())
        .spawn(move || {
            platform::run_capture_loop(control, tx);
        })
        .expect("failed to spawn input capture thread");
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use crate::input::keymap::macos_keycode_to_unified;
    use crate::input::{MouseButton, UnifiedKey};
    use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
    use core_graphics::display::{CGDisplayHideCursor, CGDisplayShowCursor, CGMainDisplayID};
    use core_graphics::event::{
        CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions,
        CGEventTapPlacement, CGEventType, EventField,
    };
    use tracing::{info, warn};

    pub fn set_cursor_hidden(hidden: bool) {
        unsafe {
            let main_display = CGMainDisplayID();
            if hidden {
                let _ = CGDisplayHideCursor(main_display);
            } else {
                let _ = CGDisplayShowCursor(main_display);
            }
        }
    }

    pub fn run_capture_loop(
        control: CaptureControl,
        tx: mpsc::UnboundedSender<CapturedEvent>,
    ) {
        let events = vec![
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGEventType::OtherMouseDragged,
            CGEventType::ScrollWheel,
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::FlagsChanged,
        ];

        let ctrl_clone = control.clone();
        let tap = CGEventTap::new(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            events,
            move |_proxy, event_type, event: &CGEvent| -> Option<CGEvent> {
                if ctrl_clone.stop_flag.load(Ordering::Relaxed) {
                    CFRunLoop::get_current().stop();
                    return Some(event.to_owned());
                }

                let remote = ctrl_clone.remote_active.load(Ordering::Relaxed);
                let flags = event.get_flags();
                let modifier_held = flags.contains(CGEventFlags::CGEventFlagControl)
                    || flags.contains(CGEventFlags::CGEventFlagAlternate)
                    || flags.contains(CGEventFlags::CGEventFlagCommand);

                // Emergency hotkey: Ctrl + Alt + L
                if matches!(event_type, CGEventType::KeyDown) {
                    let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                    if macos_keycode_to_unified(keycode) == UnifiedKey::L
                        && flags.contains(CGEventFlags::CGEventFlagControl)
                        && flags.contains(CGEventFlags::CGEventFlagAlternate)
                    {
                        let _ = tx.send(CapturedEvent::ToggleScreenLockHotkey);
                        return None;
                    }
                }

                if !remote {
                    if matches!(
                        event_type,
                        CGEventType::MouseMoved
                            | CGEventType::LeftMouseDragged
                            | CGEventType::RightMouseDragged
                    ) {
                        let loc = event.location();
                        let _ = tx.send(CapturedEvent::LocalMousePos {
                            x: loc.x as i32,
                            y: loc.y as i32,
                            modifier_held,
                        });
                    }
                    return Some(event.to_owned());
                }

                // Remote control active: intercept and forward events
                let mapped = match event_type {
                    CGEventType::MouseMoved
                    | CGEventType::LeftMouseDragged
                    | CGEventType::RightMouseDragged
                    | CGEventType::OtherMouseDragged => {
                        let dx = event.get_double_value_field(EventField::MOUSE_EVENT_DELTA_X);
                        let dy = event.get_double_value_field(EventField::MOUSE_EVENT_DELTA_Y);
                        if dx != 0.0 || dy != 0.0 {
                            Some(InputEvent::MouseMoveRel { dx, dy })
                        } else {
                            None
                        }
                    }
                    CGEventType::LeftMouseDown => Some(InputEvent::MouseButton {
                        button: MouseButton::Left,
                        pressed: true,
                    }),
                    CGEventType::LeftMouseUp => Some(InputEvent::MouseButton {
                        button: MouseButton::Left,
                        pressed: false,
                    }),
                    CGEventType::RightMouseDown => Some(InputEvent::MouseButton {
                        button: MouseButton::Right,
                        pressed: true,
                    }),
                    CGEventType::RightMouseUp => Some(InputEvent::MouseButton {
                        button: MouseButton::Right,
                        pressed: false,
                    }),
                    CGEventType::OtherMouseDown => Some(InputEvent::MouseButton {
                        button: MouseButton::Middle,
                        pressed: true,
                    }),
                    CGEventType::OtherMouseUp => Some(InputEvent::MouseButton {
                        button: MouseButton::Middle,
                        pressed: false,
                    }),
                    CGEventType::ScrollWheel => {
                        let dy = event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1);
                        let dx = event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2);
                        Some(InputEvent::MouseWheel { dx, dy })
                    }
                    CGEventType::KeyDown => {
                        let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                        Some(InputEvent::Key {
                            key: macos_keycode_to_unified(keycode),
                            pressed: true,
                        })
                    }
                    CGEventType::KeyUp => {
                        let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                        Some(InputEvent::Key {
                            key: macos_keycode_to_unified(keycode),
                            pressed: false,
                        })
                    }
                    CGEventType::FlagsChanged => {
                        let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                        let key = macos_keycode_to_unified(keycode);
                        let pressed = match key {
                            UnifiedKey::LeftShift | UnifiedKey::RightShift => {
                                flags.contains(CGEventFlags::CGEventFlagShift)
                            }
                            UnifiedKey::LeftControl | UnifiedKey::RightControl => {
                                flags.contains(CGEventFlags::CGEventFlagControl)
                            }
                            UnifiedKey::LeftAlt | UnifiedKey::RightAlt => {
                                flags.contains(CGEventFlags::CGEventFlagAlternate)
                            }
                            UnifiedKey::LeftMeta | UnifiedKey::RightMeta => {
                                flags.contains(CGEventFlags::CGEventFlagCommand)
                            }
                            UnifiedKey::CapsLock => {
                                flags.contains(CGEventFlags::CGEventFlagAlphaShift)
                            }
                            _ => false,
                        };
                        Some(InputEvent::Key { key, pressed })
                    }
                    _ => None,
                };

                if let Some(ev) = mapped {
                    let _ = tx.send(CapturedEvent::RemoteInput(ev));
                }
                // Swallow local event while controlling remote device
                None
            },
        );

        match tap {
            Ok(tap) => {
                control.permission_granted.store(true, Ordering::SeqCst);
                info!("macOS CGEventTap global input hook active");
                unsafe {
                    let loop_source = tap
                        .mach_port
                        .create_runloop_source(0)
                        .expect("failed to create runloop source");
                    let current_loop = CFRunLoop::get_current();
                    current_loop.add_source(&loop_source, kCFRunLoopCommonModes);
                    tap.enable();
                    CFRunLoop::run_current();
                }
            }
            Err(()) => {
                control.permission_granted.store(false, Ordering::SeqCst);
                warn!(
                    "macOS Accessibility permission not granted: CGEventTap unavailable. \
                     Grant permission in System Settings -> Privacy & Security -> Accessibility."
                );
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use crate::input::keymap::windows_vk_to_unified;
    use crate::input::{MouseButton, UnifiedKey};
    use std::cell::RefCell;
    use tracing::{info, warn};
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, ShowCursor,
        TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
        WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP,
        WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    struct HookState {
        control: CaptureControl,
        tx: mpsc::UnboundedSender<CapturedEvent>,
        last_x: i32,
        last_y: i32,
        has_last: bool,
    }

    thread_local! {
        static HOOK_STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
    }

    pub fn set_cursor_hidden(hidden: bool) {
        unsafe {
            ShowCursor(if hidden { 0 } else { 1 });
        }
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            let swallow = HOOK_STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(state) = borrow.as_mut() else {
                    return false;
                };
                let remote = state.control.remote_active.load(Ordering::Relaxed);
                let msg = wparam as u32;

                if !remote {
                    if msg == WM_MOUSEMOVE {
                        let ctrl_down = GetAsyncKeyState(VK_CONTROL as i32) < 0;
                        let alt_down = GetAsyncKeyState(VK_MENU as i32) < 0;
                        let _ = state.tx.send(CapturedEvent::LocalMousePos {
                            x: info.pt.x,
                            y: info.pt.y,
                            modifier_held: ctrl_down || alt_down,
                        });
                        state.last_x = info.pt.x;
                        state.last_y = info.pt.y;
                        state.has_last = true;
                    }
                    return false;
                }

                let ev = match msg {
                    WM_MOUSEMOVE => {
                        let (dx, dy) = if state.has_last {
                            ((info.pt.x - state.last_x) as f64, (info.pt.y - state.last_y) as f64)
                        } else {
                            (0.0, 0.0)
                        };
                        state.last_x = info.pt.x;
                        state.last_y = info.pt.y;
                        state.has_last = true;
                        if dx != 0.0 || dy != 0.0 {
                            Some(InputEvent::MouseMoveRel { dx, dy })
                        } else {
                            None
                        }
                    }
                    WM_LBUTTONDOWN => Some(InputEvent::MouseButton { button: MouseButton::Left, pressed: true }),
                    WM_LBUTTONUP => Some(InputEvent::MouseButton { button: MouseButton::Left, pressed: false }),
                    WM_RBUTTONDOWN => Some(InputEvent::MouseButton { button: MouseButton::Right, pressed: true }),
                    WM_RBUTTONUP => Some(InputEvent::MouseButton { button: MouseButton::Right, pressed: false }),
                    WM_MBUTTONDOWN => Some(InputEvent::MouseButton { button: MouseButton::Middle, pressed: true }),
                    WM_MBUTTONUP => Some(InputEvent::MouseButton { button: MouseButton::Middle, pressed: false }),
                    WM_MOUSEWHEEL => {
                        let delta = ((info.mouseData >> 16) as i16) as f64 / 120.0;
                        Some(InputEvent::MouseWheel { dx: 0.0, dy: delta })
                    }
                    _ => None,
                };
                if let Some(ev) = ev {
                    let _ = state.tx.send(CapturedEvent::RemoteInput(ev));
                }
                true
            });
            if swallow {
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let swallow = HOOK_STATE.with(|cell| {
                let borrow = cell.borrow();
                let Some(state) = borrow.as_ref() else {
                    return false;
                };
                let msg = wparam as u32;
                let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                let released = msg == WM_KEYUP || msg == WM_SYSKEYUP;
                if !pressed && !released {
                    return false;
                }

                let key = windows_vk_to_unified(info.vkCode as u16);
                if pressed && key == UnifiedKey::L {
                    let ctrl = GetAsyncKeyState(VK_CONTROL as i32) < 0;
                    let alt = GetAsyncKeyState(VK_MENU as i32) < 0;
                    if ctrl && alt {
                        let _ = state.tx.send(CapturedEvent::ToggleScreenLockHotkey);
                        return true;
                    }
                }

                if !state.control.remote_active.load(Ordering::Relaxed) {
                    return false;
                }

                let _ = state.tx.send(CapturedEvent::RemoteInput(InputEvent::Key {
                    key,
                    pressed,
                }));
                true
            });
            if swallow {
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn run_capture_loop(
        control: CaptureControl,
        tx: mpsc::UnboundedSender<CapturedEvent>,
    ) {
        HOOK_STATE.with(|cell| {
            *cell.borrow_mut() = Some(HookState {
                control: control.clone(),
                tx,
                last_x: 0,
                last_y: 0,
                has_last: false,
            });
        });

        unsafe {
            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);
            let kbd_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), std::ptr::null_mut(), 0);
            if mouse_hook.is_null() || kbd_hook.is_null() {
                warn!("Failed to install Windows low-level input hooks");
                return;
            }
            control.permission_granted.store(true, Ordering::SeqCst);
            info!("Windows WH_MOUSE_LL & WH_KEYBOARD_LL hooks active");

            let mut msg: MSG = std::mem::zeroed();
            while !control.stop_flag.load(Ordering::Relaxed) && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            UnhookWindowsHookEx(mouse_hook);
            UnhookWindowsHookEx(kbd_hook);
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::*;
    pub fn set_cursor_hidden(_hidden: bool) {}
    pub fn run_capture_loop(_control: CaptureControl, _tx: mpsc::UnboundedSender<CapturedEvent>) {}
}
