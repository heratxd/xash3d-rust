//! Порт `xash3d/mainui/MenuStrings.h` (619 строк) +
//! `xash3d/mainui/MenuStrings.cpp` (508 строк).
//!
//! Что внутри:
//! - все `IDS_*` константы из `.h` дословно (1..=600, с дырками
//!   310/458/551/582 как в оригинале, `IDS_LAST = 600`);
//! - дефолтная таблица `MenuStrings` из `.cpp` дословно: 600 слотов,
//!   непустых ровно 14 (остальные — `EMPTY_STRINGS_*` = `""`);
//! - хеш-словарь локализации: `Com_HashKey` (256 бакетов),
//!   вставка с заменой по `stricmp`, prepend в бакет;
//! - `UI_InitAliasStrings` (7 алиасов с `%s` = title игры);
//! - `UTFToCP1251` — побайтовый порт 1:1, включая баги quit-проверки
//!   обратного слэша и пропуск невалидных lead-байт;
//! - `Localize_AddToDictionary` / `Localize_Init` /
//!   `UI_LoadCustomStrings` / `L` / `UI_FreeCustomStrings`.
//!
//! Engine-зависимости (`EngFuncs::COM_LoadFile/COM_FreeFile`,
//! `COM_ParseFile`-доступ через движок, `GetCvarString`, `ClientCmd`,
//! `Con_Printf`, `gMenu.m_gameinfo`) вынесены в локальный trait
//! [`MenuStringsEngine`] + [`GameInfo`] (помечены dedup: интегратор
//! сводит с каноническим `EngFuncs`/`gameinfo_t`).
//! `COM_ParseFile` сам по себе — чистая функция, портирована локально
//! (`com_parse_file`, семантика из engine/common/common.c).
//! `Q_UTF16ToUTF8` (unicode_strtools) — локальный `q_utf16_to_utf8`
//! с политикой REPLACE (`?` = 63 при ошибке суррогата, как в C++).
//! `table_cp1251` — из mainui/Utils.cpp, дословно.
//!
//! Отклонения от C только там, где C есть UB/overflow (все отмечены
//! в doc-комментах): переполнение token-буферов (1024/4096) и
//! `filename[64]`/`buf[256]` в snprintf не эмулируются — строки
//! не truncatятся; чтение за конец файла в `Localize_AddToDictionary`
//! (`memcpy(..., unicodeLength-1)` с pFileBuf+2) заменено безопасным
//! подсчётом юнитов; `Localize_Free` в C не обнуляет бакеты
//! (висячие указатели), в Rust — `clear()`.
//! В режиме `XASH_DISABLE_FWGS_EXTENSIONS` (`disable_fwgs_extensions`)
//! результат `UTFToCP1251` декодируется обратно в Unicode через
//! `table_cp1251`/диапазон кириллицы — байтовое хранение CP1251
//! в Rust-`String` невозможно; семантика для шрифта та же.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]

// =====================================================================
// IDS_* (MenuStrings.h, дословно; генерируется из заголовка при порте)
// =====================================================================

