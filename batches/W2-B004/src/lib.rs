//! Порт `xash3d/engine/keydefs.h` (164 строки), standalone crate.
//!
//! В заголовке только `#define` кодов клавиш для `Key_Event`: типов,
//! структур и функций нет. Перенесено точно 107 констант:
//! 92 числовых + 15 локальных алиасов кнопок (`K_A_BUTTON = K_AUX1` и т.д.,
//! integrator: dedup — алиасы определены через базовый `K_AUXn`, а не
//! продублированы числами).
//!
//! Порядок и значения сохранены как в C, включая особенности оригинала:
//! - дыры в нумерации: после `K_END` (152) сразу `K_KP_HOME` (160),
//!   после `K_WIN` (177) сразу `K_JOY1` (203);
//! - `K_PAUSE` (255) определён перед секцией мыши;
//! - `K_MOUSE2 = 243`, `K_MOUSE3 = 242` (в файле именно в таком порядке
//!   и с такими значениями — не «исправлено»).
//!
//! Обычные клавиши, по комментарию в C, передаются как lowercased ascii —
//! поэтому для них констант здесь нет.

#![forbid(unsafe_code)]

/// C: `#define K_TAB 9`
pub const K_TAB: i32 = 9;
/// C: `#define K_ENTER 13`
pub const K_ENTER: i32 = 13;
/// C: `#define K_ESCAPE 27`
pub const K_ESCAPE: i32 = 27;
/// C: `#define K_SPACE 32`
pub const K_SPACE: i32 = 32;

// normal keys should be passed as lowercased ascii

/// C: `#define K_BACKSPACE 127`
pub const K_BACKSPACE: i32 = 127;
/// C: `#define K_UPARROW 128`
pub const K_UPARROW: i32 = 128;
/// C: `#define K_DOWNARROW 129`
pub const K_DOWNARROW: i32 = 129;
/// C: `#define K_LEFTARROW 130`
pub const K_LEFTARROW: i32 = 130;
/// C: `#define K_RIGHTARROW 131`
pub const K_RIGHTARROW: i32 = 131;

/// C: `#define K_ALT 132`
pub const K_ALT: i32 = 132;
/// C: `#define K_CTRL 133`
pub const K_CTRL: i32 = 133;
/// C: `#define K_SHIFT 134`
pub const K_SHIFT: i32 = 134;
/// C: `#define K_F1 135`
pub const K_F1: i32 = 135;
/// C: `#define K_F2 136`
pub const K_F2: i32 = 136;
/// C: `#define K_F3 137`
pub const K_F3: i32 = 137;
/// C: `#define K_F4 138`
pub const K_F4: i32 = 138;
/// C: `#define K_F5 139`
pub const K_F5: i32 = 139;
/// C: `#define K_F6 140`
pub const K_F6: i32 = 140;
/// C: `#define K_F7 141`
pub const K_F7: i32 = 141;
/// C: `#define K_F8 142`
pub const K_F8: i32 = 142;
/// C: `#define K_F9 143`
pub const K_F9: i32 = 143;
/// C: `#define K_F10 144`
pub const K_F10: i32 = 144;
/// C: `#define K_F11 145`
pub const K_F11: i32 = 145;
/// C: `#define K_F12 146`
pub const K_F12: i32 = 146;
/// C: `#define K_INS 147`
pub const K_INS: i32 = 147;
/// C: `#define K_DEL 148`
pub const K_DEL: i32 = 148;
/// C: `#define K_PGDN 149`
pub const K_PGDN: i32 = 149;
/// C: `#define K_PGUP 150`
pub const K_PGUP: i32 = 150;
/// C: `#define K_HOME 151`
pub const K_HOME: i32 = 151;
/// C: `#define K_END 152`
pub const K_END: i32 = 152;

