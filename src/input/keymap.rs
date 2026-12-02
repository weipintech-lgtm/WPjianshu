use crate::input::UnifiedKey;
use crate::protocol::OsKind;

/// Translates modifier keys across OS boundaries (e.g., macOS Command <-> Windows Control).
pub fn translate_key(
    key: UnifiedKey,
    source_os: OsKind,
    target_os: OsKind,
    swap_cmd_ctrl: bool,
) -> UnifiedKey {
    if !swap_cmd_ctrl || source_os == target_os {
        return key;
    }

    let crosses_mac = source_os == OsKind::MacOS || target_os == OsKind::MacOS;
    if !crosses_mac {
        return key;
    }

    match key {
        UnifiedKey::LeftMeta => UnifiedKey::LeftControl,
        UnifiedKey::RightMeta => UnifiedKey::RightControl,
        UnifiedKey::LeftControl => UnifiedKey::LeftMeta,
        UnifiedKey::RightControl => UnifiedKey::RightMeta,
        other => other,
    }
}

/// Adapts scroll wheel direction between macOS (natural scrolling) and Windows (classic scrolling).
pub fn adapt_scroll_delta(
    dx: f64,
    dy: f64,
    source_os: OsKind,
    target_os: OsKind,
    natural_scroll_adapt: bool,
) -> (f64, f64) {
    if natural_scroll_adapt && source_os != target_os {
        let crosses_mac = source_os == OsKind::MacOS || target_os == OsKind::MacOS;
        if crosses_mac {
            return (dx, -dy);
        }
    }
    (dx, dy)
}

/// Maps macOS virtual keycodes (Carbon/HIToolbox Events.h) to UnifiedKey.
pub fn macos_keycode_to_unified(code: u16) -> UnifiedKey {
    use UnifiedKey::*;
    match code {
        0x00 => A, 0x0B => B, 0x08 => C, 0x02 => D, 0x0E => E, 0x03 => F,
        0x05 => G, 0x04 => H, 0x22 => I, 0x26 => J, 0x28 => K, 0x25 => L,
        0x2E => M, 0x2D => N, 0x1F => O, 0x23 => P, 0x0C => Q, 0x0F => R,
        0x01 => S, 0x11 => T, 0x20 => U, 0x09 => V, 0x0D => W, 0x07 => X,
        0x10 => Y, 0x06 => Z,
        0x1D => Num0, 0x12 => Num1, 0x13 => Num2, 0x14 => Num3, 0x15 => Num4,
        0x17 => Num5, 0x16 => Num6, 0x1A => Num7, 0x1C => Num8, 0x19 => Num9,
        0x7A => F1, 0x78 => F2, 0x63 => F3, 0x76 => F4, 0x60 => F5, 0x61 => F6,
        0x62 => F7, 0x64 => F8, 0x65 => F9, 0x6D => F10, 0x67 => F11, 0x6F => F12,
        0x38 => LeftShift, 0x3C => RightShift,
        0x3B => LeftControl, 0x3E => RightControl,
        0x3A => LeftAlt, 0x3D => RightAlt,
        0x37 => LeftMeta, 0x36 => RightMeta,
        0x39 => CapsLock,
        0x35 => Escape, 0x30 => Tab, 0x31 => Space, 0x24 => Enter,
        0x33 => Backspace, 0x75 => Delete,
        0x73 => Home, 0x77 => End, 0x74 => PageUp, 0x79 => PageDown,
        0x7E => ArrowUp, 0x7D => ArrowDown, 0x7B => ArrowLeft, 0x7C => ArrowRight,
        0x1B => Minus, 0x18 => Equal, 0x21 => LeftBracket, 0x1E => RightBracket,
        0x2A => Backslash, 0x29 => Semicolon, 0x27 => Quote, 0x32 => Grave,
        0x2B => Comma, 0x2F => Period, 0x2C => Slash,
        other => Unknown(other),
    }
}