pub const IDS_LANGUAGE: i32 = 1;
pub const IDS_BORDERLESS_REGFAIL: i32 = 2;
pub const IDS_CHAT_IGNORE_MISLINKED: i32 = 3;
pub const IDS_CHAT_IGNORE_UNLINKED: i32 = 4;
pub const IDS_CREATE_MAPSCHANGED: i32 = 5;
pub const IDS_CREATE_LIBLISTBAD: i32 = 6;
pub const IDS_SOCKET_CONNECTIONFAILURE: i32 = 7;
pub const IDS_PLAYERINFO_NOMEM: i32 = 8;
pub const IDS_CHAT_NOCONNECTION: i32 = 9;
pub const IDS_CHAT_NOSTREAM: i32 = 10;
pub const IDS_CHAT_NOSELECT: i32 = 11;
pub const IDS_CONTROLS_DELETE_LINKED: i32 = 12;
pub const IDS_CONTROLS_KBLIST_EMPTY: i32 = 13;
pub const IDS_CONTROLS_KBLIST_PARSEERROR: i32 = 14;
pub const IDS_CONTROLS_KBKEYS_EMPTY: i32 = 15;
pub const IDS_CONTROLS_KBKEYS_PARSEERROR: i32 = 16;
pub const IDS_CONTROLS_KBKEYS_OVERFLOW: i32 = 17;
pub const IDS_PROFILE_COLOR: i32 = 18;
pub const IDS_MAIN_NOCAPS: i32 = 19;
pub const IDS_MAIN_INSUFFICIENTCAPS: i32 = 20;
pub const IDS_MAIN_REGWNDCLSFAIL: i32 = 21;
pub const IDS_MAIN_INSUFFICIENTSOCKETS: i32 = 22;
pub const IDS_MAIN_MEMMAPFAILURE: i32 = 23;
pub const IDS_PROFILE_NOMEM: i32 = 24;
pub const IDS_BTN_STRANGESIZE: i32 = 25;
pub const IDS_MAIN_NOUSERMSGS: i32 = 26;
pub const IDS_MAIN_NOFILEMAPPING: i32 = 27;
pub const IDS_MAIN_NOMEMMAPCONNECT: i32 = 28;
pub const IDS_MSG_OVERFLOW: i32 = 29;
pub const IDS_MSG_REQTOOBIG: i32 = 30;
pub const IDS_MULTI_NOROOMSTATIC: i32 = 31;
pub const IDS_MULTI_NOROOMTAB: i32 = 32;
pub const IDS_MULTI_NOCHATWINDOW: i32 = 33;
pub const IDS_MULTI_NOCHATINPUT: i32 = 34;
pub const IDS_MULTI_NOUSERLIST: i32 = 35;
pub const IDS_MULTI_NOSERVERLIST: i32 = 36;
pub const IDS_MULTI_NOSELECTION: i32 = 37;
pub const IDS_MULTI_NOARCHIVE: i32 = 38;
pub const IDS_CHAT_USER_NOMEM: i32 = 39;
pub const IDS_MULTI_SERVER_NOMEM: i32 = 40;
pub const IDS_MULTI_MASTER_BADLISTFILE: i32 = 41;
pub const IDS_MULTI_NODIALOG: i32 = 42;
pub const IDS_PROFILE_REQUIRED: i32 = 43;
pub const IDS_ODCOMBO_REGFAIL: i32 = 44;
pub const IDS_ODEDIT_REGFAIL: i32 = 45;
pub const IDS_ODLIST_REGFAIL: i32 = 46;
pub const IDS_ODSCROLL_REGFAIL: i32 = 47;
pub const IDS_ODSLIDER_REGFAIL: i32 = 48;
pub const IDS_ODTAB_REGFAIL: i32 = 49;
pub const IDS_PROFILE_NICKREMOVEFAIL: i32 = 50;
pub const IDS_PROFILE_NOPROFILE: i32 = 51;
pub const IDS_QUICK_NOSERVERS: i32 = 52;
pub const IDS_QUICK_NOACTIVE: i32 = 53;
pub const IDS_README_NOMEM: i32 = 54;
pub const IDS_ROOM_BADNAME: i32 = 55;
pub const IDS_SINGLE_NOSELECTION: i32 = 56;
pub const IDS_SINGLE_CANTSAVE: i32 = 57;
pub const IDS_ODLISTBOX_REGFAIL: i32 = 58;
pub const IDS_DIB_OPENFAIL: i32 = 59;
pub const IDS_MCI_OPENFAIL: i32 = 60;
pub const IDS_MCI_GETIDFAIL: i32 = 61;
pub const IDS_MCI_WINDOWFAIL: i32 = 62;
pub const IDS_MCI_PUTFAIL: i32 = 63;
pub const IDS_MCI_SEEKFAIL: i32 = 64;
pub const IDS_MCI_BREAKFAIL: i32 = 65;
pub const IDS_MCI_PLAYFAIL: i32 = 66;
pub const IDS_MCI_STOPFAIL: i32 = 67;
pub const IDS_MCI_CLOSEFAIL: i32 = 68;
pub const IDS_CONTROLS_RESTOREFAIL: i32 = 69;
pub const IDS_SND_BADNAME: i32 = 70;
pub const IDS_PROFILE_ALLOCFAIL: i32 = 71;
pub const IDS_AUDIO_NOPROFILE: i32 = 72;
pub const IDS_VIDEO_NOPROFILE: i32 = 73;
pub const IDS_CONTROLS_KEYHELP: i32 = 74;
pub const IDS_ENDDEMO_URL: i32 = 75;
pub const IDS_ORDER_URL: i32 = 76;
pub const IDS_LOADSAVE_HINT: i32 = 77;
pub const IDS_LAUNCHER_BUTTONSIZE: i32 = 78;
pub const IDS_MEM_INSUFFICIENT: i32 = 79;
pub const IDS_MEM_ALLOCFAIL: i32 = 80;
pub const IDS_EVENT_CREATEFAIL: i32 = 81;
pub const IDS_OSVER_FAIL: i32 = 82;
pub const IDS_OSVER_OUTDATED: i32 = 83;
pub const IDS_OSVER_NTSP3: i32 = 84;
pub const IDS_OSVER_16BIT: i32 = 85;
pub const IDS_BINDING_ACTIONHEADING: i32 = 86;
pub const IDS_BINDING_PRIMARYHEADING: i32 = 87;
pub const IDS_BINDING_ALTERNATEHEADING: i32 = 88;
pub const IDS_BINDING_PROMPT: i32 = 89;
pub const IDS_URL_BROWSERFAIL: i32 = 90;
pub const IDS_SAVELOAD_TIMECOL: i32 = 91;
pub const IDS_SAVELOAD_GAMECOL: i32 = 92;
pub const IDS_SAVELOAD_ELAPSEDCOL: i32 = 93;
pub const IDS_SERVER_GAMESERVER: i32 = 94;
pub const IDS_SERVER_SPEED: i32 = 95;
pub const IDS_SERVER_MAP: i32 = 96;
pub const IDS_SERVER_PLAYERS: i32 = 97;
pub const IDS_SERVER_MAX: i32 = 98;
pub const IDS_SERVER_GAME: i32 = 99;
pub const IDS_SERVER_NETWORK: i32 = 100;
pub const IDS_QUERY_STARTING: i32 = 101;
pub const IDS_QUERY_COMPLETED: i32 = 102;
pub const IDS_SERVER_REMOVE: i32 = 103;
pub const IDS_SERVER_CONNECT: i32 = 104;
pub const IDS_SERVER_LANTAG: i32 = 105;
pub const IDS_SERVER_INTERNETTAG: i32 = 106;
pub const IDS_SERVER_MENU_CONNECT: i32 = 107;
pub const IDS_SERVER_MENU_PLAYERINFO: i32 = 108;
pub const IDS_SERVER_MENU_RULEINFO: i32 = 109;
pub const IDS_SERVER_MENU_FILTER: i32 = 110;
pub const IDS_SERVER_MENU_ADDTOFAVORITE: i32 = 111;
pub const IDS_SERVER_MENU_REMOVEFROMFAV: i32 = 112;
pub const IDS_SERVER_MENU_REMOVE: i32 = 113;
pub const IDS_SERVER_MENU_NOPLAYERINFO: i32 = 114;
pub const IDS_SERVER_MENU_NOLANPLAYERINFO: i32 = 115;
pub const IDS_SAVELOAD_QUICKLISTTEXT: i32 = 116;
pub const IDS_SAVELOAD_AUTOLISTITEM: i32 = 117;
pub const IDS_PLAYERINFO_NUMBER: i32 = 118;
pub const IDS_PLAYERINFO_NAME: i32 = 119;
pub const IDS_PLAYERINFO_KILLS: i32 = 120;
pub const IDS_PLAYERINFO_TIME: i32 = 121;
pub const IDS_PLAYERINFO_SUIT: i32 = 122;
pub const IDS_QUICK_REQUEST: i32 = 123;
pub const IDS_QUICK_GOTLIST: i32 = 124;
pub const IDS_QUICK_CONTACTING: i32 = 125;
pub const IDS_QUICK_COMPLETEDSERVER: i32 = 126;
pub const IDS_SAVE_NEWCOMMENT: i32 = 127;
pub const IDS_SAVE_NEWTIME: i32 = 128;
pub const IDS_SAVE_NEWFILETIME: i32 = 129;
pub const IDS_DDRAW_FAILEINIT: i32 = 130;
pub const IDS_DDRAW_DX4FAIL: i32 = 131;
pub const IDS_VIDEO_MODECOL: i32 = 132;
pub const IDS_ROOM_NAMECOL: i32 = 133;
pub const IDS_ROOM_PEOPLECOL: i32 = 134;
pub const IDS_ROOM_SERVERSCOL: i32 = 135;
pub const IDS_DDRAW_REQUIRED: i32 = 136;
pub const IDS_DLL_LOADFAIL: i32 = 137;
pub const IDS_CMDLINE_VTOPTS: i32 = 138;
pub const IDS_SAVE_NUMCHANGED: i32 = 139;
pub const IDS_BINDINGS_ALLOCFAIL: i32 = 140;
pub const IDS_GAMMA_LOADFAIL: i32 = 141;
pub const IDS_DDRAW_RESTOREMODEFAIL: i32 = 142;
pub const IDS_AUDIO_VOLUME: i32 = 143;
pub const IDS_AUDIO_SUITVOL: i32 = 144;
pub const IDS_AUDIO_USECD: i32 = 145;
pub const IDS_AUDIO_HIGHQUALITY: i32 = 146;
pub const IDS_CFG_VIDHELP: i32 = 147;
pub const IDS_CFG_AUDIOHELP: i32 = 148;
pub const IDS_CFG_CONTROLHELP: i32 = 149;
pub const IDS_CFG_RETURNTOMAIN: i32 = 150;
pub const IDS_CREATEROOM_TITLE: i32 = 151;
pub const IDS_CREATEROOM_ROOMNAME: i32 = 152;
pub const IDS_CREATEROOM_ROOMTOPIC: i32 = 153;
pub const IDS_CREATESERVER_NAME: i32 = 154;
pub const IDS_CREATESERVER_MAP: i32 = 155;
pub const IDS_CREATESERVER_ROOM: i32 = 156;
pub const IDS_CREATESERVER_GAMETYPE: i32 = 157;
pub const IDS_CREATESERVER_MAXPLAYERS: i32 = 158;
pub const IDS_FILTER_TITLE: i32 = 159;
pub const IDS_FILTER_HEADING: i32 = 160;
pub const IDS_FILTER_RESPONDING: i32 = 161;
pub const IDS_FILTER_RESPONSETIME: i32 = 162;
pub const IDS_FILTER_NOTFULL: i32 = 163;
pub const IDS_FILTER_NOTEMPTY: i32 = 164;
pub const IDS_FILTER_ONFAVORITES: i32 = 165;
pub const IDS_FILTER_INCHATROOM: i32 = 166;
pub const IDS_FINDPLAYER_TITLE: i32 = 167;
pub const IDS_FINDPLAYER_PLAYER: i32 = 168;
pub const IDS_FINDPLAYER_SERVER: i32 = 169;
pub const IDS_OPTS_CROSSHAIR: i32 = 170;
pub const IDS_OPTS_REVERSE: i32 = 171;
pub const IDS_OPTS_MLOOK: i32 = 172;
pub const IDS_OPTS_LOOKSPRING: i32 = 173;
pub const IDS_OPTS_LOOKSTRAFE: i32 = 174;
pub const IDS_OPTS_MFILTER: i32 = 175;
pub const IDS_OPTS_JOYSTICK: i32 = 176;
pub const IDS_OPTS_CROSSHAIRHELP: i32 = 177;
pub const IDS_OPTS_REVERSEHELP: i32 = 178;
pub const IDS_OPTS_MLOOKHELP: i32 = 179;
pub const IDS_OPTS_LOOKSPRINGHELP: i32 = 180;
pub const IDS_OPTS_LOOKSTRAFEHELP: i32 = 181;
pub const IDS_OPTS_MFILTERHELP: i32 = 182;
pub const IDS_OPTS_JOYSTICKHELP: i32 = 183;
pub const IDS_OPTS_SENSITIVITYHELP: i32 = 184;
pub const IDS_LOADSAVE_LOADHELP: i32 = 185;
pub const IDS_LOADSAVE_SAVEHELP: i32 = 186;
pub const IDS_LOADSAVE_RETURN: i32 = 187;
pub const IDS_MAIN_RETURNHELP: i32 = 188;
pub const IDS_MAIN_NEWGAMEHELP: i32 = 189;
pub const IDS_MAIN_TRAININGHELP: i32 = 190;
pub const IDS_MAIN_LOADHELP: i32 = 191;
pub const IDS_MAIN_LOADSAVEHELP: i32 = 192;
pub const IDS_MAIN_CONFIGUREHELP: i32 = 193;
pub const IDS_MAIN_READMEHELP: i32 = 194;
pub const IDS_MAIN_ORDERHELP: i32 = 195;
pub const IDS_MAIN_QUITHELP: i32 = 196;
pub const IDS_MAIN_QUICKHELP: i32 = 197;
pub const IDS_MAIN_MULTIPLAYERHELP: i32 = 198;
pub const IDS_CHAT_PROMPT: i32 = 199;
pub const IDS_NEWGAME_EASYHELP: i32 = 200;
pub const IDS_NEWGAME_MEDIUMHELP: i32 = 201;
pub const IDS_NEWGAME_DIFFICULTHELP: i32 = 202;
pub const IDS_NEWGAME_RETURNHELP: i32 = 203;
pub const IDS_NEWPROFILE_TITLE: i32 = 204;
pub const IDS_NEWPROFILE_NAME: i32 = 205;
pub const IDS_NEWPROFILE_PASSWORD: i32 = 206;
pub const IDS_NEWPROFILE_REMEMBER: i32 = 207;
pub const IDS_PROFILE_MODEL: i32 = 208;
pub const IDS_PROFILE_NICKNAME: i32 = 209;
pub const IDS_PROFILE_SELECT: i32 = 210;
pub const IDS_PROFILE_PROCEEDHELP: i32 = 211;
pub const IDS_PROFILE_RETURNHELP: i32 = 212;
pub const IDS_VIDEO_SCREENSIZE: i32 = 213;
pub const IDS_VIDEO_GAMMA: i32 = 214;
pub const IDS_VIDEO_GLARE: i32 = 215;
pub const IDS_VIDEO_GAMMAHELP: i32 = 216;
pub const IDS_VIDEO_GLAREHELP: i32 = 217;
pub const IDS_VIDMODE_WINDOWED: i32 = 218;
pub const IDS_VIDMODE_MOUSE: i32 = 219;
pub const IDS_VIDMODE_GLLISTHEADER: i32 = 220;
pub const IDS_VIDMODE_D3DHEADER: i32 = 221;
pub const IDS_VIDSELECT_OPTIONSHELP: i32 = 222;
pub const IDS_VIDSELECT_MODESHELP: i32 = 223;
pub const IDS_VIDSELECT_RETURNHELP: i32 = 224;
pub const IDS_SERVERS_REFRESH: i32 = 225;
pub const IDS_PROGRESS_START: i32 = 226;
pub const IDS_QUICK_CONTACT: i32 = 227;
pub const IDS_QUICK_REQUESTLIST: i32 = 228;
pub const IDS_README_NOFILE: i32 = 229;
pub const IDS_STATUS_CONNECTING: i32 = 230;
pub const IDS_STATUS_CONNECTIONESTABLISHED: i32 = 231;
pub const IDS_STATUS_SKIPSERVER: i32 = 232;
pub const IDS_STATUS_ELPASEDTIME: i32 = 233;
pub const IDS_TRAINING_EXITCURRENT: i32 = 234;
pub const IDS_MAIN_QUITPROMPTINGAME: i32 = 235;
pub const IDS_MAIN_QUITPROMPT: i32 = 236;
pub const IDS_CONTROLS_CANCELPROMPT: i32 = 237;
pub const IDS_LOAD_LOADPROMPT: i32 = 238;
pub const IDS_LOADSAVE_DELETEPROMPT: i32 = 239;
pub const IDS_NEWGAME_NEWPROMPT: i32 = 240;
pub const IDS_NICKNAME_ADD: i32 = 241;
pub const IDS_PROFILE_CANCELPROMPT: i32 = 242;
pub const IDS_SAVE_INGAMEPROMPT: i32 = 243;
pub const IDS_SAVE_OVERWRITE: i32 = 244;
pub const IDS_VIDEO_BADSETTINGS: i32 = 245;
pub const IDS_AUDIO_A3D: i32 = 246;
pub const IDS_BTN_DONE: i32 = 247;
pub const IDS_BTN_CONTROLS: i32 = 248;
pub const IDS_BTN_AUDIO: i32 = 249;
pub const IDS_BTN_VIDEO: i32 = 250;
pub const IDS_BTN_CANCEL: i32 = 251;
pub const IDS_BTN_CREATE: i32 = 252;
pub const IDS_BTN_FILTER: i32 = 253;
pub const IDS_BTN_FIND: i32 = 254;
pub const IDS_BTN_RETURN: i32 = 255;
pub const IDS_BTN_NEWGAME: i32 = 256;
pub const IDS_BTN_TRAINING: i32 = 257;
pub const IDS_BTN_CONFIGURE: i32 = 258;
pub const IDS_BTN_LOADSAVE: i32 = 259;
pub const IDS_BTN_LOAD: i32 = 260;
pub const IDS_BTN_MULTIPLAYER: i32 = 261;
pub const IDS_BTN_README: i32 = 262;
pub const IDS_BTN_ORDER: i32 = 263;
pub const IDS_BTN_QUIT: i32 = 264;
pub const IDS_BTN_ADVANCED: i32 = 265;
pub const IDS_BTN_REVERT: i32 = 266;
pub const IDS_BTN_RESTORE: i32 = 267;
pub const IDS_BTN_DELETE: i32 = 268;
pub const IDS_BTN_SAVE: i32 = 269;
pub const IDS_BTN_LOGIN: i32 = 270;
pub const IDS_BTN_CONNECT: i32 = 271;
pub const IDS_BTN_CREATESV: i32 = 272;
pub const IDS_BTN_REFRESH: i32 = 273;
pub const IDS_BTN_ROOM: i32 = 274;
pub const IDS_BTN_EASY: i32 = 275;
pub const IDS_BTN_MEDIUM: i32 = 276;
pub const IDS_BTN_HARD: i32 = 277;
pub const IDS_BTN_YES: i32 = 278;
pub const IDS_BTN_NO: i32 = 279;
pub const IDS_BTN_OK: i32 = 280;
pub const IDS_BTN_OPTIONS: i32 = 281;
pub const IDS_BTN_MODES: i32 = 282;
pub const IDS_BTN_QUICK: i32 = 283;
pub const IDS_PROFILE_LOGO: i32 = 284;
pub const IDS_BTN_BROWSE: i32 = 285;
pub const IDS_MULTI_BROWSEHELP: i32 = 286;
pub const IDS_BTN_CHAT: i32 = 287;
pub const IDS_MULTI_CHATHELP: i32 = 288;
pub const IDS_BTN_LAN: i32 = 289;
pub const IDS_MULTI_LANHELP: i32 = 290;
pub const IDS_BTN_CUSTOMIZE: i32 = 291;
pub const IDS_MULTI_CUSTOMIZEHELP: i32 = 292;
pub const IDS_CREATEROOM_ROOMPASSWORD: i32 = 293;
pub const IDS_PLAYERINFO_RULENAME: i32 = 294;
pub const IDS_PLAYERINFO_RULEVALUE: i32 = 295;
pub const IDS_BTN_SEARCH: i32 = 296;
pub const IDS_BTN_CHATMODE: i32 = 297;
pub const IDS_BTN_LISTMODE: i32 = 298;
pub const IDS_BTN_EXIT: i32 = 299;
pub const IDS_SERVER_MANUALADD: i32 = 300;
pub const IDS_SERVER_REQUESTNEWLIST: i32 = 301;
pub const IDS_PLAYERINFO_SERVERNAME: i32 = 302;
pub const IDS_PLAYERINFO_SERVERIP: i32 = 303;
pub const IDS_PLAYERINFO_SERVERPING: i32 = 304;
pub const IDS_PROFILE_FACE: i32 = 305;
pub const IDS_PROFILE_SKIN: i32 = 306;
pub const IDS_BTN_JOIN: i32 = 307;
pub const IDS_BTN_FINDGAME: i32 = 308;
pub const IDS_BTN_START: i32 = 309;
pub const IDS_PROFILE_LOGOCOLOR: i32 = 311;
pub const IDS_MULTI_RESUMEHELP: i32 = 312;
pub const IDS_MULTI_DISCONNECTHELP: i32 = 313;
pub const IDS_BTN_RESUME: i32 = 314;
pub const IDS_BTN_DISCONNECT: i32 = 315;
pub const IDS_BTN_ADDSERVER: i32 = 316;
pub const IDS_BTN_UPDATE: i32 = 317;
pub const IDS_BTN_INFO: i32 = 318;
pub const IDS_QUICKSTART_TITLE: i32 = 319;
pub const IDS_BTN_LISTROOMS: i32 = 320;
pub const IDS_BTN_GORE: i32 = 321;
pub const IDS_BTN_AUTOPATCH: i32 = 322;
pub const IDS_CONFIGURE_GOREHELP: i32 = 323;
pub const IDS_CONFIGURE_AUTOPATCHHELP: i32 = 324;
pub const IDS_CHAT_NOSERVERS: i32 = 325;
pub const IDS_CHAT_NOPROFILE: i32 = 326;
pub const IDS_INIT_DX6REQUIRED: i32 = 327;
pub const IDS_WON_VALIDATIONFAIL: i32 = 328;
pub const IDS_WON_VALIDATIONFAIL2: i32 = 329;
pub const IDS_WON_AUTHOUTOFORDER: i32 = 330;
pub const IDS_WON_AUTHPROBLEM: i32 = 331;
pub const IDS_WON_ENCRYPTBAD: i32 = 332;
pub const IDS_WON_BADPUBLICKEY: i32 = 333;
pub const IDS_WON_AUTHNOMEM: i32 = 334;
pub const IDS_CD_NEEDCDKEY: i32 = 335;
pub const IDS_CD_BADKEY: i32 = 336;
pub const IDS_CD_BADKEYTYPED: i32 = 337;
pub const IDS_MD5_HASHFAIL: i32 = 338;
pub const IDS_MAIN_REGISTERMSGFAIL: i32 = 339;
pub const IDS_CDCHECK_PROMPT: i32 = 340;
pub const IDS_SETTINGS_SERVERTYPEINVALID: i32 = 341;
pub const IDS_TOKEN_EXPECTLEFTBRACE: i32 = 342;
pub const IDS_TOKEN_EXPECTRIGHTBRACE: i32 = 343;
pub const IDS_MULTI_ADDIPUNRESOLVABLE: i32 = 344;
pub const IDS_CHATCTRL_NOMEM: i32 = 345;
pub const IDS_CHATCTRL_NOTEXTMEM: i32 = 346;
pub const IDS_CHATCTRL_WINREGFAIL: i32 = 347;
pub const IDS_PROFILE_DEFAULTMISSING: i32 = 348;
pub const IDS_QUICK_NOMASTER: i32 = 349;
pub const IDS_QUICK_USINGPREVIOUSLIST: i32 = 350;
pub const IDS_CHAT_NOROOMLIST: i32 = 351;
pub const IDS_SAVELOAD_NUMBEROFGAMESCHANGED: i32 = 352;
pub const IDS_MAIN_EXITMULTIPLAYERPROMPT: i32 = 353;
pub const IDS_CD_ENTERPROMPT: i32 = 354;
pub const IDS_MULTISELECT_EXITGAMEPROMPT: i32 = 355;
pub const IDS_MULTI_ADDSERVERPROMPT: i32 = 356;
pub const IDS_ROOM_NEEDPASS: i32 = 357;
pub const IDS_SAVE_CANTSAVE: i32 = 358;
pub const IDS_SAVE_OVERWRITEPROMPT: i32 = 359;
pub const IDS_SAVE_DELETEPROMPT: i32 = 360;
pub const IDS_AUTH_INUSE: i32 = 361;
pub const IDS_AUTH_BADACCOUNT: i32 = 362;
pub const IDS_AUTH_BADREQ: i32 = 363;
pub const IDS_AUTH_BADCERTIFICATE: i32 = 364;
pub const IDS_AUTH_BADEXE: i32 = 365;
pub const IDS_AUTH_BADCERTIFICATE2: i32 = 366;
pub const IDS_AUTH_BADLOOKUP: i32 = 367;
pub const IDS_AUTH_BADBITS: i32 = 368;
pub const IDS_AUTH_CORRUPT: i32 = 369;
pub const IDS_AUTH_INVALIDACCOUNT: i32 = 370;
pub const IDS_CHAT_STATUSUNCONNECTED: i32 = 371;
pub const IDS_CHAT_WONCONNECT: i32 = 372;
pub const IDS_CHAT_USERENTER: i32 = 373;
pub const IDS_CHAT_USERLEFT: i32 = 374;
pub const IDS_ENG_STARTING: i32 = 375;
pub const IDS_SERVERS_SEARCHING: i32 = 376;
pub const IDS_SERVERS_LISTREC: i32 = 377;
pub const IDS_SERVERS_CONNECTING: i32 = 378;
pub const IDS_SERVERS_REQUESTINFO: i32 = 379;
pub const IDS_ROOM_CREATENOTICE: i32 = 380;
pub const IDS_ROOM_CREATEPROMPTTITLE: i32 = 381;
pub const IDS_SAVE_TIMEHEADING: i32 = 382;
pub const IDS_SAVE_GAMEHEADING: i32 = 383;
pub const IDS_SAVE_ELAPSEDHEADING: i32 = 384;
pub const IDS_SAVE_NEWCAPTION: i32 = 385;
pub const IDS_SAVE_NEWGAMETXT: i32 = 386;
pub const IDS_SAVE_FILETIME: i32 = 387;
pub const IDS_STATUS_CONNECTINGNOTIME: i32 = 388;
pub const IDS_MULTI_CHATROOMCAPTION: i32 = 389;
pub const IDS_GORE_CHECKBOX: i32 = 390;
pub const IDS_GORE_HELP: i32 = 391;
pub const IDS_GORE_PWPROMPT1: i32 = 392;
pub const IDS_GORE_PWPROMPT2: i32 = 393;
pub const IDS_GORE_PWMISMATCHED: i32 = 394;
pub const IDS_GORE_BADPW: i32 = 395;
pub const IDS_BTN_ADVANCEDSVR: i32 = 396;
pub const IDS_OPTS_AUTOAIM: i32 = 397;
pub const IDS_OPTS_AUTOAIMHELP: i32 = 398;
pub const IDS_BTN_PREVIEWS: i32 = 399;
pub const IDS_MAIN_PREVIEWSHELP: i32 = 400;
pub const IDS_SECONDS_LEFT: i32 = 401;
pub const IDS_MEDIA_PREVIEWURL: i32 = 402;
pub const IDS_ADVANCEDSVR_PAGE: i32 = 403;
pub const IDS_EMPTY: i32 = 404;
pub const IDS_MULTI_TYPE: i32 = 405;
pub const IDS_MULTI_LAN: i32 = 406;
pub const IDS_MULTI_ISDN: i32 = 407;
pub const IDS_MODEM56K: i32 = 408;
pub const IDS_MODEM28K: i32 = 409;
pub const IDS_OPTS_HIMODELS: i32 = 410;
pub const IDS_OPTS_HIMODELSHELP: i32 = 411;
pub const IDS_CHAT_SOCKETERROR: i32 = 412;
pub const IDS_CHAT_RECONNECTFAIL: i32 = 413;
pub const IDS_CHAT_RECONNECTSUCCESS: i32 = 414;
pub const IDS_CHAT_JOINFAILED: i32 = 415;
pub const IDS_BTN_WON: i32 = 416;
pub const IDS_WON_URL: i32 = 417;
pub const IDS_AUDIO_CDHINT: i32 = 418;
pub const IDS_PREVIOUS: i32 = 419;
pub const IDS_NEXT: i32 = 420;
pub const IDS_MODEM33K: i32 = 421;
pub const IDS_MODEM14K: i32 = 422;
pub const IDS_ROOM_PERMANENT: i32 = 423;
pub const IDS_ROOM_USER: i32 = 424;
pub const IDS_MULTI_DONEHELP: i32 = 425;
pub const IDS_MULTI_WONHELP: i32 = 426;
pub const IDS_AUDIO_EAX: i32 = 427;
pub const IDS_GL_NOMODE: i32 = 428;
pub const IDS_D3D_NOMODE: i32 = 429;
pub const IDS_VID_NOMODE: i32 = 430;
pub const IDS_VID_RESELECT: i32 = 431;
pub const IDS_VID_INITFAIL: i32 = 432;
pub const IDS_NET_WONCONNFAIL: i32 = 433;
pub const IDS_NET_CORRUPT: i32 = 434;
pub const IDS_CDKEY_BAD: i32 = 435;
pub const IDS_MULTI_REFRESH: i32 = 436;
pub const IDS_CHAT_NOROOM: i32 = 437;
pub const IDS_RUN_PATCH: i32 = 438;
pub const IDS_WON_AUTHFAILURE: i32 = 439;
pub const IDS_WON_LOGIN: i32 = 440;
pub const IDS_LOGO_SIZEMISMATCH: i32 = 441;
pub const IDS_LOGO_OVERSIZED: i32 = 442;
pub const IDS_LOGO_POWEROF2: i32 = 443;
pub const IDS_MODEM_CUSTOM: i32 = 444;
pub const IDS_MODEM_RATE: i32 = 445;
pub const IDS_REGISTRY_UPDATE: i32 = 446;
pub const IDS_CHAT_JOIN: i32 = 447;
pub const IDS_CHAT_FLOOD: i32 = 448;
pub const IDS_CHAT_SEARCH: i32 = 449;
pub const IDS_CHAT_NOINFO: i32 = 450;
pub const IDS_CHAT_NOFIND: i32 = 451;
pub const IDS_CHAT_FIND: i32 = 452;
pub const IDS_CHAT_NOAUTH: i32 = 453;
pub const IDS_CHAT_NODIR: i32 = 454;
pub const IDS_CHAT_NOSUCHROOM: i32 = 455;
pub const IDS_CHAT_ROOMFULL: i32 = 456;
pub const IDS_CREATESV_NOADVANCED: i32 = 457;
pub const IDS_WON_CDINUSE: i32 = 459;
pub const IDS_CHAT_JOINHINT: i32 = 460;
pub const IDS_WON_BANNED: i32 = 461;
pub const IDS_CONTENT_NOMULTIPLAYER: i32 = 462;
pub const IDS_PATCH_ERROR: i32 = 463;
pub const IDS_PATCH_NOUTIL: i32 = 464;
pub const IDS_PATCH_FAIL: i32 = 465;
pub const IDS_PATCH_BADINSTALL: i32 = 466;
pub const IDS_CONNECT_FAILURE: i32 = 467;
pub const IDS_MULTI_NEEDPASSWORD: i32 = 468;
pub const IDS_VID_HINT: i32 = 469;
pub const IDS_MULTI_LOGODISCONNECT: i32 = 470;
pub const IDS_3D_WARNING: i32 = 471;
pub const IDS_3DSITE_URL: i32 = 472;
pub const IDS_WON_MODIFIED: i32 = 473;
pub const IDS_ADVANCEDMP_OFFSETS: i32 = 474;
pub const IDS_AUDIO_OFFSET: i32 = 475;
pub const IDS_CONFIGURE_OFFSET: i32 = 476;
pub const IDS_CREATEROOM_OFFSET: i32 = 477;
pub const IDS_CREATESERVER_OFFSET: i32 = 478;
pub const IDS_GAMEOPTIONS_OFFSET: i32 = 479;
pub const IDS_HLMAIN_OFFSET: i32 = 480;
pub const IDS_KEYBOARD_OFFSET: i32 = 481;
pub const IDS_LAN_OFFSET: i32 = 482;
pub const IDS_LOAD_OFFSET: i32 = 483;
pub const IDS_NETGAMEDLG_OFFSET: i32 = 484;
pub const IDS_NEWGAMEDLG_OFFSET: i32 = 485;
pub const IDS_PLAYERINFODLG_OFFSET: i32 = 486;
pub const IDS_PLAYERPROFILEDLG_OFFSET: i32 = 487;
pub const IDS_PROMPT_OFFSET: i32 = 488;
pub const IDS_ROOM_OFFSET: i32 = 489;
pub const IDS_VIDEODLG_OFFSET: i32 = 490;
pub const IDS_VIDEOMODEDLG_OFFSET: i32 = 491;
pub const IDS_VIDSELECTDLG_OFFSET: i32 = 492;
pub const IDS_UPDATERREGISTRYINSTALLDIR: i32 = 493;
pub const IDS_SPANISH: i32 = 494;
pub const IDS_FRENCH: i32 = 495;
pub const IDS_OPTS_JLOOKHELP: i32 = 496;
pub const IDS_OPTS_JLOOK: i32 = 497;
pub const IDS_GERMAN: i32 = 498;
pub const IDS_CONNECT_PROTOCOLBAD: i32 = 499;
pub const IDS_SERVER_MENU_QUICK: i32 = 500;
pub const IDS_DECAL_LIMIT: i32 = 501;
pub const IDS_SPRITE_SKIP: i32 = 502;
pub const IDS_MODEL_NAME: i32 = 503;
pub const IDS_FILTER_BYGAME: i32 = 504;
pub const IDS_BTN_SETINFO: i32 = 505;
pub const IDS_MODLIST_TYPE: i32 = 506;
pub const IDS_MODLIST_NAME: i32 = 507;
pub const IDS_MODLIST_VERSION: i32 = 508;
pub const IDS_MODLIST_SIZE: i32 = 509;
pub const IDS_MODLIST_RATING: i32 = 510;
pub const IDS_MODLIST_INSTALLED: i32 = 511;
pub const IDS_MODLIST_SERVERS: i32 = 512;
pub const IDS_MODLIST_PLAYERS: i32 = 513;
pub const IDS_MOD_DOWNLOADING: i32 = 514;
pub const IDS_MOD_DLSIZEMB: i32 = 515;
pub const IDS_MOD_DLSIZEKB: i32 = 516;
pub const IDS_MOD_DLSTATUS: i32 = 517;
pub const IDS_MOD_TIME: i32 = 518;
pub const IDS_MOD_CONNECT: i32 = 519;
pub const IDS_MOD_GETTINGSIZE: i32 = 520;
pub const IDS_MOD_DLSTATUSSHORT: i32 = 521;
pub const IDS_MOD_NOFILES: i32 = 522;
pub const IDS_MOD_NOLIBLIST: i32 = 523;
pub const IDS_INTERNET_CURRENTTOTALS: i32 = 524;
pub const IDS_SERVER_REFRESH: i32 = 525;
pub const IDS_CONNECT_NEEDMOD: i32 = 526;
pub const IDS_MOD_REMOTEOPENFAIL: i32 = 527;
pub const IDS_MOD_LOCALOPENFAIL: i32 = 528;
pub const IDS_BTN_CUSTOMGAME: i32 = 529;
pub const IDS_MAIN_CUSTOMHELP: i32 = 530;
pub const IDS_BTN_ACTIVATE: i32 = 531;
pub const IDS_BTN_INSTALL: i32 = 532;
pub const IDS_BTN_DETAILS: i32 = 533;
pub const IDS_BTN_VISIT: i32 = 534;
pub const IDS_BTN_REFRESHMODS: i32 = 535;
pub const IDS_BTN_DEACTIVATE: i32 = 536;
pub const IDS_MOD_INFO: i32 = 537;
pub const IDS_YES: i32 = 538;
pub const IDS_NO: i32 = 539;
pub const IDS_UPDATE: i32 = 540;
pub const IDS_MODREQ_TITLE: i32 = 541;
pub const IDS_DOWNLOAD_WARNING: i32 = 542;
pub const IDS_WARN_CHECKPROMPT: i32 = 543;
pub const IDS_MOD_VERSION: i32 = 544;
pub const IDS_MOD_REINSTALL: i32 = 545;
pub const IDS_WARN_TITLE: i32 = 546;
pub const IDS_MOD_ENGINEVERSION: i32 = 547;
pub const IDS_MOD_CONNVERSION: i32 = 548;
pub const IDS_CONNHLVERSION: i32 = 549;
pub const IDS_MOD_NOTINSTALLED: i32 = 550;
pub const IDS_REFRESH_SERVERS: i32 = 552;
pub const IDS_DEDICATED: i32 = 553;
pub const IDS_MOD_MODVERSION: i32 = 554;
pub const IDS_CONN_FULL: i32 = 555;
pub const IDS_MOD_UNZIP: i32 = 556;
pub const IDS_FAVSVRS_CORRUPT: i32 = 557;
pub const IDS_MULTI_DSL: i32 = 558;
pub const IDS_MULTI_VIDCHANGE: i32 = 559;
pub const IDS_CDKEY_NEEDVALID: i32 = 560;
pub const IDS_OPTS_CONSOLE: i32 = 561;
pub const IDS_OPTS_CONSOLEHELP: i32 = 562;
pub const IDS_FILTER_BYMAP: i32 = 563;
pub const IDS_FILTER_BYOS: i32 = 564;
pub const IDS_FILTER_BYDEDICATED: i32 = 565;
pub const IDS_FILTERDESC_GAME: i32 = 566;
pub const IDS_FILTERDESC_MAIN: i32 = 567;
pub const IDS_FILTERDESC_MAP: i32 = 568;
pub const IDS_FILTERDESC_EMPTY: i32 = 569;
pub const IDS_FILTERDESC_FULL: i32 = 570;
pub const IDS_FILTERDESC_DEDICATED: i32 = 571;
pub const IDS_FILTERDESC_LINUX: i32 = 572;
pub const IDS_FILTERDESC_FAVORITES: i32 = 573;
pub const IDS_FILTERDESC_PING: i32 = 574;
pub const IDS_FILTERDESC_NOFILTERS: i32 = 575;
pub const IDS_LOADING: i32 = 576;
pub const IDS_BTN_MANUAL: i32 = 577;
pub const IDS_MAIN_MANUALHELP: i32 = 578;
pub const IDS_MANUAL_URL: i32 = 579;
pub const IDS_FILTERDESC_ISPROXY: i32 = 580;
pub const IDS_FILTERDESC_ISNOTPROXY: i32 = 581;
pub const IDS_FILTER_ISPROXY: i32 = 583;
pub const IDS_FILTER_ISNOTPROXY: i32 = 584;
pub const IDS_BTN_SPECTATE: i32 = 585;
pub const IDS_MULTI_SPECTATEHELP: i32 = 586;
pub const IDS_BTN_JOINSPECTATE: i32 = 587;
pub const IDS_AUDIO_MICVOL: i32 = 588;
pub const IDS_AUDIO_SPEAKVOL: i32 = 589;
pub const IDS_AUDIO_MILES: i32 = 590;
pub const IDS_OPTS_VOCENABLE: i32 = 591;
pub const IDS_HLMS_LOGIN: i32 = 592;
pub const IDS_MP3_VOLUME: i32 = 593;
pub const IDS_HEADSET_URL: i32 = 594;
pub const IDS_FILTER_ISSECURE: i32 = 595;
pub const IDS_FILTERDESC_ISSECURE: i32 = 596;
pub const IDS_OPTS_FORCEMICRECORD: i32 = 597;
pub const IDS_AUDIO_USECDMP3: i32 = 598;
pub const IDS_ITALIAN: i32 = 599;
pub const IDS_LAST: i32 = 600;