/// C: `#define K_KP_HOME 160`
pub const K_KP_HOME: i32 = 160;
/// C: `#define K_KP_UPARROW 161`
pub const K_KP_UPARROW: i32 = 161;
/// C: `#define K_KP_PGUP 162`
pub const K_KP_PGUP: i32 = 162;
/// C: `#define K_KP_LEFTARROW 163`
pub const K_KP_LEFTARROW: i32 = 163;
/// C: `#define K_KP_5 164`
pub const K_KP_5: i32 = 164;
/// C: `#define K_KP_RIGHTARROW 165`
pub const K_KP_RIGHTARROW: i32 = 165;
/// C: `#define K_KP_END 166`
pub const K_KP_END: i32 = 166;
/// C: `#define K_KP_DOWNARROW 167`
pub const K_KP_DOWNARROW: i32 = 167;
/// C: `#define K_KP_PGDN 168`
pub const K_KP_PGDN: i32 = 168;
/// C: `#define K_KP_ENTER 169`
pub const K_KP_ENTER: i32 = 169;
/// C: `#define K_KP_INS 170`
pub const K_KP_INS: i32 = 170;
/// C: `#define K_KP_DEL 171`
pub const K_KP_DEL: i32 = 171;
/// C: `#define K_KP_SLASH 172`
pub const K_KP_SLASH: i32 = 172;
/// C: `#define K_KP_MINUS 173`
pub const K_KP_MINUS: i32 = 173;
/// C: `#define K_KP_PLUS 174`
pub const K_KP_PLUS: i32 = 174;
/// C: `#define K_CAPSLOCK 175`
pub const K_CAPSLOCK: i32 = 175;
/// C: `#define K_KP_NUMLOCK 176`
pub const K_KP_NUMLOCK: i32 = 176;
/// C: `#define K_WIN 177`
pub const K_WIN: i32 = 177;

// joystick buttons

/// C: `#define K_JOY1 203`
pub const K_JOY1: i32 = 203;
/// C: `#define K_JOY2 204`
pub const K_JOY2: i32 = 204;
/// C: `#define K_JOY3 205`
pub const K_JOY3: i32 = 205;
/// C: `#define K_JOY4 206`
pub const K_JOY4: i32 = 206;

// aux keys are for multi-buttoned joysticks to generate so they can use
// the normal binding process
// Локальные алиасы (integrator: dedup): значение — базовый `K_AUXn`.

