use crate::input::keymap::{adapt_scroll_delta, translate_key};
use crate::input::{InputEvent, MouseButton, UnifiedKey};
use crate::protocol::{OsKind, VirtualBounds};

/// Cross-platform input injector that synthesizes mouse and keyboard events on the local machine.
pub struct InputInjector {
    cursor_x: f64,
    cursor_y: f64,
    bounds: VirtualBounds,
}

impl InputInjector {
    pub fn new(bounds: VirtualBounds) -> Self {
        Self {
            cursor_x: (bounds.min_x + bounds.width() / 2) as f64,
            cursor_y: (bounds.min_y + bounds.height() / 2) as f64,
            bounds,
        }
    }

    pub fn update_bounds(&mut self, bounds: VirtualBounds) {
        self.bounds = bounds;
    }

    pub fn cursor_position(&self) -> (i32, i32) {
        (self.cursor_x.round() as i32, self.cursor_y.round() as i32)
    }

    pub fn warp_to(&mut self, x: i32, y: i32) {
        self.cursor_x = x.clamp(self.bounds.min_x, self.bounds.max_x - 1) as f64;
        self.cursor_y = y.clamp(self.bounds.min_y, self.bounds.max_y - 1) as f64;
        platform::move_mouse_abs(self.cursor_x, self.cursor_y);
    }

    /// Injects an incoming remote InputEvent after applying OS keymap & scroll adaptation.
    /// Returns the updated `(x, y)` cursor coordinates.
    pub fn inject(
        &mut self,
        event: InputEvent,
        source_os: OsKind,
        swap_cmd_ctrl: bool,
        natural_scroll_adapt: bool,
        sensitivity: f32,
    ) -> (i32, i32) {
        let target_os = OsKind::current();
        match event {
            InputEvent::MouseMoveAbs { x, y } => {
                self.warp_to(x, y);
            }
            InputEvent::MouseMoveRel { dx, dy } => {
                let scale = sensitivity.clamp(0.25, 3.0) as f64;
                self.cursor_x = (self.cursor_x + dx * scale)
                    .clamp(self.bounds.min_x as f64, (self.bounds.max_x - 1) as f64);
                self.cursor_y = (self.cursor_y + dy * scale)
                    .clamp(self.bounds.min_y as f64, (self.bounds.max_y - 1) as f64);
                platform::move_mouse_abs(self.cursor_x, self.cursor_y);
            }
            InputEvent::MouseButton { button, pressed } => {
                platform::mouse_button(self.cursor_x, self.cursor_y, button, pressed);
            }
            InputEvent::MouseWheel { dx, dy } => {
                let (adx, ady) = adapt_scroll_delta(dx, dy, source_os, target_os, natural_scroll_adapt);
                platform::mouse_wheel(adx, ady);
            }
            InputEvent::Key { key, pressed } => {
                let translated = translate_key(key, source_os, target_os, swap_cmd_ctrl);
                platform::key_event(translated, pressed);
            }
        }
        self.cursor_position()
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use crate::input::keymap::unified_to_macos_keycode;
    use core_graphics::event::{
        CGEvent, CGEventTapLocation, CGEventType, CGMouseButton,
    };
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::CGPoint;

    extern "C" {
        fn CGEventCreateScrollWheelEvent(
            source: *const std::ffi::c_void,
            units: u32,
            wheel_count: u32,
            wheel1: i32,
            wheel2: i32,
        ) -> *mut std::ffi::c_void;
        fn CGEventPost(tap: u32, event: *mut std::ffi::c_void);
        fn CFRelease(cf: *const std::ffi::c_void);
    }

    fn make_source() -> Option<CGEventSource> {
        CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()
    }

    pub fn move_mouse_abs(x: f64, y: f64) {
        if let Some(src) = make_source() {
            if let Ok(ev) = CGEvent::new_mouse_event(
                src,
                CGEventType::MouseMoved,
                CGPoint::new(x, y),
                CGMouseButton::Left,
            ) {
                ev.post(CGEventTapLocation::HID);
            }
        }
    }

    pub fn mouse_button(x: f64, y: f64, button: MouseButton, pressed: bool) {
        let Some(src) = make_source() else { return };
        let (ev_type, cg_btn) = match (button, pressed) {
            (MouseButton::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
            (MouseButton::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
            (MouseButton::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
            (MouseButton::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
            (_, true) => (CGEventType::OtherMouseDown, CGMouseButton::Center),
            (_, false) => (CGEventType::OtherMouseUp, CGMouseButton::Center),
        };
        if let Ok(ev) = CGEvent::new_mouse_event(src, ev_type, CGPoint::new(x, y), cg_btn) {
            ev.post(CGEventTapLocation::HID);
        }
    }

    pub fn mouse_wheel(dx: f64, dy: f64) {
        unsafe {
            // units = 1 (kCGScrollEventUnitLine), tap = 0 (kCGHIDEventTap)
            let ev = CGEventCreateScrollWheelEvent(
                std::ptr::null(),
                1,
                2,
                dy.round() as i32,
                dx.round() as i32,
            );
            if !ev.is_null() {
                CGEventPost(0, ev);
                CFRelease(ev);
            }
        }
    }

    pub fn key_event(key: UnifiedKey, pressed: bool) {
        if let (Some(src), Some(code)) = (make_source(), unified_to_macos_keycode(key)) {
            if let Ok(ev) = CGEvent::new_keyboard_event(src, code, pressed) {
                ev.post(CGEventTapLocation::HID);
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use crate::input::keymap::unified_to_windows_vk;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP,
        MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
        MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
        MOUSEINPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;

    pub fn move_mouse_abs(x: f64, y: f64) {
        unsafe {
            SetCursorPos(x.round() as i32, y.round() as i32);
        }
    }

    pub fn mouse_button(_x: f64, _y: f64, button: MouseButton, pressed: bool) {
        let flags = match (button, pressed) {
            (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
            (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
            (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
            (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
            (_, true) => MOUSEEVENTF_MIDDLEDOWN,
            (_, false) => MOUSEEVENTF_MIDDLEUP,
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn mouse_wheel(dx: f64, dy: f64) {
        if dy.abs() > 0.01 {
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: (dy * 120.0) as i32 as u32,
                        dwFlags: MOUSEEVENTF_WHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            unsafe {
                SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
            }
        }
        if dx.abs() > 0.01 {
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: 0,
                        dy: 0,
                        mouseData: (dx * 120.0) as i32 as u32,
                        dwFlags: MOUSEEVENTF_HWHEEL,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            unsafe {
                SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
            }
        }
    }

    pub fn key_event(key: UnifiedKey, pressed: bool) {
        let Some(vk) = unified_to_windows_vk(key) else {
            return;
        };
        let flags = if pressed { 0 } else { KEYEVENTF_KEYUP };
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::*;
    pub fn move_mouse_abs(_x: f64, _y: f64) {}
    pub fn mouse_button(_x: f64, _y: f64, _button: MouseButton, _pressed: bool) {}
    pub fn mouse_wheel(_dx: f64, _dy: f64) {}
    pub fn key_event(_key: UnifiedKey, _pressed: bool) {}
}