/// `IDS_LAST` как размер массива: число слотов в `MenuStrings[IDS_LAST]`.
pub const IDS_LAST_USIZE: usize = IDS_LAST as usize;

/// `HASH_SIZE` из MenuStrings.cpp: `256 * 4 * 4 == 4096 bytes`.
pub const HASH_SIZE: usize = 256;

/// `uchar16` из unicode_strtools.h. Dedup: локальный алиас канонического типа.
pub type UChar16 = u16;
/// `uchar32` из unicode_strtools.h. Dedup: локальный алиас канонического типа.
pub type UChar32 = u32;

/// `table_cp1251[64]` из mainui/Utils.cpp (строки 413-422), дословно:
/// кодпоинты Unicode для байтов CP1251 0x80..=0xBF.
pub const TABLE_CP1251: [i32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021,
    0x20AC, 0x2030, 0x0409, 0x2039, 0x040A, 0x040C, 0x040B, 0x040F,
    0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x007F, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F,
    0x00A0, 0x040E, 0x045E, 0x0408, 0x00A4, 0x0490, 0x00A6, 0x00A7,
    0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7,
    0x0451, 0x2116, 0x0454, 0x00BB, 0x0458, 0x0405, 0x0455, 0x0457,
];

/// Алиас под C-имя таблицы.
pub const table_cp1251: [i32; 64] = TABLE_CP1251;

