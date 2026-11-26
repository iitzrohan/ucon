//! Key codes used in Cyclone 2 button remapping, macros, and activation bindings.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCategory {
    None,
    Gamepad,
    Stick,
    Keyboard,
    Media,
    Mouse,
    Special,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyDef {
    pub code: u8,
    pub name: &'static str,
    pub category: KeyCategory,
}

pub const KEY_NONE_EMPTY: u8 = 0;
pub const KEY_DISABLED: u8 = 255;
pub const KEY_MUTE: u8 = 230;
pub const KEY_SHIFT: u8 = 231;

pub const KEY_DEFS: &[KeyDef] = &[
    KeyDef { code: 0, name: "Default", category: KeyCategory::None },
    KeyDef { code: 255, name: "Disabled", category: KeyCategory::Special },
    // Gamepad buttons
    KeyDef { code: 1, name: "D-Pad Up", category: KeyCategory::Gamepad },
    KeyDef { code: 2, name: "D-Pad Down", category: KeyCategory::Gamepad },
    KeyDef { code: 3, name: "D-Pad Left", category: KeyCategory::Gamepad },
    KeyDef { code: 4, name: "D-Pad Right", category: KeyCategory::Gamepad },
    KeyDef { code: 5, name: "LB", category: KeyCategory::Gamepad },
    KeyDef { code: 6, name: "RB", category: KeyCategory::Gamepad },
    KeyDef { code: 7, name: "LS (L3)", category: KeyCategory::Gamepad },
    KeyDef { code: 8, name: "RS (R3)", category: KeyCategory::Gamepad },
    KeyDef { code: 9, name: "A", category: KeyCategory::Gamepad },
    KeyDef { code: 10, name: "B", category: KeyCategory::Gamepad },
    KeyDef { code: 11, name: "X", category: KeyCategory::Gamepad },
    KeyDef { code: 12, name: "Y", category: KeyCategory::Gamepad },
    KeyDef { code: 13, name: "Home", category: KeyCategory::Gamepad },
    KeyDef { code: 14, name: "View", category: KeyCategory::Gamepad },
    KeyDef { code: 15, name: "Menu", category: KeyCategory::Gamepad },
    KeyDef { code: 16, name: "Capture", category: KeyCategory::Gamepad },
    KeyDef { code: 17, name: "L4", category: KeyCategory::Gamepad },
    KeyDef { code: 18, name: "R4", category: KeyCategory::Gamepad },
    KeyDef { code: 19, name: "LT", category: KeyCategory::Gamepad },
    KeyDef { code: 20, name: "RT", category: KeyCategory::Gamepad },
    KeyDef { code: 29, name: "Left Touchpad", category: KeyCategory::Gamepad },
    KeyDef { code: 30, name: "Right Touchpad", category: KeyCategory::Gamepad },
    // Stick directions
    KeyDef { code: 21, name: "L-Stick Up", category: KeyCategory::Stick },
    KeyDef { code: 22, name: "L-Stick Down", category: KeyCategory::Stick },
    KeyDef { code: 23, name: "L-Stick Left", category: KeyCategory::Stick },
    KeyDef { code: 24, name: "L-Stick Right", category: KeyCategory::Stick },
    KeyDef { code: 25, name: "R-Stick Up", category: KeyCategory::Stick },
    KeyDef { code: 26, name: "R-Stick Down", category: KeyCategory::Stick },
    KeyDef { code: 27, name: "R-Stick Left", category: KeyCategory::Stick },
    KeyDef { code: 28, name: "R-Stick Right", category: KeyCategory::Stick },
    // Special
    KeyDef { code: 230, name: "Mute", category: KeyCategory::Special },
    KeyDef { code: 231, name: "Shift Layer", category: KeyCategory::Special },
    // Mouse
    KeyDef { code: 200, name: "Mouse Left", category: KeyCategory::Mouse },
    KeyDef { code: 201, name: "Mouse Middle", category: KeyCategory::Mouse },
    KeyDef { code: 202, name: "Mouse Right", category: KeyCategory::Mouse },
    KeyDef { code: 204, name: "Mouse Back (4)", category: KeyCategory::Mouse },
    KeyDef { code: 203, name: "Mouse Forward (5)", category: KeyCategory::Mouse },
    KeyDef { code: 205, name: "Scroll Up", category: KeyCategory::Mouse },
    KeyDef { code: 206, name: "Scroll Down", category: KeyCategory::Mouse },
    // Media
    KeyDef { code: 149, name: "Play / Pause", category: KeyCategory::Media },
    KeyDef { code: 150, name: "Stop", category: KeyCategory::Media },
    KeyDef { code: 151, name: "Next Track", category: KeyCategory::Media },
    KeyDef { code: 152, name: "Prev Track", category: KeyCategory::Media },
    KeyDef { code: 153, name: "Volume Up", category: KeyCategory::Media },
    KeyDef { code: 154, name: "Volume Down", category: KeyCategory::Media },
    KeyDef { code: 155, name: "Volume Mute", category: KeyCategory::Media },
    // Keyboard
    KeyDef { code: 50, name: "Esc", category: KeyCategory::Keyboard },
    KeyDef { code: 51, name: "F1", category: KeyCategory::Keyboard },
    KeyDef { code: 52, name: "F2", category: KeyCategory::Keyboard },
    KeyDef { code: 53, name: "F3", category: KeyCategory::Keyboard },
    KeyDef { code: 54, name: "F4", category: KeyCategory::Keyboard },
    KeyDef { code: 55, name: "F5", category: KeyCategory::Keyboard },
    KeyDef { code: 56, name: "F6", category: KeyCategory::Keyboard },
    KeyDef { code: 57, name: "F7", category: KeyCategory::Keyboard },
    KeyDef { code: 58, name: "F8", category: KeyCategory::Keyboard },
    KeyDef { code: 59, name: "F9", category: KeyCategory::Keyboard },
    KeyDef { code: 60, name: "F10", category: KeyCategory::Keyboard },
    KeyDef { code: 61, name: "F11", category: KeyCategory::Keyboard },
    KeyDef { code: 62, name: "F12", category: KeyCategory::Keyboard },
    KeyDef { code: 63, name: "`", category: KeyCategory::Keyboard },
    KeyDef { code: 64, name: "1", category: KeyCategory::Keyboard },
    KeyDef { code: 65, name: "2", category: KeyCategory::Keyboard },
    KeyDef { code: 66, name: "3", category: KeyCategory::Keyboard },
    KeyDef { code: 67, name: "4", category: KeyCategory::Keyboard },
    KeyDef { code: 68, name: "5", category: KeyCategory::Keyboard },
    KeyDef { code: 69, name: "6", category: KeyCategory::Keyboard },
    KeyDef { code: 70, name: "7", category: KeyCategory::Keyboard },
    KeyDef { code: 71, name: "8", category: KeyCategory::Keyboard },
    KeyDef { code: 72, name: "9", category: KeyCategory::Keyboard },
    KeyDef { code: 73, name: "0", category: KeyCategory::Keyboard },
    KeyDef { code: 74, name: "-", category: KeyCategory::Keyboard },
    KeyDef { code: 75, name: "=", category: KeyCategory::Keyboard },
    KeyDef { code: 76, name: "Backspace", category: KeyCategory::Keyboard },
    KeyDef { code: 77, name: "Tab", category: KeyCategory::Keyboard },
    KeyDef { code: 78, name: "Q", category: KeyCategory::Keyboard },
    KeyDef { code: 79, name: "W", category: KeyCategory::Keyboard },
    KeyDef { code: 80, name: "E", category: KeyCategory::Keyboard },
    KeyDef { code: 81, name: "R", category: KeyCategory::Keyboard },
    KeyDef { code: 82, name: "T", category: KeyCategory::Keyboard },
    KeyDef { code: 83, name: "Y", category: KeyCategory::Keyboard },
    KeyDef { code: 84, name: "U", category: KeyCategory::Keyboard },
    KeyDef { code: 85, name: "I", category: KeyCategory::Keyboard },
    KeyDef { code: 86, name: "O", category: KeyCategory::Keyboard },
    KeyDef { code: 87, name: "P", category: KeyCategory::Keyboard },
    KeyDef { code: 88, name: "[", category: KeyCategory::Keyboard },
    KeyDef { code: 89, name: "]", category: KeyCategory::Keyboard },
    KeyDef { code: 90, name: "\\", category: KeyCategory::Keyboard },
    KeyDef { code: 91, name: "CapsLock", category: KeyCategory::Keyboard },
    KeyDef { code: 92, name: "A (Key)", category: KeyCategory::Keyboard },
    KeyDef { code: 93, name: "S", category: KeyCategory::Keyboard },
    KeyDef { code: 94, name: "D", category: KeyCategory::Keyboard },
    KeyDef { code: 95, name: "F", category: KeyCategory::Keyboard },
    KeyDef { code: 96, name: "G", category: KeyCategory::Keyboard },
    KeyDef { code: 97, name: "H", category: KeyCategory::Keyboard },
    KeyDef { code: 98, name: "J", category: KeyCategory::Keyboard },
    KeyDef { code: 99, name: "K", category: KeyCategory::Keyboard },
    KeyDef { code: 100, name: "L", category: KeyCategory::Keyboard },
    KeyDef { code: 101, name: ";", category: KeyCategory::Keyboard },
    KeyDef { code: 102, name: "'", category: KeyCategory::Keyboard },
    KeyDef { code: 103, name: "Enter", category: KeyCategory::Keyboard },
    KeyDef { code: 104, name: "L-Shift", category: KeyCategory::Keyboard },
    KeyDef { code: 105, name: "Z", category: KeyCategory::Keyboard },
    KeyDef { code: 106, name: "X (Key)", category: KeyCategory::Keyboard },
    KeyDef { code: 107, name: "C", category: KeyCategory::Keyboard },
    KeyDef { code: 108, name: "V", category: KeyCategory::Keyboard },
    KeyDef { code: 109, name: "B (Key)", category: KeyCategory::Keyboard },
    KeyDef { code: 110, name: "N", category: KeyCategory::Keyboard },
    KeyDef { code: 111, name: "M (Key)", category: KeyCategory::Keyboard },
    KeyDef { code: 112, name: ",", category: KeyCategory::Keyboard },
    KeyDef { code: 113, name: ".", category: KeyCategory::Keyboard },
    KeyDef { code: 114, name: "/", category: KeyCategory::Keyboard },
    KeyDef { code: 115, name: "R-Shift", category: KeyCategory::Keyboard },
    KeyDef { code: 116, name: "L-Ctrl", category: KeyCategory::Keyboard },
    KeyDef { code: 117, name: "L-Cmd/Win", category: KeyCategory::Keyboard },
    KeyDef { code: 118, name: "L-Alt/Opt", category: KeyCategory::Keyboard },
    KeyDef { code: 119, name: "Space", category: KeyCategory::Keyboard },
    KeyDef { code: 120, name: "R-Alt/Opt", category: KeyCategory::Keyboard },
    KeyDef { code: 121, name: "R-Ctrl", category: KeyCategory::Keyboard },
    KeyDef { code: 122, name: "Insert", category: KeyCategory::Keyboard },
    KeyDef { code: 123, name: "Home (Key)", category: KeyCategory::Keyboard },
    KeyDef { code: 124, name: "Page Up", category: KeyCategory::Keyboard },
    KeyDef { code: 125, name: "Delete", category: KeyCategory::Keyboard },
    KeyDef { code: 126, name: "End", category: KeyCategory::Keyboard },
    KeyDef { code: 127, name: "Page Down", category: KeyCategory::Keyboard },
    KeyDef { code: 128, name: "Arrow Up", category: KeyCategory::Keyboard },
    KeyDef { code: 129, name: "Arrow Down", category: KeyCategory::Keyboard },
    KeyDef { code: 130, name: "Arrow Left", category: KeyCategory::Keyboard },
    KeyDef { code: 131, name: "Arrow Right", category: KeyCategory::Keyboard },
    KeyDef { code: 132, name: "NumLock", category: KeyCategory::Keyboard },
    KeyDef { code: 133, name: "Num /", category: KeyCategory::Keyboard },
    KeyDef { code: 134, name: "Num *", category: KeyCategory::Keyboard },
    KeyDef { code: 135, name: "Num -", category: KeyCategory::Keyboard },
    KeyDef { code: 136, name: "Num +", category: KeyCategory::Keyboard },
    KeyDef { code: 137, name: "Num .", category: KeyCategory::Keyboard },
    KeyDef { code: 138, name: "Num Enter", category: KeyCategory::Keyboard },
    KeyDef { code: 139, name: "Num 0", category: KeyCategory::Keyboard },
    KeyDef { code: 140, name: "Num 1", category: KeyCategory::Keyboard },
    KeyDef { code: 141, name: "Num 2", category: KeyCategory::Keyboard },
    KeyDef { code: 142, name: "Num 3", category: KeyCategory::Keyboard },
    KeyDef { code: 143, name: "Num 4", category: KeyCategory::Keyboard },
    KeyDef { code: 144, name: "Num 5", category: KeyCategory::Keyboard },
    KeyDef { code: 145, name: "Num 6", category: KeyCategory::Keyboard },
    KeyDef { code: 146, name: "Num 7", category: KeyCategory::Keyboard },
    KeyDef { code: 147, name: "Num 8", category: KeyCategory::Keyboard },
    KeyDef { code: 148, name: "Num 9", category: KeyCategory::Keyboard },
];

pub fn key_name(code: u8) -> String {
    if let Some(def) = KEY_DEFS.iter().find(|k| k.code == code) {
        def.name.to_string()
    } else {
        format!("0x{code:02X}")
    }
}

pub fn parse_key_name(input: &str) -> Option<u8> {
    let trimmed = input.trim();
    if let Ok(num) = trimmed.parse::<u8>() {
        return Some(num);
    }
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X"))
        && let Ok(num) = u8::from_str_radix(hex, 16)
    {
        return Some(num);
    }
    let lower = trimmed.to_ascii_lowercase();
    KEY_DEFS
        .iter()
        .find(|k| {
            let n = k.name.to_ascii_lowercase();
            n == lower || n.replace([' ', '-', '/', '(', ')'], "") == lower.replace([' ', '-', '_'], "")
        })
        .map(|k| k.code)
}