/// Maps UnifiedKey to macOS virtual keycode.
pub fn unified_to_macos_keycode(key: UnifiedKey) -> Option<u16> {
    use UnifiedKey::*;
    let code = match key {
        A => 0x00, B => 0x0B, C => 0x08, D => 0x02, E => 0x0E, F => 0x03,
        G => 0x05, H => 0x04, I => 0x22, J => 0x26, K => 0x28, L => 0x25,
        M => 0x2E, N => 0x2D, O => 0x1F, P => 0x23, Q => 0x0C, R => 0x0F,
        S => 0x01, T => 0x11, U => 0x20, V => 0x09, W => 0x0D, X => 0x07,
        Y => 0x10, Z => 0x06,
        Num0 => 0x1D, Num1 => 0x12, Num2 => 0x13, Num3 => 0x14, Num4 => 0x15,
        Num5 => 0x17, Num6 => 0x16, Num7 => 0x1A, Num8 => 0x1C, Num9 => 0x19,
        F1 => 0x7A, F2 => 0x78, F3 => 0x63, F4 => 0x76, F5 => 0x60, F6 => 0x61,
        F7 => 0x62, F8 => 0x64, F9 => 0x65, F10 => 0x6D, F11 => 0x67, F12 => 0x6F,
        LeftShift => 0x38, RightShift => 0x3C,
        LeftControl => 0x3B, RightControl => 0x3E,
        LeftAlt => 0x3A, RightAlt => 0x3D,
        LeftMeta => 0x37, RightMeta => 0x36,
        CapsLock => 0x39,
        Escape => 0x35, Tab => 0x30, Space => 0x31, Enter => 0x24,
        Backspace => 0x33, Delete => 0x75,
        Insert => 0x72, Home => 0x73, End => 0x77, PageUp => 0x74, PageDown => 0x79,
        ArrowUp => 0x7E, ArrowDown => 0x7D, ArrowLeft => 0x7B, ArrowRight => 0x7C,
        Minus => 0x1B, Equal => 0x18, LeftBracket => 0x21, RightBracket => 0x1E,
        Backslash => 0x2A, Semicolon => 0x29, Quote => 0x27, Grave => 0x32,
        Comma => 0x2B, Period => 0x2F, Slash => 0x2C,
        Unknown(c) => c,
    };
    Some(code)
}

/// Maps Windows Virtual-Key (VK_*) codes to UnifiedKey.
pub fn windows_vk_to_unified(vk: u16) -> UnifiedKey {
    use UnifiedKey::*;
    match vk {
        0x41 => A, 0x42 => B, 0x43 => C, 0x44 => D, 0x45 => E, 0x46 => F,
        0x47 => G, 0x48 => H, 0x49 => I, 0x4A => J, 0x4B => K, 0x4C => L,
        0x4D => M, 0x4E => N, 0x4F => O, 0x50 => P, 0x51 => Q, 0x52 => R,
        0x53 => S, 0x54 => T, 0x55 => U, 0x56 => V, 0x57 => W, 0x58 => X,
        0x59 => Y, 0x5A => Z,
        0x30 => Num0, 0x31 => Num1, 0x32 => Num2, 0x33 => Num3, 0x34 => Num4,
        0x35 => Num5, 0x36 => Num6, 0x37 => Num7, 0x38 => Num8, 0x39 => Num9,
        0x70 => F1, 0x71 => F2, 0x72 => F3, 0x73 => F4, 0x74 => F5, 0x75 => F6,
        0x76 => F7, 0x77 => F8, 0x78 => F9, 0x79 => F10, 0x7A => F11, 0x7B => F12,
        0xA0 | 0x10 => LeftShift, 0xA1 => RightShift,
        0xA2 | 0x11 => LeftControl, 0xA3 => RightControl,
        0xA4 | 0x12 => LeftAlt, 0xA5 => RightAlt,
        0x5B => LeftMeta, 0x5C => RightMeta,
        0x14 => CapsLock,
        0x1B => Escape, 0x09 => Tab, 0x20 => Space, 0x0D => Enter,
        0x08 => Backspace, 0x2E => Delete,
        0x2D => Insert, 0x24 => Home, 0x23 => End, 0x21 => PageUp, 0x22 => PageDown,
        0x26 => ArrowUp, 0x28 => ArrowDown, 0x25 => ArrowLeft, 0x27 => ArrowRight,
        0xBD => Minus, 0xBB => Equal, 0xDB => LeftBracket, 0xDD => RightBracket,
        0xDC => Backslash, 0xBA => Semicolon, 0xDE => Quote, 0xC0 => Grave,
        0xBC => Comma, 0xBE => Period, 0xBF => Slash,
        other => Unknown(other),
    }
}