// =====================================================================
// Дефолтная таблица MenuStrings (MenuStrings.cpp, строки 39-89)
// =====================================================================

/// Строит дефолтную таблицу: все 600 слотов `""`, кроме 14 непустых
/// (номера — комментарии-маркеры в C++ инициализаторе).
pub const fn build_default_menu_strings() -> [&'static str; IDS_LAST_USIZE] {
    let mut a = [""; IDS_LAST_USIZE];
    a[132] = "Display mode"; // IDS_VIDEO_MODECOL
    a[171] = "Reverse mouse"; // IDS_OPTS_REVERSE
    a[184] = "Mouse sensitivity"; // IDS_OPTS_SENSITIVITYHELP
    a[188] = "Return to game."; // IDS_MAIN_RETURNHELP
    a[189] = "Start a new game."; // IDS_MAIN_NEWGAMEHELP
    a[191] = "Load a previously saved game."; // IDS_MAIN_LOADHELP
    a[192] = "Load a saved game, save the current game."; // IDS_MAIN_LOADSAVEHELP
    a[193] = "Change game settings, configure controls"; // IDS_MAIN_CONFIGUREHELP
    a[234] = "Starting a Hazard Course will exit\nany current game, OK to exit?"; // IDS_TRAINING_EXITCURRENT
    a[236] = "Are you sure you want to quit?"; // IDS_MAIN_QUITPROMPT
    a[240] = "Starting a new game will exit\nany current game, OK to exit?"; // IDS_NEWGAME_NEWPROMPT
    a[400] = "Find more about Valve's product lineup"; // IDS_MAIN_PREVIEWSHELP
    a[402] = "http://store.steampowered.com/app/70/"; // IDS_MEDIA_PREVIEWURL
    a[530] = "Select a custom game"; // IDS_MAIN_CUSTOMHELP
    a
}