/// C: `#define K_AUX1 207`
pub const K_AUX1: i32 = 207;
/// C: `#define K_A_BUTTON K_AUX1` (integrator: dedup — локальный алиас)
pub const K_A_BUTTON: i32 = K_AUX1;
/// C: `#define K_AUX2 208`
pub const K_AUX2: i32 = 208;
/// C: `#define K_B_BUTTON K_AUX2` (integrator: dedup — локальный алиас)
pub const K_B_BUTTON: i32 = K_AUX2;
/// C: `#define K_AUX3 209`
pub const K_AUX3: i32 = 209;
/// C: `#define K_X_BUTTON K_AUX3` (integrator: dedup — локальный алиас)
pub const K_X_BUTTON: i32 = K_AUX3;
/// C: `#define K_AUX4 210`
pub const K_AUX4: i32 = 210;
/// C: `#define K_Y_BUTTON K_AUX4` (integrator: dedup — локальный алиас)
pub const K_Y_BUTTON: i32 = K_AUX4;
/// C: `#define K_AUX5 211`
pub const K_AUX5: i32 = 211;
/// C: `#define K_L1_BUTTON K_AUX5` (integrator: dedup — локальный алиас)
pub const K_L1_BUTTON: i32 = K_AUX5;
/// C: `#define K_AUX6 212`
pub const K_AUX6: i32 = 212;
/// C: `#define K_R1_BUTTON K_AUX6` (integrator: dedup — локальный алиас)
pub const K_R1_BUTTON: i32 = K_AUX6;
/// C: `#define K_AUX7 213`
pub const K_AUX7: i32 = 213;
/// C: `#define K_BACK_BUTTON K_AUX7` (integrator: dedup — локальный алиас)
pub const K_BACK_BUTTON: i32 = K_AUX7;
/// C: `#define K_AUX8 214`
pub const K_AUX8: i32 = 214;
/// C: `#define K_MODE_BUTTON K_AUX8` (integrator: dedup — локальный алиас)
pub const K_MODE_BUTTON: i32 = K_AUX8;
/// C: `#define K_AUX9 215`
pub const K_AUX9: i32 = 215;
/// C: `#define K_START_BUTTON K_AUX9` (integrator: dedup — локальный алиас)
pub const K_START_BUTTON: i32 = K_AUX9;
/// C: `#define K_AUX10 216`
pub const K_AUX10: i32 = 216;
/// C: `#define K_LSTICK K_AUX10` (integrator: dedup — локальный алиас)
pub const K_LSTICK: i32 = K_AUX10;
/// C: `#define K_AUX11 217`
pub const K_AUX11: i32 = 217;
/// C: `#define K_RSTICK K_AUX11` (integrator: dedup — локальный алиас)
pub const K_RSTICK: i32 = K_AUX11;
/// C: `#define K_AUX12 218`
pub const K_AUX12: i32 = 218;
/// C: `#define K_L2_BUTTON K_AUX12` (integrator: dedup — локальный алиас)
pub const K_L2_BUTTON: i32 = K_AUX12;
/// C: `#define K_AUX13 219`
pub const K_AUX13: i32 = 219;
/// C: `#define K_R2_BUTTON K_AUX13` (integrator: dedup — локальный алиас)
pub const K_R2_BUTTON: i32 = K_AUX13;
/// C: `#define K_AUX14 220`
pub const K_AUX14: i32 = 220;
/// C: `#define K_C_BUTTON K_AUX14` (integrator: dedup — локальный алиас)
pub const K_C_BUTTON: i32 = K_AUX14;
/// C: `#define K_AUX15 221`
pub const K_AUX15: i32 = 221;
/// C: `#define K_Z_BUTTON K_AUX15` (integrator: dedup — локальный алиас)
pub const K_Z_BUTTON: i32 = K_AUX15;
/// C: `#define K_AUX16 222`
pub const K_AUX16: i32 = 222;
/// C: `#define K_AUX17 223`
pub const K_AUX17: i32 = 223;
/// C: `#define K_AUX18 224`
pub const K_AUX18: i32 = 224;
/// C: `#define K_AUX19 225`
pub const K_AUX19: i32 = 225;
/// C: `#define K_AUX20 226`
pub const K_AUX20: i32 = 226;
/// C: `#define K_AUX21 227`
pub const K_AUX21: i32 = 227;
/// C: `#define K_AUX22 228`
pub const K_AUX22: i32 = 228;
/// C: `#define K_AUX23 229`
pub const K_AUX23: i32 = 229;
/// C: `#define K_AUX24 230`
pub const K_AUX24: i32 = 230;
/// C: `#define K_AUX25 231`
pub const K_AUX25: i32 = 231;
/// C: `#define K_AUX26 232`
pub const K_AUX26: i32 = 232;
/// C: `#define K_AUX27 233`
pub const K_AUX27: i32 = 233;
/// C: `#define K_AUX28 234`
pub const K_AUX28: i32 = 234;
/// C: `#define K_AUX29 235`
pub const K_AUX29: i32 = 235;
/// C: `#define K_AUX30 236`
pub const K_AUX30: i32 = 236;
/// C: `#define K_AUX31 237`
pub const K_AUX31: i32 = 237;
/// C: `#define K_AUX32 238`
pub const K_AUX32: i32 = 238;
/// C: `#define K_MWHEELDOWN 239`
pub const K_MWHEELDOWN: i32 = 239;
/// C: `#define K_MWHEELUP 240`
pub const K_MWHEELUP: i32 = 240;

/// C: `#define K_PAUSE 255`
pub const K_PAUSE: i32 = 255;

// mouse buttons generate virtual keys

/// C: `#define K_MOUSE1 241`
pub const K_MOUSE1: i32 = 241;
/// C: `#define K_MOUSE2 243` (в C именно 243, перед K_MOUSE3)
pub const K_MOUSE2: i32 = 243;
/// C: `#define K_MOUSE3 242` (в C именно 242, после K_MOUSE2)
pub const K_MOUSE3: i32 = 242;
/// C: `#define K_MOUSE4 244`
pub const K_MOUSE4: i32 = 244;
/// C: `#define K_MOUSE5 245`
pub const K_MOUSE5: i32 = 245;