/// Maps UnifiedKey to Windows Virtual-Key (VK_*) code.
pub fn unified_to_windows_vk(key: UnifiedKey) -> Option<u16> {
    use UnifiedKey::*;
    let vk = match key {
        A => 0x41, B => 0x42, C => 0x43, D => 0x44, E => 0x45, F => 0x46,
        G => 0x47, H => 0x48, I => 0x49, J => 0x4A, K => 0x4B, L => 0x4C,
        M => 0x4D, N => 0x4E, O => 0x4F, P => 0x50, Q => 0x51, R => 0x52,
        S => 0x53, T => 0x54, U => 0x55, V => 0x56, W => 0x57, X => 0x58,
        Y => 0x59, Z => 0x5A,
        Num0 => 0x30, Num1 => 0x31, Num2 => 0x32, Num3 => 0x33, Num4 => 0x34,
        Num5 => 0x35, Num6 => 0x36, Num7 => 0x37, Num8 => 0x38, Num9 => 0x39,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75,
        F7 => 0x76, F8 => 0x77, F9 => 0x78, F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        LeftShift => 0xA0, RightShift => 0xA1,
        LeftControl => 0xA2, RightControl => 0xA3,
        LeftAlt => 0xA4, RightAlt => 0xA5,
        LeftMeta => 0x5B, RightMeta => 0x5C,
        CapsLock => 0x14,
        Escape => 0x1B, Tab => 0x09, Space => 0x20, Enter => 0x0D,
        Backspace => 0x08, Delete => 0x2E,
        Insert => 0x2D, Home => 0x24, End => 0x23, PageUp => 0x21, PageDown => 0x22,
        ArrowUp => 0x26, ArrowDown => 0x28, ArrowLeft => 0x25, ArrowRight => 0x27,
        Minus => 0xBD, Equal => 0xBB, LeftBracket => 0xDB, RightBracket => 0xDD,
        Backslash => 0xDC, Semicolon => 0xBA, Quote => 0xDE, Grave => 0xC0,
        Comma => 0xBC, Period => 0xBE, Slash => 0xBF,
        Unknown(c) => c,
    };
    Some(vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_ctrl_swap_between_macos_and_windows() {
        assert_eq!(
            translate_key(UnifiedKey::LeftMeta, OsKind::MacOS, OsKind::Windows, true),
            UnifiedKey::LeftControl
        );
        assert_eq!(
            translate_key(UnifiedKey::LeftControl, OsKind::Windows, OsKind::MacOS, true),
            UnifiedKey::LeftMeta
        );
        // Same OS should not swap
        assert_eq!(
            translate_key(UnifiedKey::LeftMeta, OsKind::MacOS, OsKind::MacOS, true),
            UnifiedKey::LeftMeta
        );
        // Disabled swap should preserve original
        assert_eq!(
            translate_key(UnifiedKey::LeftMeta, OsKind::MacOS, OsKind::Windows, false),
            UnifiedKey::LeftMeta
        );
    }

    #[test]
    fn test_macos_and_windows_roundtrip_keycodes() {
        let keys = [
            UnifiedKey::A,
            UnifiedKey::C,
            UnifiedKey::V,
            UnifiedKey::Enter,
            UnifiedKey::LeftMeta,
            UnifiedKey::LeftControl,
            UnifiedKey::F12,
        ];
        for k in keys {
            let mac = unified_to_macos_keycode(k).unwrap();
            assert_eq!(macos_keycode_to_unified(mac), k);
            let win = unified_to_windows_vk(k).unwrap();
            assert_eq!(windows_vk_to_unified(win), k);
        }
    }
}