/// Дефолтная таблица `const char *MenuStrings[IDS_LAST]` (до замены
/// из `strings.lst` — в C массив мутабельный, строки подменяются
/// `StringCopy`).
pub const DEFAULT_MENU_STRINGS: [&'static str; IDS_LAST_USIZE] = build_default_menu_strings();

/// Алиас под C-имя глобального массива.
pub const MENU_STRINGS_DEFAULT: [&'static str; IDS_LAST_USIZE] = DEFAULT_MENU_STRINGS;

// =====================================================================
// Dedup: engine-зависимости (EngFuncs / gMenu.m_gameinfo)
// =====================================================================

/// Минимум `gMenu.m_gameinfo` (gameinfo_t), нужен только этот порт.
/// Dedup: свести с каноническим `gameinfo_t` (uses: title, gamefolder).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameInfo {
    /// `gMenu.m_gameinfo.title` — подставляется в alias-строки.
    pub title: String,
    /// `gMenu.m_gameinfo.gamefolder` — папка игры (valve/valve-like).
    pub gamefolder: String,
}

/// Локальный trait на enginecallback `EngFuncs`, используемые в
/// MenuStrings.cpp. Dedup: заменить каноническим `EngFuncs`.
pub trait MenuStringsEngine {
    /// `EngFuncs::COM_LoadFile(filename, &len)`: `None` = NULL
    /// (файла нет). Освобождение (`COM_FreeFile`) — drop `Vec`.
    fn load_file(&self, filename: &str) -> Option<Vec<u8>>;
    /// `EngFuncs::GetCvarString(name)` (`""`, если квара нет).
    fn get_cvar_string(&self, name: &str) -> String;
    /// `EngFuncs::ClientCmd(TRUE, cmd)` (первый арг. TRUE опущен).
    fn client_cmd(&self, cmd: &str);
    /// `Con_Printf(fmt, ...)`: сюда приходит уже отформатированная строка.
    fn con_printf(&self, msg: &str);
    /// `gMenu.m_gameinfo` (title/gamefolder).
    fn game_info(&self) -> GameInfo;
}

// =====================================================================
// Com_HashKey + словарь (hashed_cmds)
// =====================================================================

/// `Com_HashKey(string, hashSize)` из MenuStrings.cpp:
/// `hashKey = (hashKey + i) * 37 + tolower(string[i])`, потом `% hashSize`.
/// Арифметика `uint` с wraparound, `tolower` — ASCII (байты >= 0x80
/// в glibc tolower не меняет). `hash_size == 0` — в C деление на ноль;
/// здесь паника на `% 0`, как и там краш (не UB-чтение).
pub fn com_hash_key(string: &str, hash_size: u32) -> u32 {
    com_hash_key_bytes(string.as_bytes(), hash_size)
}

/// Байтовая версия `Com_HashKey` (строка в C обрезна на первом NUL).
pub fn com_hash_key_bytes(bytes: &[u8], hash_size: u32) -> u32 {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let mut hash_key: u32 = 0;
    for i in 0..end {
        let lower = bytes[i].to_ascii_lowercase() as u32;
        hash_key = hash_key
            .wrapping_add(i as u32)
            .wrapping_mul(37)
            .wrapping_add(lower);
    }
    hash_key % hash_size
}

/// Одна запись словаря — `struct dictionary_t` из MenuStrings.cpp
/// (`name`/`value` — в C отдельно наконченные `StringCopy` строки;
/// `next` — связный список бакета, тут `Vec` с prepend-порядком).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionaryEntry {
    pub name: String,
    pub value: String,
}

/// Хеш-таблица локализации: `hashed_cmds[HASH_SIZE]`.
/// Порядок в бакете: новые записи вставляются в голову (как
/// `elem->next = hashed_cmds[hash]`); замена существующей записи
/// (`Dictionary_Insert`, ветка `if(elem)`) меняет value на месте,
/// не двигая запись. Сравнение имён — `stricmp` (ASCII case-insensitive).
#[derive(Debug, Clone)]
pub struct LocalizationDictionary {
    buckets: Vec<Vec<DictionaryEntry>>,
}

impl Default for LocalizationDictionary {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalizationDictionary {
    /// Пустой словарь: 256 пустых бакетов (`memset(hashed_cmds,0,...)`).
    pub fn new() -> Self {
        LocalizationDictionary {
            buckets: (0..HASH_SIZE).map(|_| Vec::new()).collect(),
        }
    }

    /// Бакет для имени: `hashed_cmds[Com_HashKey(name, HASH_SIZE)]`.
    pub fn bucket_index(&self, name: &str) -> usize {
        com_hash_key(name, HASH_SIZE as u32) as usize
    }

    /// `Dictionary_GetBucket(name)` — цепочка бакета (только чтение).
    pub fn bucket_for(&self, name: &str) -> &[DictionaryEntry] {
        &self.buckets[self.bucket_index(name)]
    }

