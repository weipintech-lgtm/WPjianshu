pub mod capture;
pub mod inject;
pub mod keymap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnifiedKey {
    // Letters
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    // Digits
    Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9,
    // Function keys
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    // Modifiers
    LeftShift, RightShift,
    LeftControl, RightControl,
    LeftAlt, RightAlt,
    LeftMeta, RightMeta,
    CapsLock,
    // Navigation & editing
    Escape, Tab, Space, Enter, Backspace, Delete,
    Insert, Home, End, PageUp, PageDown,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    // Punctuation
    Minus, Equal, LeftBracket, RightBracket, Backslash,
    Semicolon, Quote, Grave, Comma, Period, Slash,
    // Fallback raw scan/key code
    Unknown(u16),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputEvent {
    /// Absolute screen coordinates (used on initial entry or local edge tracking)
    MouseMoveAbs { x: i32, y: i32 },
    /// Relative mouse delta (used for low-latency remote control)
    MouseMoveRel { dx: f64, dy: f64 },
    MouseButton { button: MouseButton, pressed: bool },
    MouseWheel { dx: f64, dy: f64 },
    Key { key: UnifiedKey, pressed: bool },
}
