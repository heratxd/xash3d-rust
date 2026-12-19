//! Сверка с `keydefs.h`: все 107 `#define` в исходном порядке.
//! Ожидаемый список переписан из C вручную (не из lib.rs).

use w2_b004::*;

const EXPECTED_IN_FILE_ORDER: [i32; 107] = [
    9, 13, 27, 32, // K_TAB K_ENTER K_ESCAPE K_SPACE
    127, 128, 129, 130, 131, // K_BACKSPACE..K_RIGHTARROW
    132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, // K_ALT..K_F12
    147, 148, 149, 150, 151, 152, // K_INS K_DEL K_PGDN K_PGUP K_HOME K_END
    160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175, 176, 177, // K_KP_*..K_WIN
    203, 204, 205, 206, // K_JOY1..4
    207, 207, 208, 208, 209, 209, 210, 210, 211, 211, 212, 212, 213, 213, 214, 214, 215, 215,
    216, 216, 217, 217, 218, 218, 219, 219, 220, 220, 221, 221, // K_AUX1..15 + алиасы
    222, 223, 224, 225, 226, 227, 228, 229, 230, 231, 232, 233, 234, 235, 236, 237, 238, // K_AUX16..32
    239, 240, // K_MWHEELDOWN K_MWHEELUP
    255, // K_PAUSE (до секции мыши в C)
    241, 243, 242, 244, 245, // K_MOUSE1..5 (MOUSE2=243, MOUSE3=242)
];

const ACTUAL_IN_FILE_ORDER: [i32; 107] = [
    K_TAB, K_ENTER, K_ESCAPE, K_SPACE, K_BACKSPACE, K_UPARROW, K_DOWNARROW, K_LEFTARROW,
    K_RIGHTARROW, K_ALT, K_CTRL, K_SHIFT, K_F1, K_F2, K_F3, K_F4, K_F5, K_F6, K_F7, K_F8, K_F9,
    K_F10, K_F11, K_F12, K_INS, K_DEL, K_PGDN, K_PGUP, K_HOME, K_END, K_KP_HOME, K_KP_UPARROW,
    K_KP_PGUP, K_KP_LEFTARROW, K_KP_5, K_KP_RIGHTARROW, K_KP_END, K_KP_DOWNARROW, K_KP_PGDN,
    K_KP_ENTER, K_KP_INS, K_KP_DEL, K_KP_SLASH, K_KP_MINUS, K_KP_PLUS, K_CAPSLOCK, K_KP_NUMLOCK,
    K_WIN, K_JOY1, K_JOY2, K_JOY3, K_JOY4, K_AUX1, K_A_BUTTON, K_AUX2, K_B_BUTTON, K_AUX3,
    K_X_BUTTON, K_AUX4, K_Y_BUTTON, K_AUX5, K_L1_BUTTON, K_AUX6, K_R1_BUTTON, K_AUX7,
    K_BACK_BUTTON, K_AUX8, K_MODE_BUTTON, K_AUX9, K_START_BUTTON, K_AUX10, K_LSTICK, K_AUX11,
    K_RSTICK, K_AUX12, K_L2_BUTTON, K_AUX13, K_R2_BUTTON, K_AUX14, K_C_BUTTON, K_AUX15,
    K_Z_BUTTON, K_AUX16, K_AUX17, K_AUX18, K_AUX19, K_AUX20, K_AUX21, K_AUX22, K_AUX23, K_AUX24,
    K_AUX25, K_AUX26, K_AUX27, K_AUX28, K_AUX29, K_AUX30, K_AUX31, K_AUX32, K_MWHEELDOWN,
    K_MWHEELUP, K_PAUSE, K_MOUSE1, K_MOUSE2, K_MOUSE3, K_MOUSE4, K_MOUSE5,
];

#[test]
fn count_first_last() {
    assert_eq!(EXPECTED_IN_FILE_ORDER.len(), 107);
    assert_eq!(ACTUAL_IN_FILE_ORDER.len(), 107);
    // first define in file / last define in file:
    assert_eq!(ACTUAL_IN_FILE_ORDER.first(), Some(&K_TAB));
    assert_eq!(*ACTUAL_IN_FILE_ORDER.first().unwrap(), 9);
    assert_eq!(ACTUAL_IN_FILE_ORDER.last(), Some(&K_MOUSE5));
    assert_eq!(*ACTUAL_IN_FILE_ORDER.last().unwrap(), 245);
    // numeric max:
    assert_eq!(*ACTUAL_IN_FILE_ORDER.iter().max().unwrap(), K_PAUSE);
    assert_eq!(K_PAUSE, 255);
}

#[test]
fn every_value_matches_c_in_file_order() {
    assert_eq!(ACTUAL_IN_FILE_ORDER, EXPECTED_IN_FILE_ORDER);
}

#[test]
fn known_codes() {
    assert_eq!(K_TAB, 9);
    assert_eq!(K_ENTER, 13);
    assert_eq!(K_ESCAPE, 27);
    assert_eq!(K_SPACE, 32);
    assert_eq!(K_BACKSPACE, 127);
    assert_eq!(K_UPARROW, 128);
    assert_eq!(K_F1, 135);
    assert_eq!(K_F12, 146);
    assert_eq!(K_END, 152);
    assert_eq!(K_KP_HOME, 160);
    assert_eq!(K_KP_5, 164);
    assert_eq!(K_WIN, 177);
    assert_eq!(K_JOY1, 203);
    assert_eq!(K_JOY4, 206);
    assert_eq!(K_AUX32, 238);
    assert_eq!(K_MWHEELDOWN, 239);
    assert_eq!(K_MWHEELUP, 240);
    // мышь: в C MOUSE2/MOUSE3 идут не по возрастанию
    assert_eq!(K_MOUSE1, 241);
    assert_eq!(K_MOUSE2, 243);
    assert_eq!(K_MOUSE3, 242);
    assert_eq!(K_MOUSE4, 244);
    assert_eq!(K_MOUSE5, 245);
}

#[test]
fn aux_aliases_are_local_dedup() {
    assert_eq!(K_A_BUTTON, K_AUX1);
    assert_eq!(K_B_BUTTON, K_AUX2);
    assert_eq!(K_X_BUTTON, K_AUX3);
    assert_eq!(K_Y_BUTTON, K_AUX4);
    assert_eq!(K_L1_BUTTON, K_AUX5);
    assert_eq!(K_R1_BUTTON, K_AUX6);
    assert_eq!(K_BACK_BUTTON, K_AUX7);
    assert_eq!(K_MODE_BUTTON, K_AUX8);
    assert_eq!(K_START_BUTTON, K_AUX9);
    assert_eq!(K_LSTICK, K_AUX10);
    assert_eq!(K_RSTICK, K_AUX11);
    assert_eq!(K_L2_BUTTON, K_AUX12);
    assert_eq!(K_R2_BUTTON, K_AUX13);
    assert_eq!(K_C_BUTTON, K_AUX14);
    assert_eq!(K_Z_BUTTON, K_AUX15);
    assert_eq!(K_Z_BUTTON, 221);
}