    /// `Dictionary_FindInBucket(bucket, name)`: поиск по `stricmp`.
    pub fn find_in_bucket<'a>(bucket: &'a [DictionaryEntry], name: &str) -> Option<&'a DictionaryEntry> {
        bucket.iter().find(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// Найти значение по имени.
    pub fn find(&self, name: &str) -> Option<&str> {
        Self::find_in_bucket(self.bucket_for(name), name).map(|e| e.value.as_str())
    }

    /// `Dictionary_Insert(name, second)`: если запись с тем же
    /// именем (stricmp) уже есть в бакете — заменить value,
    /// иначе вставить в голову бакета.
    pub fn insert(&mut self, name: &str, value: &str) {
        let idx = self.bucket_index(name);
        if let Some(e) = self.buckets[idx]
            .iter_mut()
            .find(|e| e.name.eq_ignore_ascii_case(name))
        {
            e.value = value.to_string();
        } else {
            self.buckets[idx].insert(
                0,
                DictionaryEntry {
                    name: name.to_string(),
                    value: value.to_string(),
                },
            );
        }
    }

    /// `Localize_Free`: освободить все записи. (В C указатели
    /// бакетов при этом не обнуляются — здесь корректный clear.)
    pub fn clear(&mut self) {
        for b in &mut self.buckets {
            b.clear();
        }
    }

    /// Суммарное число записей во всех бакетах.
    pub fn len(&self) -> usize {
        self.buckets.iter().map(|b| b.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// =====================================================================
// UTFToCP1251 (MenuStrings.cpp, строки 184-290) — порт 1:1
// =====================================================================

/// `UTFToCP1251(out, instr, len, maxoutlen)`: UTF-8 -> байты CP1252/CP1251.
/// Возвращает число записанных байт (в C также пишется NUL на `out[out_pos]`
/// при возврате — здесь NUL пишется, если в буфере есть место).
///
/// Детали оригинала, сохранённые намеренно:
/// - lead-байт >= 0xF8 пропускается молча;
/// - одиночный `'\''` (backslash), за которым не идёт `'\'`, пропускается
///   (следующий байт обрабатывается как обычный символ);
/// - байты-продолжения вне ожидаемой длины сбрасывают состояние decoding;
/// - кодпоинт, не попавший ни в CP1252 (`0x80..=0xFF`), ни в кириллицу
///   (`0x410..=0x44F`), ни в `table_cp1251`, просто теряется (его
///   lead-байт уже съеден, байты-продолжения доберёт сброс состояния);
/// - если `instr-pos >= len` — ранний выход с уже записанным NUL.
/// `out` и `instr` не должны алиаситься (в C вызывающий передаёт
/// один буфер на оба; для этого есть [`utf_to_cp1251_bytes`]).
pub fn utf_to_cp1251(out: &mut [u8], instr: &[u8], len: usize, maxoutlen: usize) -> usize {
    fn byte_at(instr: &[u8], pos: usize) -> u8 {
        instr.get(pos).copied().unwrap_or(0)
    }
    let mut m: i32 = -1;
    let mut k: i32 = 0;
    let mut uc: i32 = 0;
    let mut in_pos: usize = 0;
    let mut out_pos: usize = 0;

    while byte_at(instr, in_pos) != 0 && out_pos < maxoutlen && out_pos < out.len() {
        let inn = byte_at(instr, in_pos) as i32;
        if in_pos >= len {
            if out_pos < out.len() {
                out[out_pos] = 0;
            }
            return out_pos;
        }

        if m == -1 {
            uc = 0;
            if inn >= 0xF8 {
                in_pos += 1;
                continue;
            } else if inn >= 0xF0 {
                uc = inn & 0x07;
                m = 3;
            } else if inn >= 0xE0 {
                uc = inn & 0x0F;
                m = 2;
            } else if inn >= 0xC0 {
                uc = inn & 0x1F;
                m = 1;
            } else if inn <= 0x7F {
                if inn == b'\\' as i32 && byte_at(instr, in_pos + 1) != b'\\' {
                    in_pos += 1;
                    continue;
                }
                out[out_pos] = byte_at(instr, in_pos);
                out_pos += 1;
                in_pos += 1;
                continue;
            }
            k = 0;
            in_pos += 1;
            continue;
        } else if k <= m {
            uc <<= 6;
            uc += inn & 0x3F;
            k += 1;
        }

        if inn > 0xBF || m < 0 {
            m = -1;
            in_pos += 1;
            continue;
        }

        if k == m {
            k = -1;
            m = -1;
            if uc > 0x7F && uc <= 0xFF {
                out[out_pos] = uc as u8;
                out_pos += 1;
                in_pos += 1;
                continue;
            }
            if (0x0410..=0x042F).contains(&uc) {
                out[out_pos] = (uc - 0x410 + 0xC0) as u8;
                out_pos += 1;
                in_pos += 1;
                continue;
            } else if (0x0430..=0x044F).contains(&uc) {
                out[out_pos] = (uc - 0x430 + 0xE0) as u8;
                out_pos += 1;
                in_pos += 1;
                continue;
            } else {
                for i in 0..64 {
                    if TABLE_CP1251[i] == uc {
                        out[out_pos] = (i + 0x80) as u8;
                        out_pos += 1;
                        in_pos += 1;
                        break;
                    }
                }
                continue;
            }
        }
        in_pos += 1;
    }
    if out_pos < out.len() {
        out[out_pos] = 0;
    }
    out_pos
}

/// C-имя той же функции.
pub fn UTFToCP1251(out: &mut [u8], instr: &[u8], len: usize, maxoutlen: usize) -> usize {
    utf_to_cp1251(out, instr, len, maxoutlen)
}

/// Удобная обёртка без алиасинга: входной UTF-8 -> `Vec<u8>` CP1251
/// (аналог in-place вызова `UTFToCP1251(buf, buf, n, n)` из
/// `Localize_AddToDictionary` под `XASH_DISABLE_FWGS_EXTENSIONS`).
pub fn utf_to_cp1251_bytes(instr: &[u8], len: usize, maxoutlen: usize) -> Vec<u8> {
    let mut out = vec![0u8; maxoutlen];
    let n = utf_to_cp1251(&mut out, instr, len, maxoutlen);
    out.truncate(n);
    out
}

/// Байты CP1251 -> Unicode-`String` (обратная сторона [`utf_to_cp1251_bytes`]
/// для хранения в `String`): 0x00..=0x7F — ASCII (0 останавливает, как
/// C-строка), 0x80..=0xBF — `table_cp1251`, 0xC0..=0xFF — U+0410+.
pub fn cp1251_bytes_to_string(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    for &b in bytes {
        if b == 0 {
            break;
        }
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80..=0xBF => {
                char::from_u32(TABLE_CP1251[(b - 0x80) as usize] as u32).unwrap_or('?')
            }
            _ => char::from_u32(0x0410 + (b as u32 - 0xC0)).unwrap_or('?'),
        };
        s.push(ch);
    }
    s
}

// =====================================================================
// Q_UTF16ToUTF8 (unicode_strtools) — локальный минимум, политика REPLACE
// =====================================================================

/// `Q_IsValidUChar32` из unicode_strtools.cpp.
pub fn q_is_valid_uchar32(v: UChar32) -> bool {
    v < 0x110000
        && v.wrapping_sub(0x00D800) > 0x7FF
        && (v & 0xFFFF) < 0xFFFE
        && v.wrapping_sub(0x00FDD0) > 0x1F
}

/// `Q_UTF16ToUTF8` с `STRINGCONVERT_ASSERT_REPLACE`: неверная
/// последовательность -> `'?'` (63), как `Q_UTF16ToUChar32`.
/// Строка в C обрезна на первом NUL-юните. `max_out_bytes` —
/// размер dest-буфера в C (`nMaxOut = size - 1` символов CP1251/UTF-8
/// байт; переполнение обрезает выход). `None` = без лимита.
pub fn q_utf16_to_utf8_bytes(input: &[UChar16], max_out_bytes: Option<usize>) -> Vec<u8> {
    let limit = max_out_bytes.map(|n| n.saturating_sub(1));
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < input.len() {
        let first = input[i];
        if first == 0 {
            break;
        }
        let (ch, consumed): (char, usize) = if q_is_valid_uchar32(first as UChar32) {
            (char::from_u32(first as UChar32).unwrap_or('?'), 1)
        } else if !(0xD800..0xDC00).contains(&first)
            || i + 1 >= input.len()
            || !(0xDC00..0xE000).contains(&input[i + 1])
        {
            ('?', 1)
        } else {
            let combined = 0x10000
                + (((first - 0xD800) as UChar32) << 10)
                + (input[i + 1] - 0xDC00) as UChar32;
            (
                if q_is_valid_uchar32(combined) {
                    char::from_u32(combined).unwrap_or('?')
                } else {
                    '?'
                },
                2,
            )
        };
        if let Some(lim) = limit {
            let mut buf = [0u8; 4];
            let enc = ch.encode_utf8(&mut buf);
            if out.len() + enc.len() > lim {
                break;
            }
            out.extend_from_slice(enc.as_bytes());
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        }
        i += consumed;
    }
    out
}

/// `Q_UTF16ToUTF8` без лимита dest-буфера -> `String`.
pub fn q_utf16_to_utf8(input: &[UChar16]) -> String {
    String::from_utf8_lossy(&q_utf16_to_utf8_bytes(input, None)).into_owned()
}

// =====================================================================
// COM_ParseFile (engine/common/common.c) — чистая функция, локально
// =====================================================================

/// `COM_ParseFile(data, token)`: следующий токен и новая позиция.
/// `None` = NULL (EOF / вход исчерпан; в C `token[0] = 0`).
/// Пропускает пробелы (`<= ' '`), `//`-комментарии до конца строки;
/// кавычки `"..."` (единственный escape — `\"`); одиночные символы
/// `{ } ( ) ' ,` — отдельный токен; иначе «слово» до пробела/одиночного.
/// Переполнение token-буфера в C (1024/4096) в Rust не эмулируется:
/// токен растёт без лимита.
pub fn com_parse_file(data: &[u8], pos: usize) -> Option<(Vec<u8>, usize)> {
    if pos > data.len() {
        return None;
    }
    let mut p = pos;
    let mut token: Vec<u8> = Vec::new();

    // skip whitespace + // comments (goto skipwhite в C)
    let mut c: u8;
    'skipwhite: loop {
        c = data.get(p).copied().unwrap_or(0);
        if c <= b' ' {
            if c == 0 {
                return None;
            }
            p += 1;
            continue;
        }
        if c == b'/' && data.get(p + 1).copied() == Some(b'/') {
            while p < data.len() && data[p] != b'\n' {
                p += 1;
            }
            continue 'skipwhite;
        }
        break;
    }

    // quoted string
    if c == b'"' {
        p += 1;
        loop {
            let ch = data.get(p).copied().unwrap_or(0);
            if ch == 0 {
                return Some((token, p));
            }
            p += 1;
            if ch == b'\\' && data.get(p).copied() == Some(b'"') {
                token.push(data[p]);
                p += 1;
                continue;
            }
            if ch == b'"' {
                return Some((token, p));
            }
            token.push(ch);
        }
    }

    let is_single = |b: u8| matches!(b, b'{' | b'}' | b')' | b'(' | b'\'' | b',');

    // parse a regular word (do-while в C)
    if is_single(c) {
        token.push(c);
        return Some((token, p + 1));
    }
    let mut cur = c;
    loop {
        token.push(cur);
        p += 1;
        cur = data.get(p).copied().unwrap_or(0);
        if is_single(cur) || cur <= 32 {
            break;
        }
    }
    Some((token, p))
}

/// Следующий токен как `String` (CP1251-байты уже декодированы
/// вызывающим в Unicode либо валидны в UTF-8; невалидное — lossy).
pub fn token_to_string(token: &[u8]) -> String {
    String::from_utf8_lossy(token).into_owned()
}

/// `atoi` в том виде, как используется для `string_num` в
/// `UI_LoadCustomStrings`: ведущие цифры (знак/пробелы не ожидаются —
/// отсекаются вызывающим по первой цифре).
fn atoi_like(token: &str) -> i32 {
    let mut v: i64 = 0;
    let mut seen = false;
    for &b in token.as_bytes() {
        if b.is_ascii_digit() {
            seen = true;
            v = v.saturating_mul(10).saturating_add((b - b'0') as i64);
        } else {
            break;
        }
    }
    if seen {
        v.min(i32::MAX as i64) as i32
    } else {
        0
    }
}

// =====================================================================
// UI_InitAliasStrings: таблица алиасов + минимальный sprintf("%s")
// =====================================================================

/// Один элемент таблицы `aliasStrings[]` из `UI_InitAliasStrings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AliasStringDef {
    /// `defAliasString` — формат с одним `%s`.
    pub default_format: &'static str,
    /// `idx` — индекс в `MenuStrings` (значение `IDS_*`).
    pub idx: i32,
}

/// Таблица `aliasStrings` из MenuStrings.cpp (строки 151-160), дословно.
pub const ALIAS_STRINGS: [AliasStringDef; 7] = [
    AliasStringDef { default_format: "Quit %s without\nsaving current game?", idx: IDS_MAIN_QUITPROMPTINGAME },
    AliasStringDef { default_format: "Learn how to play %s", idx: IDS_MAIN_TRAININGHELP },
    AliasStringDef { default_format: "Play %s on the 'easy' skill setting", idx: IDS_NEWGAME_EASYHELP },
    AliasStringDef { default_format: "Play %s on the 'medium' skill setting", idx: IDS_NEWGAME_MEDIUMHELP },
    AliasStringDef { default_format: "Play %s on the 'difficult' skill setting", idx: IDS_NEWGAME_DIFFICULTHELP },
    AliasStringDef { default_format: "Quit playing %s", idx: IDS_MAIN_QUITHELP },
    AliasStringDef { default_format: "Search for %s servers, configure character", idx: IDS_MAIN_MULTIPLAYERHELP },
];

/// Минимальный `sprintf(buf, fmt, title)`: `%s` -> title, `%%` -> `%`.
/// Прочие `%x` — в C это UB/мусор при одном арге; здесь `%` и неизвестная
/// буква проходят как есть (следующий символ не поглощается).
/// В C `token2[1024]` — переполнение при длинном title есть UB;
/// здесь результат не обрезается (безопасное отклонение).
pub fn sprintf_menu(fmt: &str, title: &str) -> String {
    let mut out = String::with_capacity(fmt.len() + title.len());
    let bytes = fmt.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b's' => {
                    out.push_str(title);
                    i += 2;
                    continue;
                }
                b'%' => {
                    out.push('%');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        // копируем один UTF-8 символ как есть
        let rest = &fmt[i..];
        let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        out.push_str(&rest[..ch_len]);
        i += ch_len.max(1);
    }
    out
}

// =====================================================================
// Состояние: MenuStrings[] + словарь (глобалы MenuStrings.cpp)
// =====================================================================

/// Состояние, соответствующее глобалам `MenuStrings[IDS_LAST]` и
/// `hashed_cmds[HASH_SIZE]` из MenuStrings.cpp.
#[derive(Debug, Clone)]
pub struct MenuStringsState {
    /// `MenuStrings[IDS_LAST]` (мутируется `UI_LoadCustomStrings` /
    /// `UI_InitAliasStrings`).
    pub strings: [String; IDS_LAST_USIZE],
    /// `hashed_cmds` — словарь локализации.
    pub dictionary: LocalizationDictionary,
    /// Эмуляция `#ifdef XASH_DISABLE_FWGS_EXTENSIONS` в
    /// `Localize_AddToDictionary`: после UTF16->UTF8 дополнительно
    /// прогонять через [`utf_to_cp1251`] и декодировать CP1251
    /// обратно в Unicode (см. шапку модуля).
    pub disable_fwgs_extensions: bool,
}

impl Default for MenuStringsState {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuStringsState {
    /// Свежее состояние: дефолтная таблица, пустой словарь.
    pub fn new() -> Self {
        MenuStringsState {
            strings: std::array::from_fn(|i| DEFAULT_MENU_STRINGS[i].to_string()),
            dictionary: LocalizationDictionary::new(),
            disable_fwgs_extensions: false,
        }
    }

    /// Строка по индексу `IDS_*`.
    pub fn menu_string(&self, idx: usize) -> &str {
        &self.strings[idx]
    }

    /// Заменить строку по индексу (аналог `MenuStrings[idx] = StringCopy(..)`).
    pub fn set_menu_string(&mut self, idx: usize, value: impl Into<String>) {
        self.strings[idx] = value.into();
    }

    /// `L(szStr)` — «L means Localize!»:
    /// - `NULL` в Rust нет: пустой вход возвращается как есть;
    /// - один ведущий `'#'` отрезается; поиск по словарю без `#`;
    /// - найдено -> значение словаря; не найдено -> сам вход
    ///   (уже без `#`, как указатель `szStr++` в C).
    pub fn l<'a>(&'a self, sz_str: &'a str) -> &'a str {
        let stripped = sz_str.strip_prefix('#').unwrap_or(sz_str);
        self.dictionary.find(stripped).unwrap_or(stripped)
    }

    /// Алиас [`l`](MenuStringsState::l).
    pub fn localize<'a>(&'a self, sz_str: &'a str) -> &'a str {
        self.l(sz_str)
    }

    /// `UI_InitAliasStrings()`: для каждого алиаса, чей слот ещё пуст,
    /// берём формат из словаря (`StringsList_<idx>`) либо дефолт,
    /// подставляем title игры и кладём результат и в таблицу, и в словарь.
    pub fn init_alias_strings(&mut self, game_title: &str) {
        for def in ALIAS_STRINGS {
            let idx = def.idx as usize;
            if !self.strings[idx].is_empty() {
                continue; // уже инициализировано из strings.lst
            }
            let token = format!("StringsList_{}", def.idx);
            // C: fmt = L(token); if (fmt == token) fmt = default.
            // Указательное равенство == «не найдено в словаре».
            let fmt = self
                .dictionary
                .find(&token)
                .map(|s| s.to_string())
                .unwrap_or_else(|| def.default_format.to_string());
            let formatted = sprintf_menu(&fmt, game_title);
            self.strings[idx] = formatted.clone();
            self.dictionary.insert(&token, &formatted);
        }
    }

    /// `Localize_AddToDictionary(name, lang)`: читает
    /// `resource/<name>_<lang>.txt` (UTF-16LE с BOM), разбирает
    /// `lang { Language <..> Tokens { <key> <value> ... } }`
    /// и кладёт пары в словарь. Возвращает число вставленных слов
    /// (в C — только печать в консоль).
    pub fn localize_add_to_dictionary<E: MenuStringsEngine>(
        &mut self,
        eng: &E,
        name: &str,
        lang: &str,
    ) -> usize {
        let filename = format!("resource/{}_{}.txt", name, lang);
        let Some(buf) = eng.load_file(&filename) else {
            eng.con_printf(&format!(
                "Couldn't open file {}. Some strings will not be localized!.\n",
                filename
            ));
            return 0;
        };

        // C: memcpy(autf16, pFileBuf + 2, unicodeLength - 1);
        //    autf16[unicodeLength/2 - 1] = 0;
        // Эффект: юниты LE из buf[2..], число = len/2 - 1
        // (включительно с возможным терминальным NUL-юнитом).
        // Короткий файл (< 2 байт) в C — UB/OOB; здесь пустой текст.
        let units: Vec<UChar16> = if buf.len() >= 2 {
            let count = buf.len() / 2 - 1;
            (0..count)
                .map(|j| {
                    let lo = buf.get(2 + 2 * j).copied().unwrap_or(0) as UChar16;
                    let hi = buf.get(2 + 2 * j + 1).copied().unwrap_or(0) as UChar16;
                    lo | (hi << 8)
                })
                .collect()
        } else {
            Vec::new()
        };
        let ansi_length = buf.len() + 1;
        let utf8 = q_utf16_to_utf8_bytes(&units, Some(ansi_length));
        let text: String = if self.disable_fwgs_extensions {
            let cp = utf_to_cp1251_bytes(&utf8, ansi_length, ansi_length);
            cp1251_bytes_to_string(&cp)
        } else {
            String::from_utf8_lossy(&utf8).into_owned()
        };
        let data = text.as_bytes();

        let mut pos = 0usize;
        // helpers inline: token как String, "" на EOF (как token[0]=0)
        let next_token = |pos: &mut usize| -> String {
            match com_parse_file(data, *pos) {
                Some((tok, np)) => {
                    *pos = np;
                    token_to_string(&tok)
                }
                None => String::new(),
            }
        };

        let token = next_token(&mut pos);
        if !token.eq_ignore_ascii_case("lang") {
            eng.con_printf(&format!(
                "Localize_AddToDict( {}, {} ): invalid header, got {}",
                name, lang, token
            ));
            return 0;
        }
        let token = next_token(&mut pos);
        if token != "{" {
            eng.con_printf(&format!(
                "Localize_AddToDict( {}, {} ): want {{, got {}",
                name, lang, token
            ));
            return 0;
        }
        let token = next_token(&mut pos);
        if !token.eq_ignore_ascii_case("Language") {
            eng.con_printf(&format!(
                "Localize_AddToDict( {}, {} ): want Language, got {}",
                name, lang, token
            ));
            return 0;
        }
        let _ = next_token(&mut pos); // skip language actual name
        let token = next_token(&mut pos);
        if !token.eq_ignore_ascii_case("Tokens") {
            eng.con_printf(&format!(
                "Localize_AddToDict( {}, {} ): want Tokens, got {}",
                name, lang, token
            ));
            return 0;
        }
        let token = next_token(&mut pos);
        if token != "{" {
            eng.con_printf(&format!(
                "Localize_AddToDict( {}, {} ): want {{ after Tokens, got {}",
                name, lang, token
            ));
            return 0;
        }

        let mut count = 0usize;
        loop {
            // pfile = COM_ParseFile(pfile, token); while(pfile)
            let key = match com_parse_file(data, pos) {
                Some((tok, np)) => {
                    pos = np;
                    token_to_string(&tok)
                }
                None => break,
            };
            if key == "}" {
                break;
            }
            let value_opt = com_parse_file(data, pos);
            let value = match &value_opt {
                Some((tok, np)) => {
                    pos = *np;
                    token_to_string(tok)
                }
                None => String::new(),
            };
            if value == "}" {
                break;
            }
            if value_opt.is_some() {
                self.dictionary.insert(&key, &value);
                count += 1;
            } else {
                break; // pfile == NULL: в C цикл завершится на след. итерации
            }
        }

        eng.con_printf(&format!(
            "Localize_AddToDict: loaded {} words from {}\n",
            count, filename
        ));
        count
    }

    /// `Localize_Init()`: `exec mainui.cfg`, очистка словаря,
    /// pre-load дефолтов (`StringsList_<i>`) и файлов
    /// mainui/gameui/valve/<gamedir> для текущего языка.
    pub fn localize_init<E: MenuStringsEngine>(&mut self, eng: &E) {
        eng.client_cmd("exec mainui.cfg\n");
        self.dictionary.clear();

        for i in 0..IDS_LAST_USIZE {
            if self.strings[i].is_empty() {
                continue;
            }
            let buf = format!("StringsList_{}", i);
            let value = self.strings[i].clone();
            self.dictionary.insert(&buf, &value);
        }

        let mut language = eng.get_cvar_string("ui_language");
        if language.is_empty() {
            language = "english".to_string();
        }
        let gamedir = eng.game_info().gamefolder;

        if gamedir != "mainui" {
            self.localize_add_to_dictionary(eng, "mainui", &language);
        }
        if gamedir != "gameui" {
            self.localize_add_to_dictionary(eng, "gameui", &language);
        }
        if gamedir != "valve" {
            self.localize_add_to_dictionary(eng, "valve", &language);
        }
        self.localize_add_to_dictionary(eng, &gamedir, &language);
    }

    /// `UI_LoadCustomStrings()`: `gfx/shell/strings.lst` (пары
    /// `<номер> <строка>`, номер вне 0..=599 пропускается), затем
    /// `Localize_Init` и `UI_InitAliasStrings`.
    pub fn load_custom_strings<E: MenuStringsEngine>(&mut self, eng: &E) {
        if let Some(afile) = eng.load_file("gfx/shell/strings.lst") {
            let mut pos = 0usize;
            loop {
                let token = match com_parse_file(&afile, pos) {
                    Some((tok, np)) => {
                        pos = np;
                        token_to_string(&tok)
                    }
                    None => break,
                };
                if token.as_bytes().first().map(|b| b.is_ascii_digit()) != Some(true) {
                    continue;
                }
                let string_num = atoi_like(&token);
                if string_num < 0 || string_num > (IDS_LAST - 1) {
                    continue;
                }
                // parse new string (NULL -> token "" в C)
                match com_parse_file(&afile, pos) {
                    Some((tok, np)) => {
                        pos = np;
                        self.strings[string_num as usize] = token_to_string(&tok);
                    }
                    None => {
                        self.strings[string_num as usize] = String::new();
                        break;
                    }
                }
            }
        }
        self.localize_init(eng);
        let title = eng.game_info().title;
        self.init_alias_strings(&title);
    }

    /// `UI_FreeCustomStrings()` -> `Localize_Free()`: только словарь
    /// (строки таблицы в C не освобождаются — утечка; здесь таблица
    /// остаётся, словарь очищается).
    pub fn free_custom_strings(&mut self) {
        self.dictionary.clear();
    }
}

/// Свободная обёртка: `UI_LoadCustomStrings()`.
pub fn ui_load_custom_strings<E: MenuStringsEngine>(state: &mut MenuStringsState, eng: &E) {
    state.load_custom_strings(eng);
}

/// Свободная обёртка: `UI_InitAliasStrings()`.
pub fn ui_init_alias_strings(state: &mut MenuStringsState, game_title: &str) {
    state.init_alias_strings(game_title);
}

/// Свободная обёртка: `UI_FreeCustomStrings()`.
pub fn ui_free_custom_strings(state: &mut MenuStringsState) {
    state.free_custom_strings();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockEngine {
        files: HashMap<String, Vec<u8>>,
        cvars: HashMap<String, String>,
        title: String,
        gamefolder: String,
        cmds: RefCell<Vec<String>>,
        prints: RefCell<Vec<String>>,
    }

    impl MenuStringsEngine for MockEngine {
        fn load_file(&self, filename: &str) -> Option<Vec<u8>> {
            self.files.get(filename).cloned()
        }
        fn get_cvar_string(&self, name: &str) -> String {
            self.cvars.get(name).cloned().unwrap_or_default()
        }
        fn client_cmd(&self, cmd: &str) {
            self.cmds.borrow_mut().push(cmd.to_string());
        }
        fn con_printf(&self, msg: &str) {
            self.prints.borrow_mut().push(msg.to_string());
        }
        fn game_info(&self) -> GameInfo {
            GameInfo {
                title: self.title.clone(),
                gamefolder: self.gamefolder.clone(),
            }
        }
    }

    fn mock() -> MockEngine {
        let mut e = MockEngine::default();
        e.title = "Half-Life".to_string();
        e.gamefolder = "valve".to_string();
        e
    }

    /// UTF-16LE файл локализации: BOM + юниты текста (+ терминальный 0).
    fn utf16_file(text: &str) -> Vec<u8> {
        let mut v = vec![0xFFu8, 0xFE];
        for u in text.encode_utf16() {
            v.push((u & 0xFF) as u8);
            v.push((u >> 8) as u8);
        }
        v.push(0);
        v.push(0);
        v
    }

    #[test]
    fn ids_constants_and_gaps() {
        assert_eq!(IDS_LANGUAGE, 1);
        assert_eq!(IDS_LAST, 600);
        assert_eq!(IDS_LAST_USIZE, 600);
        assert_eq!(IDS_PROFILE_COLOR, 18);
        assert_eq!(IDS_BTN_START, 309);
        assert_eq!(IDS_PROFILE_LOGOCOLOR, 311); // 310 в оригинале отсутствует
        assert_eq!(IDS_WON_CDINUSE, 459); // 458 отсутствует
        assert_eq!(IDS_REFRESH_SERVERS, 552); // 551 отсутствует
        assert_eq!(IDS_FILTER_ISNOTPROXY, 584); // 582 отсутствует
        assert_eq!(IDS_ITALIAN, 599);
    }

    #[test]
    fn default_table_exactly_14_nonempty() {
        let st = MenuStringsState::new();
        assert_eq!(st.strings.len(), 600);
        let nonempty: Vec<usize> = (0..600).filter(|&i| !st.strings[i].is_empty()).collect();
        assert_eq!(nonempty, vec![132, 171, 184, 188, 189, 191, 192, 193, 234, 236, 240, 400, 402, 530]);
        assert_eq!(st.menu_string(132), "Display mode");
        assert_eq!(st.menu_string(171), "Reverse mouse");
        assert_eq!(st.menu_string(184), "Mouse sensitivity");
        assert_eq!(st.menu_string(188), "Return to game.");
        assert_eq!(st.menu_string(234), "Starting a Hazard Course will exit\nany current game, OK to exit?");
        assert_eq!(st.menu_string(236), "Are you sure you want to quit?");
        assert_eq!(st.menu_string(400), "Find more about Valve's product lineup");
        assert_eq!(st.menu_string(402), "http://store.steampowered.com/app/70/");
        assert_eq!(st.menu_string(530), "Select a custom game");
    }

    #[test]
    fn hash_key_known_values() {
        assert_eq!(com_hash_key("", 256), 0);
        assert_eq!(com_hash_key("A", 256), 97);
        assert_eq!(com_hash_key("a", 256), 97); // tolower
        assert_eq!(com_hash_key("AB", 256), 140); // (97+1)*37+98 = 3724 % 256
        assert_eq!(com_hash_key("ab", 256), 140);
        assert_eq!(com_hash_key("A\0ignored", 256), 97); // обрезается на NUL
        assert_eq!(com_hash_key_bytes(b"A", 256), 97);
    }

    #[test]
    fn dictionary_insert_replace_case_insensitive() {
        let mut d = LocalizationDictionary::new();
        d.insert("TokenOne", "v1");
        assert_eq!(d.find("tokenone"), Some("v1"));
        assert_eq!(d.len(), 1);
        d.insert("TOKENONE", "v2"); // stricmp-совпадение: replace
        assert_eq!(d.find("TokenOne"), Some("v2"));
        assert_eq!(d.len(), 1);
        d.insert("Other", "x");
        assert_eq!(d.len(), 2);
        d.clear();
        assert!(d.is_empty());
        assert_eq!(d.find("TokenOne"), None);
    }

    #[test]
    fn localize_l_strips_hash_and_falls_back() {
        let mut st = MenuStringsState::new();
        st.dictionary.insert("IDS_BTN_OK", "OK!");
        assert_eq!(st.l("IDS_BTN_OK"), "OK!");
        assert_eq!(st.l("IDS_BTN_OK"), "OK!");
        assert_eq!(st.l("#ids_btn_ok"), "OK!"); // stricmp в словаре
        assert_eq!(st.l("#Missing"), "Missing"); // без '#', как szStr++ в C
        assert_eq!(st.l("Plain"), "Plain");
        assert_eq!(st.l(""), "");
        assert_eq!(st.l("#"), "");
    }

    #[test]
    fn alias_strings_default_and_skips_preset() {
        let mut st = MenuStringsState::new();
        st.init_alias_strings("Half-Life");
        assert_eq!(st.menu_string(IDS_MAIN_QUITPROMPTINGAME as usize),
                   "Quit Half-Life without\nsaving current game?");
        assert_eq!(st.menu_string(IDS_MAIN_TRAININGHELP as usize), "Learn how to play Half-Life");
        assert_eq!(st.menu_string(IDS_NEWGAME_EASYHELP as usize),
                   "Play Half-Life on the 'easy' skill setting");
        assert_eq!(st.menu_string(IDS_NEWGAME_DIFFICULTHELP as usize),
                   "Play Half-Life on the 'difficult' skill setting");
        assert_eq!(st.menu_string(IDS_MAIN_QUITHELP as usize), "Quit playing Half-Life");
        assert_eq!(st.menu_string(IDS_MAIN_MULTIPLAYERHELP as usize),
                   "Search for Half-Life servers, configure character");
        // и в словарь под StringsList_<idx>
        assert_eq!(st.dictionary.find("StringsList_235"), Some("Quit Half-Life without\nsaving current game?"));

        // предзаполненный слот (из strings.lst) не трогается
        let mut st2 = MenuStringsState::new();
        st2.set_menu_string(IDS_MAIN_QUITHELP as usize, "preset");
        st2.init_alias_strings("X");
        assert_eq!(st2.menu_string(IDS_MAIN_QUITHELP as usize), "preset");
    }

    #[test]
    fn alias_strings_use_dictionary_format() {
        let mut st = MenuStringsState::new();
        st.dictionary.insert("StringsList_196", "Exit %s now");
        st.init_alias_strings("Game");
        assert_eq!(st.menu_string(196), "Exit Game now");
    }

    #[test]
    fn sprintf_menu_formats() {
        assert_eq!(sprintf_menu("Play %s ok", "HL"), "Play HL ok");
        assert_eq!(sprintf_menu("100%% %s", "HL"), "100% HL");
        assert_eq!(sprintf_menu("no fmt", "HL"), "no fmt");
        assert_eq!(sprintf_menu("trailing %", "HL"), "trailing %");
        assert_eq!(sprintf_menu("%s and %s", "HL"), "HL and HL");
    }

    #[test]
    fn utf8_to_cp1251_ascii_and_backslash() {
        assert_eq!(utf_to_cp1251_bytes(b"hello", 100, 100), b"hello");
        // '\n' (backslash + n): backslash пропускается -> "n"
        assert_eq!(utf_to_cp1251_bytes(br"\n", 100, 100), b"n");
        // два backslash: первый копируется, второй (след. = NUL) пропускается -> "\"
        assert_eq!(utf_to_cp1251_bytes(br"\\", 100, 100), b"\\");
        // backslash в конце строки теряется
        assert_eq!(utf_to_cp1251_bytes(b"ab\\", 100, 100), b"ab");
    }

    #[test]
    fn utf8_to_cp1251_cyrillic_and_cp1252_and_table() {
        // А = U+0410 (D0 90) -> 0xC0; а = U+0430 (D0 B0) -> 0xE0
        assert_eq!(utf_to_cp1251_bytes("Аа".as_bytes(), 100, 100), vec![0xC0, 0xE0]);
        // é = U+00E9 (C3 A9) -> CP1252 0xE9 напрямую
        assert_eq!(utf_to_cp1251_bytes("é".as_bytes(), 100, 100), vec![0xE9u8]);
        // € = U+20AC (E2 82 AC) -> table_cp1251[8] -> 0x88
        assert_eq!(utf_to_cp1251_bytes("€".as_bytes(), 100, 100), vec![0x88u8]);
        // lead >= 0xF8 пропускается, следующий байт — обычный
        assert_eq!(utf_to_cp1251_bytes(&[0xF8, b'x'], 100, 100), b"x");
        // stray continuation 0x80 без lead — пропускается
        assert_eq!(utf_to_cp1251_bytes(&[0x80, b'y'], 100, 100), b"y");
        // неизвестный кодпоинт (U+4E2D) теряется целиком
        assert_eq!(utf_to_cp1251_bytes("中a".as_bytes(), 100, 100), b"a");
    }

    #[test]
    fn utf8_to_cp1251_len_and_maxout_limits() {
        let mut out = [0u8; 8];
        // len ограничивает потребление входа: после 2 байт — ранний выход
        let n = utf_to_cp1251(&mut out, b"hello", 2, 8);
        assert_eq!(n, 2);
        assert_eq!(&out[..2], b"he");
        assert_eq!(out[2], 0);
        // maxoutlen ограничивает выход
        let mut out2 = [0u8; 8];
        let n = utf_to_cp1251(&mut out2, b"hello", 100, 3);
        assert_eq!(n, 3);
    }

    #[test]
    fn cp1251_decode_roundtrip() {
        let s = cp1251_bytes_to_string(&[0xC0, 0xE0, 0x88, b'A']);
        assert_eq!(s, "Аа€A");
        assert_eq!(cp1251_bytes_to_string(b"ab\0cd"), "ab");
    }

    #[test]
    fn parse_file_tokens() {
        let (t, p) = com_parse_file(b"  hello world", 0).unwrap();
        assert_eq!(token_to_string(&t), "hello");
        assert_eq!(p, 7);
        // // комментарий
        let (t, _) = com_parse_file(b"// comment\nnext", 0).unwrap();
        assert_eq!(token_to_string(&t), "next");
        // quoted с \" escape
        let (t, _) = com_parse_file(br#""a\"b" rest"#, 0).unwrap();
        assert_eq!(token_to_string(&t), "a\"b");
        // одиночные {}
        let (t, p) = com_parse_file(b"{x}", 0).unwrap();
        assert_eq!(token_to_string(&t), "{");
        assert_eq!(p, 1);
        // слово останавливается перед одиночным символом
        let (t, p) = com_parse_file(b"abc{", 0).unwrap();
        assert_eq!(token_to_string(&t), "abc");
        assert_eq!(&b"abc{"[p..], b"{");
        // EOF
        assert!(com_parse_file(b"   ", 0).is_none());
        assert!(com_parse_file(b"", 0).is_none());
        // незакрытая цитата — токен до конца
        let (t, _) = com_parse_file(b"\"unterminated", 0).unwrap();
        assert_eq!(token_to_string(&t), "unterminated");
    }

    #[test]
    fn utf16_to_utf8_replace_policy() {
        assert_eq!(q_utf16_to_utf8("AB".encode_utf16().collect::<Vec<_>>().as_slice()), "AB");
        // суррогатная пара U+1F600
        assert_eq!(q_utf16_to_utf8(&[0xD83D, 0xDE00]), "\u{1F600}");
        // одинокий high surrogate -> '?'
        assert_eq!(q_utf16_to_utf8(&[0xD83D, b'A' as u16]), "?A");
        // NUL обрезает
        assert_eq!(q_utf16_to_utf8(&[b'A' as u16, 0, b'B' as u16]), "A");
        // FFFE невалиден по Q_IsValidUChar32 -> '?'
        assert_eq!(q_utf16_to_utf8(&[0xFFFE]), "?");
    }

    #[test]
    fn localize_add_to_dictionary_ok_and_errors() {
        let mut eng = mock();
        eng.files.insert(
            "resource/valve_english.txt".to_string(),
            utf16_file("lang { Language \"English\" Tokens { \"IDS_BTN_OK\" \"OK\" \"IDS_BTN_YES\" \"Yes\" } }"),
        );
        let mut st = MenuStringsState::new();
        let n = st.localize_add_to_dictionary(&eng, "valve", "english");
        assert_eq!(n, 2);
        assert_eq!(st.l("IDS_BTN_OK"), "OK");
        assert_eq!(st.l("IDS_BTN_YES"), "Yes");
        assert!(eng.prints.borrow().iter().any(|m| m.contains("loaded 2 words")));

        // отсутствующий файл
        let eng2 = mock();
        let mut st2 = MenuStringsState::new();
        assert_eq!(st2.localize_add_to_dictionary(&eng2, "nope", "english"), 0);
        assert!(eng2.prints.borrow().iter().any(|m| m.contains("Couldn't open file")));

        // битый заголовок
        let mut eng3 = mock();
        eng3.files.insert("resource/valve_english.txt".to_string(), utf16_file("bogus {"));
        let mut st3 = MenuStringsState::new();
        assert_eq!(st3.localize_add_to_dictionary(&eng3, "valve", "english"), 0);
        assert!(eng3.prints.borrow().iter().any(|m| m.contains("invalid header, got bogus")));
    }

    #[test]
    fn load_custom_strings_full_flow() {
        let mut eng = mock();
        eng.files.insert(
            "gfx/shell/strings.lst".to_string(),
            b"132 \"Display mode custom\"\n999 \"out of range\"\n\"junk\" line\n235 \"Preset quit?\"\n".to_vec(),
        );
        eng.files.insert(
            "resource/valve_english.txt".to_string(),
            utf16_file("lang { Language \"English\" Tokens { \"IDS_BTN_OK\" \"OKfile\" } }"),
        );
        let mut st = MenuStringsState::new();
        st.load_custom_strings(&eng);
        assert_eq!(st.menu_string(132), "Display mode custom");
        // alias 235 предзаполнен strings.lst -> UI_InitAliasStrings пропускает
        assert_eq!(st.menu_string(235), "Preset quit?");
        // остальные алиасы заполнены по title
        assert_eq!(st.menu_string(196), "Quit playing Half-Life");
        // localize_init: exec + прелоад StringsList_132 в словарь
        assert_eq!(eng.cmds.borrow().as_slice(), ["exec mainui.cfg\n"]);
        assert_eq!(st.dictionary.find("StringsList_132"), Some("Display mode custom"));
        // файл valve подгружен (gamedir=valve: mainui/gameui тоже пробуются и отсутствуют,
        // valve грузится дважды — последний безусловный вызов; значения те же)
        assert_eq!(st.l("IDS_BTN_OK"), "OKfile");
        // free: словарь пуст, таблица цела
        st.free_custom_strings();
        assert!(st.dictionary.is_empty());
        assert_eq!(st.menu_string(132), "Display mode custom");
    }

    #[test]
    fn localize_init_language_fallback_and_gamedir_skips() {
        let mut eng = mock();
        eng.gamefolder = "mainui".to_string(); // ui_language пуст -> english
        // mainui пропускается первым if, но грузится последним безусловным вызовом
        eng.files.insert(
            "resource/mainui_english.txt".to_string(),
            utf16_file("lang { Language \"English\" Tokens { \"K\" \"V\" } }"),
        );
        let mut st = MenuStringsState::new();
        st.localize_init(&eng);
        assert_eq!(st.l("K"), "V");
        // запрошены отсутствующие gameui/valve (по одному разу каждый)
        let loaded_msgs = eng.prints.borrow().iter().filter(|m| m.contains("Couldn't open")).count();
        assert_eq!(loaded_msgs, 2);
    }

    #[test]
    fn cp1251_mode_localize_cyrillic() {
        let mut eng = mock();
        eng.files.insert(
            "resource/valve_english.txt".to_string(),
            utf16_file("lang { Language \"English\" Tokens { \"GREET\" \"Привет\" } }"),
        );
        let mut st = MenuStringsState::new();
        st.disable_fwgs_extensions = true;
        assert_eq!(st.localize_add_to_dictionary(&eng, "valve", "english"), 1);
        assert_eq!(st.l("GREET"), "Привет");
    }
}
