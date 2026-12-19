# ИНВЕНТАРЬ ПОРТА FWGS Xash3D (C/C++) -> Rust

Источник: `/home/heratxd/dev/xash3drust/xash3d` (только чтение; этот файл — единственный выход). Метод: python `os.walk` без `.git`, строки = `sum(1 for _ in file)`, `#include "..."` — regex по тексту файла. Включены только `.c/.cpp/.h/.hpp`; `.inc/.S/.js/.rc` — вне таблицы (см. Риски).

**Всего: 460 файлов, 235756 строк. Строк в таблице ниже: 460 (проверка: rows == files).**

## 1. Итоги по верхним каталогам

| top dir | files | lines |
|---|---:|---:|
| engine | 205 | 154640 |
| mainui | 144 | 45477 |
| loader | 51 | 25538 |
| common | 41 | 4153 |
| vgui_support | 9 | 3353 |
| ports | 3 | 1951 |
| pm_shared | 6 | 382 |
| game_launch | 1 | 262 |
| scripts (C/C++ нет) | 0 | 0 |
| contrib (C/C++ нет) | 0 | 0 |
| **ИТОГО** | **460** | **235756** |

`scripts/` и `contrib/` (mittorn) содержат только sh/bat/Makefile/README — C/C++ файлов нет, в таблицу не попадают. `cmake/` — тоже 0 C/C++ файлов. `ports/` — только `ports/msvc6/{dbghelp,psapi,stdint}.h` (вендорные MSVC-заголовки).

**Правило маппинга в Rust (2 строки):** `xash3d/<path>/<stem>.{c,cpp,h,hpp}` -> `xash3d-rs/src/<path>/<snake_stem>.rs` (зеркало дерева, без исключений). Пара `.c+.h`/`.cpp+.h` с одним stem в одном каталоге -> один `.rs` (merge), поэтому у пар target совпадает.

**Волны:** 0 — leaf: `pm_shared/*.h`, `mathlib/crclib/random/net_buffer/matrixlib/crtlib(+inline,sse/neon_mathfun)`, `common/{const,mathlib,wrect,xash3d_types,defaults,kbutton,netadr}.h`, `anorms.h/anorm_dots.h`; 1 — протокол/pm: остальные `common/*.h`, `eiface/progdefs/cdll_*/customentity`, `protocol/net_encode/net_huff/infostring/netchan/pm_{local,surface,trace}`, `sv_pmove/cl_pmove`; 2 — всё прочее в `engine/common|server|client` + `engine/*.h`; 3 — `mainui/loader/vgui_support/ports/game_launch`, `engine/platform/*`, `engine/client/{gl_*,s_*,vgui/,cl_video,cl_mobile,touch,joyinput,input_evdevkey}`, `engine/common/{imagelib,soundlib,stb}/` (медиа/вендор).
**Сложность:** 1 = <300 строк (leaf/small); 2 = 300–1199; 3 = ≥1200 либо core/platform (`loader/,engine/platform/,gl_*,common.h/client.h/server.h/filesystem.*` и т.п.). Вендор (`stb_*,libmpg,imagelib`) форсится в 2 — заменяется крейтом, а не транслитерируется.
**Батчи (parallel-safe): 1 батч = ровно 1 целевой Rust-модуль = 1 stem-единица (пара `.c+.h` — один батч/один модуль).** Никакой батч не содержит 2 модуля, никакие два батча не делят один модуль (проверено assert-ом в генераторе). Потолок ~800 строк — следствие, а не наоборот: модуль >800 строк идёт одиночным батчом (таких: 89, макс. `W3-B097` = 6667 строк) — дробить его можно только вручную внутри модуля, не между батчами. Всего батчей: 385 (= число stem-единиц).

## 2. Таблица файлов (460 строк)

| # | C path | lines | target Rust module | depends-on (top #include "...") | diff | wave | batch |
|---:|---|---:|---|---|---:|---:|---|
| 1 | common/const.h | 783 | xash3d-rs/src/common/const.rs | `xash3d_types.h` | 2 | 0 | W0-B001 |
| 2 | common/defaults.h | 165 | xash3d-rs/src/common/defaults.rs | `backends.h` | 1 | 0 | W0-B002 |
| 3 | common/kbutton.h | 18 | xash3d-rs/src/common/kbutton.rs | — | 1 | 0 | W0-B003 |
| 4 | common/mathlib.h | 95 | xash3d-rs/src/common/mathlib.rs | — | 1 | 0 | W0-B004 |
| 5 | common/netadr.h | 37 | xash3d-rs/src/common/netadr.rs | — | 1 | 0 | W0-B005 |
| 6 | common/wrect.h | 29 | xash3d-rs/src/common/wrect.rs | — | 1 | 0 | W0-B006 |
| 7 | common/xash3d_types.h | 33 | xash3d-rs/src/common/xash3d_types.rs | — | 1 | 0 | W0-B007 |
| 8 | engine/anorms.h | 177 | xash3d-rs/src/engine/anorms.rs | — | 1 | 0 | W0-B008 |
| 9 | engine/client/anorm_dots.h | 35 | xash3d-rs/src/engine/client/anorm_dots.rs | — | 1 | 0 | W0-B009 |
| 10 | engine/common/crclib.c | 608 | xash3d-rs/src/engine/common/crclib.rs | `common.h`, `bspfile.h`, `client.h` | 2 | 0 | W0-B010 |
| 11 | engine/common/crtlib.c | 546 | xash3d-rs/src/engine/common/crtlib.rs | `common.h`, `stb_sprintf.h`, `crtlib_inline.h` | 2 | 0 | W0-B011 |
| 12 | engine/common/crtlib.h | 340 | xash3d-rs/src/engine/common/crtlib.rs | `cvardef.h`, `crtlib_inline.h` | 2 | 0 | W0-B011 |
| 13 | engine/common/crtlib_inline.h | 1057 | xash3d-rs/src/engine/common/crtlib_inline.rs | — | 2 | 0 | W0-B012 |
| 14 | engine/common/mathlib.c | 653 | xash3d-rs/src/engine/common/mathlib.rs | `common.h`, `mathlib.h`, `sse_mathfun.h`, `neon_mathfun.h` | 2 | 0 | W0-B013 |
| 15 | engine/common/mathlib.h | 219 | xash3d-rs/src/engine/common/mathlib.rs | — | 1 | 0 | W0-B013 |
| 16 | engine/common/matrixlib.c | 811 | xash3d-rs/src/engine/common/matrixlib.rs | `common.h`, `mathlib.h` | 2 | 0 | W0-B014 |
| 17 | engine/common/neon_mathfun.h | 306 | xash3d-rs/src/engine/common/neon_mathfun.rs | — | 2 | 0 | W0-B015 |
| 18 | engine/common/net_buffer.c | 627 | xash3d-rs/src/engine/common/net_buffer.rs | `common.h`, `protocol.h`, `net_buffer.h`, `mathlib.h` | 2 | 0 | W0-B016 |
| 19 | engine/common/net_buffer.h | 124 | xash3d-rs/src/engine/common/net_buffer.rs | `engine_features.h` | 1 | 0 | W0-B016 |
| 20 | engine/common/random.c | 118 | xash3d-rs/src/engine/common/random.rs | `common.h` | 1 | 0 | W0-B017 |
| 21 | engine/common/sse_mathfun.h | 739 | xash3d-rs/src/engine/common/sse_mathfun.rs | — | 2 | 0 | W0-B018 |
| 22 | pm_shared/pm_debug.h | 23 | xash3d-rs/src/pm_shared/pm_debug.rs | — | 1 | 0 | W0-B019 |
| 23 | pm_shared/pm_defs.h | 221 | xash3d-rs/src/pm_shared/pm_defs.rs | `pm_info.h`, `pmtrace.h`, `usercmd.h` | 1 | 0 | W0-B020 |
| 24 | pm_shared/pm_info.h | 20 | xash3d-rs/src/pm_shared/pm_info.rs | — | 1 | 0 | W0-B021 |
| 25 | pm_shared/pm_materials.h | 32 | xash3d-rs/src/pm_shared/pm_materials.rs | — | 1 | 0 | W0-B022 |
| 26 | pm_shared/pm_movevars.h | 54 | xash3d-rs/src/pm_shared/pm_movevars.rs | — | 1 | 0 | W0-B023 |
| 27 | pm_shared/pm_shared.h | 32 | xash3d-rs/src/pm_shared/pm_shared.rs | — | 1 | 0 | W0-B024 |
| 28 | common/backends.h | 47 | xash3d-rs/src/common/backends.rs | — | 1 | 1 | W1-B001 |
| 29 | common/beamdef.h | 59 | xash3d-rs/src/common/beamdef.rs | — | 1 | 1 | W1-B002 |
| 30 | common/bspfile.h | 247 | xash3d-rs/src/common/bspfile.rs | — | 1 | 1 | W1-B003 |
| 31 | common/cl_entity.h | 105 | xash3d-rs/src/common/cl_entity.rs | `entity_state.h`, `event_args.h` | 1 | 1 | W1-B004 |
| 32 | common/com_model.h | 412 | xash3d-rs/src/common/com_model.rs | `bspfile.h`, `custom.h` | 2 | 1 | W1-B005 |
| 33 | common/con_nprint.h | 25 | xash3d-rs/src/common/con_nprint.rs | — | 1 | 1 | W1-B006 |
| 34 | common/cvardef.h | 38 | xash3d-rs/src/common/cvardef.rs | — | 1 | 1 | W1-B007 |
| 35 | common/demo_api.h | 27 | xash3d-rs/src/common/demo_api.rs | — | 1 | 1 | W1-B008 |
| 36 | common/dlight.h | 31 | xash3d-rs/src/common/dlight.rs | — | 1 | 1 | W1-B009 |
| 37 | common/engine_features.h | 30 | xash3d-rs/src/common/engine_features.rs | — | 1 | 1 | W1-B010 |
| 38 | common/entity_state.h | 186 | xash3d-rs/src/common/entity_state.rs | `pm_info.h`, `weaponinfo.h` | 1 | 1 | W1-B011 |
| 39 | common/entity_types.h | 25 | xash3d-rs/src/common/entity_types.rs | — | 1 | 1 | W1-B012 |
| 40 | common/event_api.h | 54 | xash3d-rs/src/common/event_api.rs | — | 1 | 1 | W1-B013 |
| 41 | common/event_args.h | 47 | xash3d-rs/src/common/event_args.rs | — | 1 | 1 | W1-B014 |
| 42 | common/event_flags.h | 45 | xash3d-rs/src/common/event_flags.rs | — | 1 | 1 | W1-B015 |
| 43 | common/gameinfo.h | 49 | xash3d-rs/src/common/gameinfo.rs | — | 1 | 1 | W1-B016 |
| 44 | common/hltv.h | 64 | xash3d-rs/src/common/hltv.rs | — | 1 | 1 | W1-B017 |
| 45 | common/ivoicetweak.h | 40 | xash3d-rs/src/common/ivoicetweak.rs | — | 1 | 1 | W1-B018 |
| 46 | common/lightstyle.h | 29 | xash3d-rs/src/common/lightstyle.rs | — | 1 | 1 | W1-B019 |
| 47 | common/net_api.h | 98 | xash3d-rs/src/common/net_api.rs | `netadr.h` | 1 | 1 | W1-B020 |
| 48 | common/particledef.h | 54 | xash3d-rs/src/common/particledef.rs | — | 1 | 1 | W1-B021 |
| 49 | common/pmtrace.h | 41 | xash3d-rs/src/common/pmtrace.rs | — | 1 | 1 | W1-B022 |
| 50 | common/port.h | 198 | xash3d-rs/src/common/port.rs | `TargetConditionals.h` | 1 | 1 | W1-B023 |
| 51 | common/qfont.h | 38 | xash3d-rs/src/common/qfont.rs | — | 1 | 1 | W1-B024 |
| 52 | common/r_efx.h | 195 | xash3d-rs/src/common/r_efx.rs | `particledef.h`, `beamdef.h`, `dlight.h`, `cl_entity.h` | 1 | 1 | W1-B025 |
| 53 | common/r_studioint.h | 154 | xash3d-rs/src/common/r_studioint.rs | — | 1 | 1 | W1-B026 |
| 54 | common/ref_params.h | 90 | xash3d-rs/src/common/ref_params.rs | — | 1 | 1 | W1-B027 |
| 55 | common/render_api.h | 262 | xash3d-rs/src/common/render_api.rs | `lightstyle.h`, `dlight.h` | 1 | 1 | W1-B028 |
| 56 | common/screenfade.h | 29 | xash3d-rs/src/common/screenfade.rs | — | 1 | 1 | W1-B029 |
| 57 | common/studio_event.h | 27 | xash3d-rs/src/common/studio_event.rs | — | 1 | 1 | W1-B030 |
| 58 | common/triangleapi.h | 62 | xash3d-rs/src/common/triangleapi.rs | — | 1 | 1 | W1-B031 |
| 59 | common/usercmd.h | 39 | xash3d-rs/src/common/usercmd.rs | — | 1 | 1 | W1-B032 |
| 60 | common/wadfile.h | 96 | xash3d-rs/src/common/wadfile.rs | — | 1 | 1 | W1-B033 |
| 61 | common/weaponinfo.h | 50 | xash3d-rs/src/common/weaponinfo.rs | — | 1 | 1 | W1-B034 |
| 62 | engine/cdll_exp.h | 77 | xash3d-rs/src/engine/cdll_exp.rs | — | 1 | 1 | W1-B035 |
| 63 | engine/cdll_int.h | 312 | xash3d-rs/src/engine/cdll_int.rs | `const.h`, `wrect.h` | 2 | 1 | W1-B036 |
| 64 | engine/client/cl_pmove.c | 1382 | xash3d-rs/src/engine/client/cl_pmove.rs | `common.h`, `client.h`, `const.h`, `cl_tent.h`, `pm_local.h` | 3 | 1 | W1-B040 |
| 65 | engine/common/infostring.c | 424 | xash3d-rs/src/engine/common/infostring.rs | `common.h` | 2 | 1 | W1-B041 |
| 66 | engine/common/net_encode.c | 2016 | xash3d-rs/src/engine/common/net_encode.rs | `common.h`, `netchan.h`, `mathlib.h`, `net_encode.h`, `event_api.h` | 3 | 1 | W1-B042 |
| 67 | engine/common/net_encode.h | 124 | xash3d-rs/src/engine/common/net_encode.rs | — | 1 | 1 | W1-B042 |
| 68 | engine/common/net_huff.c | 707 | xash3d-rs/src/engine/common/net_huff.rs | `common.h`, `netchan.h` | 2 | 1 | W1-B043 |
| 69 | engine/common/netchan.h | 276 | xash3d-rs/src/engine/common/netchan.rs | `net_buffer.h` | 1 | 1 | W1-B044 |
| 70 | engine/common/pm_local.h | 40 | xash3d-rs/src/engine/common/pm_local.rs | `pm_defs.h` | 1 | 1 | W1-B045 |
| 71 | engine/common/pm_surface.c | 175 | xash3d-rs/src/engine/common/pm_surface.rs | `common.h`, `mathlib.h`, `pm_local.h` | 1 | 1 | W1-B046 |
| 72 | engine/common/pm_trace.c | 647 | xash3d-rs/src/engine/common/pm_trace.rs | `common.h`, `mathlib.h`, `mod_local.h`, `pm_local.h`, `pm_movevars.h` | 2 | 1 | W1-B047 |
| 73 | engine/common/protocol.h | 153 | xash3d-rs/src/engine/common/protocol.rs | — | 1 | 1 | W1-B048 |
| 74 | engine/customentity.h | 39 | xash3d-rs/src/engine/customentity.rs | — | 1 | 1 | W1-B037 |
| 75 | engine/eiface.h | 503 | xash3d-rs/src/engine/eiface.rs | `custom.h`, `cvardef.h` | 2 | 1 | W1-B038 |
| 76 | engine/progdefs.h | 218 | xash3d-rs/src/engine/progdefs.rs | — | 1 | 1 | W1-B039 |
| 77 | engine/server/sv_pmove.c | 1251 | xash3d-rs/src/engine/server/sv_pmove.rs | `common.h`, `server.h`, `const.h`, `pm_local.h`, `event_flags.h` | 3 | 1 | W1-B049 |
| 78 | engine/Sequence.h | 205 | xash3d-rs/src/engine/sequence.rs | — | 1 | 2 | W2-B008 |
| 79 | engine/client/cl_cmds.c | 522 | xash3d-rs/src/engine/client/cl_cmds.rs | `common.h`, `client.h`, `gl_local.h` | 2 | 2 | W2-B014 |
| 80 | engine/client/cl_demo.c | 1249 | xash3d-rs/src/engine/client/cl_demo.rs | `common.h`, `client.h`, `net_encode.h` | 3 | 2 | W2-B015 |
| 81 | engine/client/cl_events.c | 513 | xash3d-rs/src/engine/client/cl_events.rs | `common.h`, `client.h`, `event_flags.h`, `net_encode.h` | 2 | 2 | W2-B016 |
| 82 | engine/client/cl_frame.c | 1377 | xash3d-rs/src/engine/client/cl_frame.rs | `common.h`, `client.h`, `net_encode.h`, `entity_types.h`, `gl_local.h` | 3 | 2 | W2-B017 |
| 83 | engine/client/cl_game.c | 4128 | xash3d-rs/src/engine/client/cl_game.rs | `common.h`, `client.h`, `const.h`, `triangleapi.h`, `r_efx.h` | 3 | 2 | W2-B018 |
| 84 | engine/client/cl_main.c | 2419 | xash3d-rs/src/engine/client/cl_main.rs | `common.h`, `client.h`, `net_encode.h`, `cl_tent.h`, `gl_local.h` | 3 | 2 | W2-B019 |
| 85 | engine/client/cl_menu.c | 1154 | xash3d-rs/src/engine/client/cl_menu.rs | `common.h`, `client.h`, `const.h`, `gl_local.h`, `library.h` | 2 | 2 | W2-B020 |
| 86 | engine/client/cl_netgraph.c | 671 | xash3d-rs/src/engine/client/cl_netgraph.rs | `common.h`, `client.h`, `gl_local.h` | 2 | 2 | W2-B021 |
| 87 | engine/client/cl_parse.c | 1840 | xash3d-rs/src/engine/client/cl_parse.rs | `common.h`, `client.h`, `net_encode.h`, `particledef.h`, `gl_local.h` | 3 | 2 | W2-B022 |
| 88 | engine/client/cl_remap.c | 361 | xash3d-rs/src/engine/client/cl_remap.rs | `common.h`, `client.h`, `gl_local.h`, `studio.h` | 2 | 2 | W2-B023 |
| 89 | engine/client/cl_scrn.c | 746 | xash3d-rs/src/engine/client/cl_scrn.rs | `common.h`, `client.h`, `gl_local.h`, `vgui_draw.h`, `qfont.h` | 2 | 2 | W2-B024 |
| 90 | engine/client/cl_tent.c | 2771 | xash3d-rs/src/engine/client/cl_tent.rs | `common.h`, `client.h`, `r_efx.h`, `entity_types.h`, `triangleapi.h` | 3 | 2 | W2-B025 |
| 91 | engine/client/cl_tent.h | 112 | xash3d-rs/src/engine/client/cl_tent.rs | — | 1 | 2 | W2-B025 |
| 92 | engine/client/cl_view.c | 444 | xash3d-rs/src/engine/client/cl_view.rs | `common.h`, `client.h`, `const.h`, `entity_types.h`, `gl_local.h` | 2 | 2 | W2-B026 |
| 93 | engine/client/client.h | 945 | xash3d-rs/src/engine/client/client.rs | `mathlib.h`, `cdll_int.h`, `menu_int.h`, `mobility_int.h`, `cl_entity.h` | 3 | 2 | W2-B027 |
| 94 | engine/client/console.c | 2096 | xash3d-rs/src/engine/client/console.rs | `common.h`, `client.h`, `keydefs.h`, `protocol.h`, `gl_local.h` | 3 | 2 | W2-B028 |
| 95 | engine/client/gamma.c | 64 | xash3d-rs/src/engine/client/gamma.rs | `common.h`, `gl_local.h` | 1 | 2 | W2-B029 |
| 96 | engine/client/input.c | 983 | xash3d-rs/src/engine/client/input.rs | `common.h`, `input.h`, `touch.h`, `client.h`, `vgui_draw.h` | 2 | 2 | W2-B030 |
| 97 | engine/client/input.h | 58 | xash3d-rs/src/engine/client/input.rs | `keydefs.h` | 1 | 2 | W2-B030 |
| 98 | engine/client/keys.c | 882 | xash3d-rs/src/engine/client/keys.rs | `common.h`, `input.h`, `client.h`, `joyinput.h`, `touch.h` | 2 | 2 | W2-B031 |
| 99 | engine/client/sound.h | 350 | xash3d-rs/src/engine/client/sound.rs | `mathlib.h`, `vox.h` | 3 | 2 | W2-B032 |
| 100 | engine/client/vid_common.c | 1208 | xash3d-rs/src/engine/client/vid_common.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `input.h` | 3 | 2 | W2-B033 |
| 101 | engine/client/vox.h | 51 | xash3d-rs/src/engine/client/vox.rs | `sound.h` | 1 | 2 | W2-B034 |
| 102 | engine/common/Sequence.c | 1781 | xash3d-rs/src/engine/common/sequence.rs | `common.h`, `eiface.h`, `Sequence.h` | 3 | 2 | W2-B057 |
| 103 | engine/common/avikit.c | 799 | xash3d-rs/src/engine/common/avikit.rs | `common.h`, `client.h`, `gl_local.h` | 2 | 2 | W2-B035 |
| 104 | engine/common/base_cmd.c | 190 | xash3d-rs/src/engine/common/base_cmd.rs | `common.h` | 1 | 2 | W2-B036 |
| 105 | engine/common/base_cmd.h | 57 | xash3d-rs/src/engine/common/base_cmd.rs | — | 1 | 2 | W2-B036 |
| 106 | engine/common/build.c | 165 | xash3d-rs/src/engine/common/build.rs | `common.h` | 1 | 2 | W2-B037 |
| 107 | engine/common/cfgscript.c | 361 | xash3d-rs/src/engine/common/cfgscript.rs | `common.h` | 2 | 2 | W2-B038 |
| 108 | engine/common/cmd.c | 1382 | xash3d-rs/src/engine/common/cmd.rs | `common.h`, `client.h`, `server.h` | 3 | 2 | W2-B039 |
| 109 | engine/common/common.c | 611 | xash3d-rs/src/engine/common/common.rs | `common.h`, `studio.h`, `mathlib.h`, `const.h`, `client.h` | 2 | 2 | W2-B040 |
| 110 | engine/common/common.h | 1118 | xash3d-rs/src/engine/common/common.rs | `port.h`, `backends.h`, `defaults.h`, `wrect.h`, `system.h` | 3 | 2 | W2-B040 |
| 111 | engine/common/con_utils.c | 1565 | xash3d-rs/src/engine/common/con_utils.rs | `common.h`, `client.h`, `const.h`, `bspfile.h`, `kbutton.h` | 3 | 2 | W2-B041 |
| 112 | engine/common/crashhandler.c | 403 | xash3d-rs/src/engine/common/crashhandler.rs | `common.h`, `library.h` | 2 | 2 | W2-B042 |
| 113 | engine/common/cvar.c | 1363 | xash3d-rs/src/engine/common/cvar.rs | `common.h` | 3 | 2 | W2-B043 |
| 114 | engine/common/dedicated.c | 732 | xash3d-rs/src/engine/common/dedicated.rs | `common.h`, `mathlib.h`, `gl_local.h`, `mod_local.h`, `studio.h` | 2 | 2 | W2-B044 |
| 115 | engine/common/filesystem.c | 3989 | xash3d-rs/src/engine/common/filesystem.rs | `common.h`, `wadfile.h`, `filesystem.h`, `library.h`, `mathlib.h` | 3 | 2 | W2-B045 |
| 116 | engine/common/filesystem.h | 158 | xash3d-rs/src/engine/common/filesystem.rs | `const.h`, `fs_int.h`, `custom.h` | 3 | 2 | W2-B045 |
| 117 | engine/common/host.c | 1454 | xash3d-rs/src/engine/common/host.rs | `common.h`, `netchan.h`, `server.h`, `protocol.h`, `mod_local.h` | 3 | 2 | W2-B046 |
| 118 | engine/common/hpak.c | 898 | xash3d-rs/src/engine/common/hpak.rs | `common.h`, `filesystem.h` | 2 | 2 | W2-B047 |
| 119 | engine/common/identification.c | 723 | xash3d-rs/src/engine/common/identification.rs | `common.h` | 2 | 2 | W2-B048 |
| 120 | engine/common/launcher.c | 104 | xash3d-rs/src/engine/common/launcher.rs | `SDL.h` | 1 | 2 | W2-B049 |
| 121 | engine/common/library.c | 1384 | xash3d-rs/src/engine/common/library.rs | `common.h`, `library.h`, `filesystem.h`, `server.h`, `dlsym-weak.h` | 3 | 2 | W2-B050 |
| 122 | engine/common/library.h | 188 | xash3d-rs/src/engine/common/library.rs | — | 3 | 2 | W2-B050 |
| 123 | engine/common/masterlist.c | 255 | xash3d-rs/src/engine/common/masterlist.rs | `common.h` | 1 | 2 | W2-B051 |
| 124 | engine/common/mod_local.h | 147 | xash3d-rs/src/engine/common/mod_local.rs | `common.h`, `bspfile.h`, `edict.h`, `eiface.h`, `com_model.h` | 3 | 2 | W2-B052 |
| 125 | engine/common/mod_studio.c | 1290 | xash3d-rs/src/engine/common/mod_studio.rs | `common.h`, `server.h`, `studio.h`, `r_studioint.h`, `library.h` | 3 | 2 | W2-B053 |
| 126 | engine/common/model.c | 3361 | xash3d-rs/src/engine/common/model.rs | `mod_local.h`, `sprite.h`, `mathlib.h`, `studio.h`, `wadfile.h` | 3 | 2 | W2-B054 |
| 127 | engine/common/net_chan.c | 1840 | xash3d-rs/src/engine/common/net_chan.rs | `common.h`, `netchan.h`, `mathlib.h`, `net_encode.h` | 3 | 2 | W2-B055 |
| 128 | engine/common/network.c | 2521 | xash3d-rs/src/engine/common/network.rs | `common.h`, `mathlib.h`, `netchan.h` | 3 | 2 | W2-B056 |
| 129 | engine/common/sys_con.c | 246 | xash3d-rs/src/engine/common/sys_con.rs | `common.h` | 1 | 2 | W2-B058 |
| 130 | engine/common/system.c | 927 | xash3d-rs/src/engine/common/system.rs | `common.h`, `mathlib.h`, `menu_int.h` | 2 | 2 | W2-B059 |
| 131 | engine/common/system.h | 144 | xash3d-rs/src/engine/common/system.rs | `port.h`, `xash3d_types.h`, `const.h` | 3 | 2 | W2-B059 |
| 132 | engine/common/titles.c | 372 | xash3d-rs/src/engine/common/titles.rs | `common.h`, `client.h` | 2 | 2 | W2-B060 |
| 133 | engine/common/world.c | 256 | xash3d-rs/src/engine/common/world.rs | `common.h`, `world.h`, `pm_defs.h`, `mod_local.h`, `mathlib.h` | 1 | 2 | W2-B061 |
| 134 | engine/common/world.h | 108 | xash3d-rs/src/engine/common/world.rs | `lightstyle.h`, `bspfile.h`, `pm_shared.h`, `event_api.h`, `event_args.h` | 3 | 2 | W2-B061 |
| 135 | engine/common/zone.c | 472 | xash3d-rs/src/engine/common/zone.rs | `common.h` | 2 | 2 | W2-B062 |
| 136 | engine/custom.h | 93 | xash3d-rs/src/engine/custom.rs | `const.h` | 1 | 2 | W2-B001 |
| 137 | engine/edict.h | 42 | xash3d-rs/src/engine/edict.rs | `progdefs.h` | 1 | 2 | W2-B002 |
| 138 | engine/fs_int.h | 141 | xash3d-rs/src/engine/fs_int.rs | — | 1 | 2 | W2-B003 |
| 139 | engine/keydefs.h | 164 | xash3d-rs/src/engine/keydefs.rs | — | 1 | 2 | W2-B004 |
| 140 | engine/menu_int.h | 204 | xash3d-rs/src/engine/menu_int.rs | `cvardef.h`, `gameinfo.h`, `wrect.h` | 1 | 2 | W2-B005 |
| 141 | engine/mobility_int.h | 90 | xash3d-rs/src/engine/mobility_int.rs | — | 1 | 2 | W2-B006 |
| 142 | engine/physint.h | 115 | xash3d-rs/src/engine/physint.rs | — | 1 | 2 | W2-B007 |
| 143 | engine/server/server.h | 718 | xash3d-rs/src/engine/server/server.rs | `mathlib.h`, `edict.h`, `eiface.h`, `physint.h`, `mod_local.h` | 3 | 2 | W2-B063 |
| 144 | engine/server/sv_client.c | 3699 | xash3d-rs/src/engine/server/sv_client.rs | `common.h`, `const.h`, `server.h`, `net_encode.h`, `net_api.h` | 3 | 2 | W2-B064 |
| 145 | engine/server/sv_cmds.c | 1413 | xash3d-rs/src/engine/server/sv_cmds.rs | `common.h`, `server.h` | 3 | 2 | W2-B065 |
| 146 | engine/server/sv_custom.c | 368 | xash3d-rs/src/engine/server/sv_custom.rs | `common.h`, `server.h` | 2 | 2 | W2-B066 |
| 147 | engine/server/sv_filter.c | 456 | xash3d-rs/src/engine/server/sv_filter.rs | `common.h`, `server.h` | 2 | 2 | W2-B067 |
| 148 | engine/server/sv_frame.c | 913 | xash3d-rs/src/engine/server/sv_frame.rs | `common.h`, `server.h`, `const.h`, `net_encode.h` | 2 | 2 | W2-B068 |
| 149 | engine/server/sv_game.c | 5331 | xash3d-rs/src/engine/server/sv_game.rs | `common.h`, `server.h`, `net_encode.h`, `event_flags.h`, `library.h` | 3 | 2 | W2-B069 |
| 150 | engine/server/sv_init.c | 814 | xash3d-rs/src/engine/server/sv_init.rs | `common.h`, `server.h`, `library.h`, `Sequence.h`, `net_encode.h` | 2 | 2 | W2-B070 |
| 151 | engine/server/sv_log.c | 231 | xash3d-rs/src/engine/server/sv_log.rs | `common.h`, `server.h`, `net_encode.h`, `errno.h` | 1 | 2 | W2-B071 |
| 152 | engine/server/sv_main.c | 1128 | xash3d-rs/src/engine/server/sv_main.rs | `common.h`, `server.h`, `net_encode.h`, `errno.h`, `Sequence.h` | 2 | 2 | W2-B072 |
| 153 | engine/server/sv_move.c | 564 | xash3d-rs/src/engine/server/sv_move.rs | `common.h`, `mathlib.h`, `server.h`, `const.h`, `pm_defs.h` | 2 | 2 | W2-B073 |
| 154 | engine/server/sv_phys.c | 1994 | xash3d-rs/src/engine/server/sv_phys.rs | `common.h`, `server.h`, `const.h`, `library.h`, `triangleapi.h` | 3 | 2 | W2-B074 |
| 155 | engine/server/sv_save.c | 2484 | xash3d-rs/src/engine/server/sv_save.rs | `common.h`, `server.h`, `library.h`, `const.h`, `render_api.h` | 3 | 2 | W2-B075 |
| 156 | engine/server/sv_world.c | 1735 | xash3d-rs/src/engine/server/sv_world.rs | `common.h`, `server.h`, `const.h`, `pm_local.h`, `studio.h` | 3 | 2 | W2-B076 |
| 157 | engine/shake.h | 51 | xash3d-rs/src/engine/shake.rs | — | 1 | 2 | W2-B009 |
| 158 | engine/sprite.h | 102 | xash3d-rs/src/engine/sprite.rs | — | 1 | 2 | W2-B010 |
| 159 | engine/studio.h | 370 | xash3d-rs/src/engine/studio.rs | `studio_event.h` | 2 | 2 | W2-B011 |
| 160 | engine/vgui_api.h | 215 | xash3d-rs/src/engine/vgui_api.rs | `xash3d_types.h` | 1 | 2 | W2-B012 |
| 161 | engine/warpsin.h | 53 | xash3d-rs/src/engine/warpsin.rs | — | 1 | 2 | W2-B013 |
| 162 | engine/client/cl_mobile.c | 151 | xash3d-rs/src/engine/client/cl_mobile.rs | `common.h`, `client.h`, `mobility_int.h`, `library.h`, `gl_local.h` | 1 | 3 | W3-B001 |
| 163 | engine/client/cl_video.c | 323 | xash3d-rs/src/engine/client/cl_video.rs | `common.h`, `client.h`, `gl_local.h` | 2 | 3 | W3-B002 |
| 164 | engine/client/gl_backend.c | 773 | xash3d-rs/src/engine/client/gl_backend.rs | `common.h`, `client.h`, `gl_local.h`, `mathlib.h` | 3 | 3 | W3-B003 |
| 165 | engine/client/gl_beams.c | 2228 | xash3d-rs/src/engine/client/gl_beams.rs | `common.h`, `client.h`, `r_efx.h`, `event_flags.h`, `entity_types.h` | 3 | 3 | W3-B004 |
| 166 | engine/client/gl_cull.c | 228 | xash3d-rs/src/engine/client/gl_cull.rs | `common.h`, `client.h`, `gl_local.h`, `entity_types.h` | 3 | 3 | W3-B005 |
| 167 | engine/client/gl_decals.c | 1296 | xash3d-rs/src/engine/client/gl_decals.rs | `common.h`, `client.h`, `gl_local.h`, `cl_tent.h` | 3 | 3 | W3-B006 |
| 168 | engine/client/gl_draw.c | 283 | xash3d-rs/src/engine/client/gl_draw.rs | `common.h`, `client.h`, `gl_local.h` | 3 | 3 | W3-B007 |
| 169 | engine/client/gl_dynamic.h | 446 | xash3d-rs/src/engine/client/gl_dynamic.rs | — | 3 | 3 | W3-B008 |
| 170 | engine/client/gl_export.h | 781 | xash3d-rs/src/engine/client/gl_export.rs | `gl_static.h`, `gl_dynamic.h` | 3 | 3 | W3-B009 |
| 171 | engine/client/gl_image.c | 4623 | xash3d-rs/src/engine/client/gl_image.rs | `common.h`, `client.h`, `gl_local.h`, `studio.h` | 3 | 3 | W3-B010 |
| 172 | engine/client/gl_local.h | 724 | xash3d-rs/src/engine/client/gl_local.rs | `gl_export.h`, `com_model.h`, `cl_entity.h`, `ref_params.h`, `render_api.h` | 3 | 3 | W3-B011 |
| 173 | engine/client/gl_mirror.c | 657 | xash3d-rs/src/engine/client/gl_mirror.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `mathlib.h` | 3 | 3 | W3-B012 |
| 174 | engine/client/gl_refrag.c | 227 | xash3d-rs/src/engine/client/gl_refrag.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `entity_types.h` | 3 | 3 | W3-B013 |
| 175 | engine/client/gl_rlight.c | 553 | xash3d-rs/src/engine/client/gl_rlight.rs | `common.h`, `client.h`, `mathlib.h`, `gl_local.h`, `pm_local.h` | 3 | 3 | W3-B014 |
| 176 | engine/client/gl_rmain.c | 1733 | xash3d-rs/src/engine/client/gl_rmain.rs | `common.h`, `client.h`, `gl_local.h`, `mathlib.h`, `library.h` | 3 | 3 | W3-B015 |
| 177 | engine/client/gl_rmath.c | 326 | xash3d-rs/src/engine/client/gl_rmath.rs | `common.h`, `gl_local.h`, `mathlib.h`, `client.h` | 3 | 3 | W3-B016 |
| 178 | engine/client/gl_rmisc.c | 486 | xash3d-rs/src/engine/client/gl_rmisc.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h` | 3 | 3 | W3-B017 |
| 179 | engine/client/gl_rpart.c | 1789 | xash3d-rs/src/engine/client/gl_rpart.rs | `common.h`, `client.h`, `gl_local.h`, `r_efx.h`, `event_flags.h` | 3 | 3 | W3-B018 |
| 180 | engine/client/gl_rstrobe.c | 855 | xash3d-rs/src/engine/client/gl_rstrobe.rs | `common.h`, `client.h`, `gl_local.h` | 3 | 3 | W3-B019 |
| 181 | engine/client/gl_rsurf.c | 4011 | xash3d-rs/src/engine/client/gl_rsurf.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `mathlib.h` | 3 | 3 | W3-B020 |
| 182 | engine/client/gl_sprite.c | 1134 | xash3d-rs/src/engine/client/gl_sprite.rs | `common.h`, `client.h`, `gl_local.h`, `pm_local.h`, `sprite.h` | 3 | 3 | W3-B021 |
| 183 | engine/client/gl_static.h | 872 | xash3d-rs/src/engine/client/gl_static.rs | — | 3 | 3 | W3-B022 |
| 184 | engine/client/gl_studio.c | 4149 | xash3d-rs/src/engine/client/gl_studio.rs | `common.h`, `client.h`, `mathlib.h`, `const.h`, `r_studioint.h` | 3 | 3 | W3-B023 |
| 185 | engine/client/gl_vidnt.h | 45 | xash3d-rs/src/engine/client/gl_vidnt.rs | — | 3 | 3 | W3-B024 |
| 186 | engine/client/gl_warp.c | 740 | xash3d-rs/src/engine/client/gl_warp.rs | `common.h`, `client.h`, `gl_local.h`, `com_model.h`, `wadfile.h` | 3 | 3 | W3-B025 |
| 187 | engine/client/input_evdevkey.c | 444 | xash3d-rs/src/engine/client/input_evdevkey.rs | `keydefs.h` | 2 | 3 | W3-B026 |
| 188 | engine/client/joyinput.c | 473 | xash3d-rs/src/engine/client/joyinput.rs | `common.h`, `input.h`, `keydefs.h`, `joyinput.h`, `client.h` | 2 | 3 | W3-B027 |
| 189 | engine/client/joyinput.h | 43 | xash3d-rs/src/engine/client/joyinput.rs | — | 1 | 3 | W3-B027 |
| 190 | engine/client/s_dsp.c | 947 | xash3d-rs/src/engine/client/s_dsp.rs | `common.h`, `client.h`, `sound.h` | 2 | 3 | W3-B028 |
| 191 | engine/client/s_load.c | 402 | xash3d-rs/src/engine/client/s_load.rs | `common.h`, `sound.h` | 2 | 3 | W3-B029 |
| 192 | engine/client/s_main.c | 1890 | xash3d-rs/src/engine/client/s_main.rs | `common.h`, `sound.h`, `client.h`, `con_nprint.h`, `ref_params.h` | 3 | 3 | W3-B030 |
| 193 | engine/client/s_mix.c | 1078 | xash3d-rs/src/engine/client/s_mix.rs | `common.h`, `sound.h`, `client.h` | 2 | 3 | W3-B031 |
| 194 | engine/client/s_mouth.c | 155 | xash3d-rs/src/engine/client/s_mouth.rs | `common.h`, `sound.h`, `client.h`, `const.h` | 1 | 3 | W3-B032 |
| 195 | engine/client/s_stream.c | 409 | xash3d-rs/src/engine/client/s_stream.rs | `common.h`, `sound.h`, `client.h` | 2 | 3 | W3-B033 |
| 196 | engine/client/s_stub.c | 158 | xash3d-rs/src/engine/client/s_stub.rs | `common.h`, `sound.h` | 1 | 3 | W3-B034 |
| 197 | engine/client/s_utils.c | 327 | xash3d-rs/src/engine/client/s_utils.rs | `common.h`, `sound.h` | 2 | 3 | W3-B035 |
| 198 | engine/client/s_vox.c | 706 | xash3d-rs/src/engine/client/s_vox.rs | `common.h`, `sound.h`, `const.h`, `Sequence.h` | 2 | 3 | W3-B036 |
| 199 | engine/client/touch.c | 1877 | xash3d-rs/src/engine/client/touch.rs | `common.h`, `gl_local.h`, `input.h`, `client.h`, `touch.h` | 3 | 3 | W3-B037 |
| 200 | engine/client/touch.h | 47 | xash3d-rs/src/engine/client/touch.rs | — | 1 | 3 | W3-B037 |
| 201 | engine/client/vgui/vgui_draw.c | 777 | xash3d-rs/src/engine/client/vgui/vgui_draw.rs | `common.h`, `client.h`, `gl_local.h`, `vgui_draw.h`, `vgui_api.h` | 2 | 3 | W3-B038 |
| 202 | engine/client/vgui/vgui_draw.h | 41 | xash3d-rs/src/engine/client/vgui/vgui_draw.rs | `port.h` | 1 | 3 | W3-B038 |
| 203 | engine/common/imagelib/imagelib.h | 328 | xash3d-rs/src/engine/common/imagelib/imagelib.rs | `common.h` | 2 | 3 | W3-B039 |
| 204 | engine/common/imagelib/img_bmp.c | 483 | xash3d-rs/src/engine/common/imagelib/img_bmp.rs | `imagelib.h` | 2 | 3 | W3-B040 |
| 205 | engine/common/imagelib/img_dds.c | 324 | xash3d-rs/src/engine/common/imagelib/img_dds.rs | `imagelib.h` | 2 | 3 | W3-B041 |
| 206 | engine/common/imagelib/img_main.c | 517 | xash3d-rs/src/engine/common/imagelib/img_main.rs | `imagelib.h` | 2 | 3 | W3-B042 |
| 207 | engine/common/imagelib/img_quant.c | 478 | xash3d-rs/src/engine/common/imagelib/img_quant.rs | `imagelib.h` | 2 | 3 | W3-B043 |
| 208 | engine/common/imagelib/img_tga.c | 312 | xash3d-rs/src/engine/common/imagelib/img_tga.rs | `imagelib.h` | 2 | 3 | W3-B044 |
| 209 | engine/common/imagelib/img_utils.c | 1651 | xash3d-rs/src/engine/common/imagelib/img_utils.rs | `imagelib.h`, `mathlib.h`, `mod_local.h`, `gl_export.h` | 2 | 3 | W3-B045 |
| 210 | engine/common/imagelib/img_wad.c | 498 | xash3d-rs/src/engine/common/imagelib/img_wad.rs | `imagelib.h`, `mathlib.h`, `wadfile.h`, `studio.h`, `sprite.h` | 2 | 3 | W3-B046 |
| 211 | engine/common/soundlib/libmpg/dct36.c | 321 | xash3d-rs/src/engine/common/soundlib/libmpg/dct36.rs | `mpg123.h` | 2 | 3 | W3-B052 |
| 212 | engine/common/soundlib/libmpg/dct64.c | 175 | xash3d-rs/src/engine/common/soundlib/libmpg/dct64.rs | `mpg123.h` | 2 | 3 | W3-B053 |
| 213 | engine/common/soundlib/libmpg/fmt123.h | 44 | xash3d-rs/src/engine/common/soundlib/libmpg/fmt123.rs | — | 2 | 3 | W3-B054 |
| 214 | engine/common/soundlib/libmpg/format.c | 435 | xash3d-rs/src/engine/common/soundlib/libmpg/format.rs | `mpg123.h` | 2 | 3 | W3-B055 |
| 215 | engine/common/soundlib/libmpg/frame.c | 750 | xash3d-rs/src/engine/common/soundlib/libmpg/frame.rs | `mpg123.h` | 2 | 3 | W3-B056 |
| 216 | engine/common/soundlib/libmpg/frame.h | 90 | xash3d-rs/src/engine/common/soundlib/libmpg/frame.rs | — | 2 | 3 | W3-B056 |
| 217 | engine/common/soundlib/libmpg/getbits.h | 76 | xash3d-rs/src/engine/common/soundlib/libmpg/getbits.rs | — | 2 | 3 | W3-B057 |
| 218 | engine/common/soundlib/libmpg/huffman.h | 337 | xash3d-rs/src/engine/common/soundlib/libmpg/huffman.rs | — | 2 | 3 | W3-B058 |
| 219 | engine/common/soundlib/libmpg/index.c | 155 | xash3d-rs/src/engine/common/soundlib/libmpg/index.rs | `mpg123.h`, `index.h` | 2 | 3 | W3-B059 |
| 220 | engine/common/soundlib/libmpg/index.h | 45 | xash3d-rs/src/engine/common/soundlib/libmpg/index.rs | — | 2 | 3 | W3-B059 |
| 221 | engine/common/soundlib/libmpg/layer3.c | 1566 | xash3d-rs/src/engine/common/soundlib/libmpg/layer3.rs | `mpg123.h`, `huffman.h`, `getbits.h` | 2 | 3 | W3-B060 |
| 222 | engine/common/soundlib/libmpg/libmpg.c | 134 | xash3d-rs/src/engine/common/soundlib/libmpg/libmpg.rs | `mpg123.h`, `libmpg.h` | 2 | 3 | W3-B061 |
| 223 | engine/common/soundlib/libmpg/libmpg.h | 55 | xash3d-rs/src/engine/common/soundlib/libmpg/libmpg.rs | — | 2 | 3 | W3-B061 |
| 224 | engine/common/soundlib/libmpg/mpeghead.h | 63 | xash3d-rs/src/engine/common/soundlib/libmpg/mpeghead.rs | — | 2 | 3 | W3-B062 |
| 225 | engine/common/soundlib/libmpg/mpg123.c | 970 | xash3d-rs/src/engine/common/soundlib/libmpg/mpg123.rs | `mpg123.h`, `sample.h` | 2 | 3 | W3-B063 |
| 226 | engine/common/soundlib/libmpg/mpg123.h | 495 | xash3d-rs/src/engine/common/soundlib/libmpg/mpg123.rs | `fmt123.h`, `synth.h`, `index.h`, `reader.h`, `frame.h` | 2 | 3 | W3-B063 |
| 227 | engine/common/soundlib/libmpg/parse.c | 1083 | xash3d-rs/src/engine/common/soundlib/libmpg/parse.rs | `mpeghead.h`, `mpg123.h`, `getbits.h` | 2 | 3 | W3-B064 |
| 228 | engine/common/soundlib/libmpg/reader.c | 895 | xash3d-rs/src/engine/common/soundlib/libmpg/reader.rs | `mpg123.h` | 2 | 3 | W3-B065 |
| 229 | engine/common/soundlib/libmpg/reader.h | 131 | xash3d-rs/src/engine/common/soundlib/libmpg/reader.rs | — | 2 | 3 | W3-B065 |
| 230 | engine/common/soundlib/libmpg/sample.h | 48 | xash3d-rs/src/engine/common/soundlib/libmpg/sample.rs | — | 2 | 3 | W3-B066 |
| 231 | engine/common/soundlib/libmpg/synth.c | 311 | xash3d-rs/src/engine/common/soundlib/libmpg/synth.rs | `mpg123.h`, `sample.h` | 2 | 3 | W3-B067 |
| 232 | engine/common/soundlib/libmpg/synth.h | 57 | xash3d-rs/src/engine/common/soundlib/libmpg/synth.rs | — | 2 | 3 | W3-B067 |
| 233 | engine/common/soundlib/libmpg/tabinit.c | 102 | xash3d-rs/src/engine/common/soundlib/libmpg/tabinit.rs | `mpg123.h` | 2 | 3 | W3-B068 |
| 234 | engine/common/soundlib/snd_main.c | 286 | xash3d-rs/src/engine/common/soundlib/snd_main.rs | `soundlib.h` | 1 | 3 | W3-B047 |
| 235 | engine/common/soundlib/snd_mp3.c | 274 | xash3d-rs/src/engine/common/soundlib/snd_mp3.rs | `soundlib.h`, `libmpg.h` | 1 | 3 | W3-B048 |
| 236 | engine/common/soundlib/snd_utils.c | 284 | xash3d-rs/src/engine/common/soundlib/snd_utils.rs | `soundlib.h` | 1 | 3 | W3-B049 |
| 237 | engine/common/soundlib/snd_wav.c | 469 | xash3d-rs/src/engine/common/soundlib/snd_wav.rs | `soundlib.h` | 2 | 3 | W3-B050 |
| 238 | engine/common/soundlib/soundlib.h | 135 | xash3d-rs/src/engine/common/soundlib/soundlib.rs | `common.h` | 1 | 3 | W3-B051 |
| 239 | engine/common/stb/stb_sprintf.h | 1218 | xash3d-rs/src/engine/common/stb/stb_sprintf.rs | — | 2 | 3 | W3-B069 |
| 240 | engine/platform/android/android-main.h | 48 | xash3d-rs/src/engine/platform/android/android_main.rs | — | 3 | 3 | W3-B070 |
| 241 | engine/platform/android/android_nosdl.c | 1131 | xash3d-rs/src/engine/platform/android/android_nosdl.rs | `common.h`, `nanogl.h`, `input.h`, `joyinput.h`, `touch.h` | 3 | 3 | W3-B071 |
| 242 | engine/platform/android/dlsym-weak.cpp | 94 | xash3d-rs/src/engine/platform/android/dlsym_weak.rs | `linker.h` | 3 | 3 | W3-B072 |
| 243 | engine/platform/android/dlsym-weak.h | 21 | xash3d-rs/src/engine/platform/android/dlsym_weak.rs | — | 3 | 3 | W3-B072 |
| 244 | engine/platform/android/linker.h | 202 | xash3d-rs/src/engine/platform/android/linker.rs | — | 3 | 3 | W3-B073 |
| 245 | engine/platform/android/snd_opensles.c | 309 | xash3d-rs/src/engine/platform/android/snd_opensles.rs | `common.h`, `pthread.h`, `sound.h` | 3 | 3 | W3-B074 |
| 246 | engine/platform/android/vid_android.c | 390 | xash3d-rs/src/engine/platform/android/vid_android.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `input.h` | 3 | 3 | W3-B075 |
| 247 | engine/platform/sdl/events.c | 685 | xash3d-rs/src/engine/platform/sdl/events.rs | `common.h`, `keydefs.h`, `input.h`, `client.h`, `vgui_draw.h` | 3 | 3 | W3-B076 |
| 248 | engine/platform/sdl/events.h | 27 | xash3d-rs/src/engine/platform/sdl/events.rs | — | 3 | 3 | W3-B076 |
| 249 | engine/platform/sdl/gl_sdl.c | 1005 | xash3d-rs/src/engine/platform/sdl/gl_sdl.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `gl_vidnt.h` | 3 | 3 | W3-B077 |
| 250 | engine/platform/sdl/snd_sdl.c | 262 | xash3d-rs/src/engine/platform/sdl/snd_sdl.rs | `common.h`, `sound.h` | 3 | 3 | W3-B078 |
| 251 | engine/platform/sdl/vid_sdl.c | 512 | xash3d-rs/src/engine/platform/sdl/vid_sdl.rs | `common.h`, `client.h`, `gl_local.h`, `mod_local.h`, `input.h` | 3 | 3 | W3-B079 |
| 252 | engine/platform/win32/con_win.c | 447 | xash3d-rs/src/engine/platform/win32/con_win.rs | `common.h` | 3 | 3 | W3-B080 |
| 253 | game_launch/xash.c | 262 | xash3d-rs/src/game_launch/xash.rs | `windows.h` | 1 | 3 | W3-B081 |
| 254 | loader/com.h | 81 | xash3d-rs/src/loader/com.rs | `config.h` | 3 | 3 | W3-B082 |
| 255 | loader/config.h | 2 | xash3d-rs/src/loader/config.rs | — | 3 | 3 | W3-B083 |
| 256 | loader/debug.h | 12 | xash3d-rs/src/loader/debug.rs | — | 3 | 3 | W3-B084 |
| 257 | loader/elfdll.c | 292 | xash3d-rs/src/loader/elfdll.rs | `config.h`, `windef.h`, `module.h`, `heap.h`, `elfdll.h` | 3 | 3 | W3-B085 |
| 258 | loader/ext.c | 593 | xash3d-rs/src/loader/ext.rs | `config.h`, `mmap.h`, `mmap_anon.h`, `windef.h`, `winbase.h` | 3 | 3 | W3-B086 |
| 259 | loader/ext.h | 19 | xash3d-rs/src/loader/ext.rs | `windef.h` | 3 | 3 | W3-B086 |
| 260 | loader/glvars.h | 1126 | xash3d-rs/src/loader/glvars.rs | — | 3 | 3 | W3-B087 |
| 261 | loader/ldt_keeper.c | 290 | xash3d-rs/src/loader/ldt_keeper.rs | `config.h`, `ldt_keeper.h`, `mmap.h`, `mmap_anon.h`, `mp_msg.h` | 3 | 3 | W3-B088 |
| 262 | loader/ldt_keeper.h | 15 | xash3d-rs/src/loader/ldt_keeper.rs | — | 3 | 3 | W3-B088 |
| 263 | loader/loader.c | 62 | xash3d-rs/src/loader/loader.rs | `module.h`, `pe_image.h`, `winbase.h`, `debug.h` | 3 | 3 | W3-B089 |
| 264 | loader/loader.h | 36 | xash3d-rs/src/loader/loader.rs | `windef.h`, `driver.h`, `mmreg.h`, `vfw.h`, `msacm.h` | 3 | 3 | W3-B089 |
| 265 | loader/mangle.h | 40 | xash3d-rs/src/loader/mangle.rs | `config.h` | 3 | 3 | W3-B090 |
| 266 | loader/mmap_anon.c | 84 | xash3d-rs/src/loader/mmap_anon.rs | `config.h`, `mmap_anon.h` | 3 | 3 | W3-B091 |
| 267 | loader/mmap_anon.h | 26 | xash3d-rs/src/loader/mmap_anon.rs | — | 3 | 3 | W3-B091 |
| 268 | loader/module.c | 685 | xash3d-rs/src/loader/module.rs | `config.h`, `debug.h`, `windef.h`, `winerror.h`, `heap.h` | 3 | 3 | W3-B092 |
| 269 | loader/pe_image.c | 1089 | xash3d-rs/src/loader/pe_image.rs | `config.h`, `debug.h`, `mmap.h`, `windef.h`, `winbase.h` | 3 | 3 | W3-B093 |
| 270 | loader/pe_resource.c | 396 | xash3d-rs/src/loader/pe_resource.rs | `config.h`, `winestring.h`, `windef.h`, `pe_image.h`, `module.h` | 3 | 3 | W3-B094 |
| 271 | loader/registry.c | 532 | xash3d-rs/src/loader/registry.rs | `config.h`, `debug.h`, `winbase.h`, `winreg.h`, `winnt.h` | 3 | 3 | W3-B095 |
| 272 | loader/registry.h | 40 | xash3d-rs/src/loader/registry.rs | `winbase.h` | 3 | 3 | W3-B095 |
| 273 | loader/resource.c | 487 | xash3d-rs/src/loader/resource.rs | `config.h`, `debug.h`, `winbase.h`, `windef.h`, `winuser.h` | 3 | 3 | W3-B096 |
| 274 | loader/win32.c | 6633 | xash3d-rs/src/loader/win32.rs | `config.h`, `mangle.h`, `glvars.h`, `winbase.h`, `winreg.h` | 3 | 3 | W3-B097 |
| 275 | loader/win32.h | 34 | xash3d-rs/src/loader/win32.rs | `windef.h`, `winbase.h`, `com.h` | 3 | 3 | W3-B097 |
| 276 | loader/wine/avifmt.h | 240 | xash3d-rs/src/loader/wine/avifmt.rs | `windef.h` | 3 | 3 | W3-B099 |
| 277 | loader/wine/basetsd.h | 152 | xash3d-rs/src/loader/wine/basetsd.rs | `config.h` | 3 | 3 | W3-B100 |
| 278 | loader/wine/debugtools.h | 71 | xash3d-rs/src/loader/wine/debugtools.rs | `config.h`, `windef.h` | 3 | 3 | W3-B101 |
| 279 | loader/wine/driver.h | 110 | xash3d-rs/src/loader/wine/driver.rs | `windef.h` | 3 | 3 | W3-B102 |
| 280 | loader/wine/elfdll.h | 13 | xash3d-rs/src/loader/wine/elfdll.rs | `module.h`, `windef.h` | 3 | 3 | W3-B103 |
| 281 | loader/wine/heap.h | 56 | xash3d-rs/src/loader/wine/heap.rs | `config.h`, `winbase.h` | 3 | 3 | W3-B104 |
| 282 | loader/wine/ldt.h | 92 | xash3d-rs/src/loader/wine/ldt.rs | `windef.h` | 3 | 3 | W3-B105 |
| 283 | loader/wine/mmreg.h | 249 | xash3d-rs/src/loader/wine/mmreg.rs | `windef.h` | 3 | 3 | W3-B106 |
| 284 | loader/wine/module.h | 150 | xash3d-rs/src/loader/wine/module.rs | `windef.h`, `pe_image.h`, `pshpack1.h`, `poppack.h` | 3 | 3 | W3-B107 |
| 285 | loader/wine/msacm.h | 935 | xash3d-rs/src/loader/wine/msacm.rs | `windef.h`, `driver.h`, `mmreg.h` | 3 | 3 | W3-B108 |
| 286 | loader/wine/msacmdrv.h | 203 | xash3d-rs/src/loader/wine/msacmdrv.rs | `windef.h`, `msacm.h` | 3 | 3 | W3-B109 |
| 287 | loader/wine/ntdef.h | 93 | xash3d-rs/src/loader/wine/ntdef.rs | `basetsd.h`, `windef.h`, `pshpack1.h`, `poppack.h` | 3 | 3 | W3-B110 |
| 288 | loader/wine/objbase.h | 22 | xash3d-rs/src/loader/wine/objbase.rs | `windef.h` | 3 | 3 | W3-B111 |
| 289 | loader/wine/pe_image.h | 83 | xash3d-rs/src/loader/wine/pe_image.rs | `winnt.h`, `winbase.h` | 3 | 3 | W3-B112 |
| 290 | loader/wine/poppack.h | 15 | xash3d-rs/src/loader/wine/poppack.rs | — | 3 | 3 | W3-B113 |
| 291 | loader/wine/pshpack1.h | 12 | xash3d-rs/src/loader/wine/pshpack1.rs | — | 3 | 3 | W3-B114 |
| 292 | loader/wine/pshpack2.h | 12 | xash3d-rs/src/loader/wine/pshpack2.rs | — | 3 | 3 | W3-B115 |
| 293 | loader/wine/pshpack4.h | 14 | xash3d-rs/src/loader/wine/pshpack4.rs | — | 3 | 3 | W3-B116 |
| 294 | loader/wine/pshpack8.h | 12 | xash3d-rs/src/loader/wine/pshpack8.rs | — | 3 | 3 | W3-B117 |
| 295 | loader/wine/vfw.h | 669 | xash3d-rs/src/loader/wine/vfw.rs | `pshpack1.h`, `windef.h` | 3 | 3 | W3-B118 |
| 296 | loader/wine/winbase.h | 1777 | xash3d-rs/src/loader/wine/winbase.rs | `basetsd.h`, `winnt.h`, `winestring.h`, `pshpack1.h`, `poppack.h` | 3 | 3 | W3-B119 |
| 297 | loader/wine/windef.h | 628 | xash3d-rs/src/loader/wine/windef.rs | `config.h`, `windef.h` | 3 | 3 | W3-B120 |
| 298 | loader/wine/windows.h | 30 | xash3d-rs/src/loader/wine/windows.rs | `windef.h`, `winbase.h`, `winuser.h`, `shell.h`, `winreg.h` | 3 | 3 | W3-B121 |
| 299 | loader/wine/winerror.h | 1658 | xash3d-rs/src/loader/wine/winerror.rs | — | 3 | 3 | W3-B122 |
| 300 | loader/wine/winestring.h | 15 | xash3d-rs/src/loader/wine/winestring.rs | `windef.h` | 3 | 3 | W3-B123 |
| 301 | loader/wine/winnt.h | 2663 | xash3d-rs/src/loader/wine/winnt.rs | `windef.h`, `pshpack1.h`, `poppack.h`, `pshpack2.h` | 3 | 3 | W3-B124 |
| 302 | loader/wine/winreg.h | 49 | xash3d-rs/src/loader/wine/winreg.rs | `winbase.h`, `winnt.h` | 3 | 3 | W3-B125 |
| 303 | loader/wine/winuser.h | 2922 | xash3d-rs/src/loader/wine/winuser.rs | `windef.h`, `pshpack1.h`, `poppack.h` | 3 | 3 | W3-B126 |
| 304 | loader/wrapper.h | 19 | xash3d-rs/src/loader/wrapper.rs | — | 3 | 3 | W3-B098 |
| 305 | mainui/BMPUtils.h | 178 | xash3d-rs/src/mainui/bmp_utils.rs | — | 1 | 3 | W3-B128 |
| 306 | mainui/BaseMenu.cpp | 1250 | xash3d-rs/src/mainui/base_menu.rs | `extdll_menu.h`, `BaseMenu.h`, `PicButton.h`, `keydefs.h`, `Utils.h` | 3 | 3 | W3-B127 |
| 307 | mainui/BaseMenu.h | 308 | xash3d-rs/src/mainui/base_menu.rs | `IGameClientExports.h`, `enginecallback_menu.h`, `keydefs.h`, `Primitive.h`, `EventSystem.h` | 3 | 3 | W3-B127 |
| 308 | mainui/Btns.cpp | 153 | xash3d-rs/src/mainui/btns.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `BtnsBMPTable.h` | 1 | 3 | W3-B129 |
| 309 | mainui/BtnsBMPTable.h | 103 | xash3d-rs/src/mainui/btns_bmp_table.rs | — | 1 | 3 | W3-B130 |
| 310 | mainui/CFGScript.cpp | 372 | xash3d-rs/src/mainui/cfg_script.rs | `extdll_menu.h`, `BaseMenu.h`, `enginecallback_menu.h`, `CFGScript.h` | 2 | 3 | W3-B131 |
| 311 | mainui/CFGScript.h | 77 | xash3d-rs/src/mainui/cfg_script.rs | `StringArrayModel.h` | 1 | 3 | W3-B131 |
| 312 | mainui/Color.cpp | 14 | xash3d-rs/src/mainui/color.rs | — | 1 | 3 | W3-B132 |
| 313 | mainui/Color.h | 77 | xash3d-rs/src/mainui/color.rs | — | 1 | 3 | W3-B132 |
| 314 | mainui/Coord.h | 62 | xash3d-rs/src/mainui/coord.rs | — | 1 | 3 | W3-B133 |
| 315 | mainui/EngineCallback.cpp | 95 | xash3d-rs/src/mainui/engine_callback.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h` | 1 | 3 | W3-B134 |
| 316 | mainui/EventSystem.cpp | 115 | xash3d-rs/src/mainui/event_system.rs | `BaseMenu.h`, `BaseItem.h`, `EventSystem.h` | 1 | 3 | W3-B136 |
| 317 | mainui/EventSystem.h | 164 | xash3d-rs/src/mainui/event_system.rs | `Utils.h` | 1 | 3 | W3-B136 |
| 318 | mainui/MenuStrings.cpp | 508 | xash3d-rs/src/mainui/menu_strings.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `MenuStrings.h`, `unicode_strtools.h` | 2 | 3 | W3-B139 |
| 319 | mainui/MenuStrings.h | 619 | xash3d-rs/src/mainui/menu_strings.rs | — | 2 | 3 | W3-B139 |
| 320 | mainui/Primitive.h | 242 | xash3d-rs/src/mainui/primitive.rs | — | 1 | 3 | W3-B140 |
| 321 | mainui/Scissor.cpp | 89 | xash3d-rs/src/mainui/scissor.rs | `BaseMenu.h`, `Scissor.h` | 1 | 3 | W3-B141 |
| 322 | mainui/Scissor.h | 37 | xash3d-rs/src/mainui/scissor.rs | `BaseMenu.h` | 1 | 3 | W3-B141 |
| 323 | mainui/Utils.cpp | 626 | xash3d-rs/src/mainui/utils.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `keydefs.h`, `BtnsBMPTable.h` | 2 | 3 | W3-B144 |
| 324 | mainui/Utils.h | 268 | xash3d-rs/src/mainui/utils.rs | `enginecallback_menu.h`, `gameinfo.h`, `FontManager.h`, `BMPUtils.h`, `cvardef.h` | 1 | 3 | W3-B144 |
| 325 | mainui/WindowSystem.cpp | 345 | xash3d-rs/src/mainui/window_system.rs | `Primitive.h`, `WindowSystem.h`, `BaseWindow.h`, `con_nprint.h` | 3 | 3 | W3-B145 |
| 326 | mainui/WindowSystem.h | 61 | xash3d-rs/src/mainui/window_system.rs | `utllinkedlist.h` | 3 | 3 | W3-B145 |
| 327 | mainui/controls/Action.cpp | 193 | xash3d-rs/src/mainui/controls/action.rs | `extdll_menu.h`, `BaseMenu.h`, `Action.h`, `Utils.h` | 1 | 3 | W3-B146 |
| 328 | mainui/controls/Action.h | 48 | xash3d-rs/src/mainui/controls/action.rs | `BaseItem.h` | 1 | 3 | W3-B146 |
| 329 | mainui/controls/BackgroundBitmap.cpp | 337 | xash3d-rs/src/mainui/controls/background_bitmap.rs | `extdll_menu.h`, `BaseMenu.h`, `BackgroundBitmap.h`, `Utils.h`, `BaseWindow.h` | 2 | 3 | W3-B147 |
| 330 | mainui/controls/BackgroundBitmap.h | 74 | xash3d-rs/src/mainui/controls/background_bitmap.rs | `Bitmap.h` | 1 | 3 | W3-B147 |
| 331 | mainui/controls/BaseClientWindow.cpp | 41 | xash3d-rs/src/mainui/controls/base_client_window.rs | `BaseMenu.h`, `BaseClientWindow.h` | 1 | 3 | W3-B148 |
| 332 | mainui/controls/BaseClientWindow.h | 30 | xash3d-rs/src/mainui/controls/base_client_window.rs | `BaseWindow.h` | 1 | 3 | W3-B148 |
| 333 | mainui/controls/BaseItem.cpp | 337 | xash3d-rs/src/mainui/controls/base_item.rs | `BaseItem.h` | 2 | 3 | W3-B149 |
| 334 | mainui/controls/BaseItem.h | 209 | xash3d-rs/src/mainui/controls/base_item.rs | `BaseMenu.h`, `Color.h`, `ItemsHolder.h` | 1 | 3 | W3-B149 |
| 335 | mainui/controls/BaseWindow.cpp | 186 | xash3d-rs/src/mainui/controls/base_window.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `PicButton.h`, `ItemsHolder.h` | 1 | 3 | W3-B150 |
| 336 | mainui/controls/BaseWindow.h | 109 | xash3d-rs/src/mainui/controls/base_window.rs | `ItemsHolder.h`, `BackgroundBitmap.h` | 1 | 3 | W3-B150 |
| 337 | mainui/controls/Bitmap.cpp | 184 | xash3d-rs/src/mainui/controls/bitmap.rs | `extdll_menu.h`, `BaseMenu.h`, `Bitmap.h`, `PicButton.h`, `Utils.h` | 1 | 3 | W3-B151 |
| 338 | mainui/controls/Bitmap.h | 83 | xash3d-rs/src/mainui/controls/bitmap.rs | `BaseItem.h` | 1 | 3 | W3-B151 |
| 339 | mainui/controls/CheckBox.cpp | 204 | xash3d-rs/src/mainui/controls/check_box.rs | `extdll_menu.h`, `BaseMenu.h`, `CheckBox.h`, `Utils.h` | 1 | 3 | W3-B152 |
| 340 | mainui/controls/CheckBox.h | 85 | xash3d-rs/src/mainui/controls/check_box.rs | `Editable.h` | 1 | 3 | W3-B152 |
| 341 | mainui/controls/Editable.cpp | 153 | xash3d-rs/src/mainui/controls/editable.rs | `Editable.h` | 1 | 3 | W3-B153 |
| 342 | mainui/controls/Editable.h | 95 | xash3d-rs/src/mainui/controls/editable.rs | `BaseItem.h` | 1 | 3 | W3-B153 |
| 343 | mainui/controls/Field.cpp | 574 | xash3d-rs/src/mainui/controls/field.rs | `extdll_menu.h`, `BaseMenu.h`, `Field.h`, `Utils.h` | 2 | 3 | W3-B154 |
| 344 | mainui/controls/Field.h | 78 | xash3d-rs/src/mainui/controls/field.rs | `Editable.h` | 1 | 3 | W3-B154 |
| 345 | mainui/controls/Framework.cpp | 161 | xash3d-rs/src/mainui/controls/framework.rs | `Framework.h`, `PicButton.h` | 3 | 3 | W3-B155 |
| 346 | mainui/controls/Framework.h | 57 | xash3d-rs/src/mainui/controls/framework.rs | `BaseWindow.h`, `PicButton.h` | 3 | 3 | W3-B155 |
| 347 | mainui/controls/ItemsHolder.cpp | 660 | xash3d-rs/src/mainui/controls/items_holder.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `PicButton.h`, `ItemsHolder.h` | 2 | 3 | W3-B156 |
| 348 | mainui/controls/ItemsHolder.h | 105 | xash3d-rs/src/mainui/controls/items_holder.rs | `BaseItem.h`, `utlvector.h` | 1 | 3 | W3-B156 |
| 349 | mainui/controls/MessageBox.cpp | 44 | xash3d-rs/src/mainui/controls/message_box.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h`, `Action.h`, `ItemsHolder.h` | 1 | 3 | W3-B157 |
| 350 | mainui/controls/MessageBox.h | 35 | xash3d-rs/src/mainui/controls/message_box.rs | `BaseWindow.h`, `Action.h` | 1 | 3 | W3-B157 |
| 351 | mainui/controls/PicButton.cpp | 523 | xash3d-rs/src/mainui/controls/pic_button.rs | `extdll_menu.h`, `BaseMenu.h`, `Bitmap.h`, `PicButton.h`, `Utils.h` | 2 | 3 | W3-B158 |
| 352 | mainui/controls/PicButton.h | 99 | xash3d-rs/src/mainui/controls/pic_button.rs | `BtnsBMPTable.h`, `BaseWindow.h` | 1 | 3 | W3-B158 |
| 353 | mainui/controls/PlayerModelView.cpp | 243 | xash3d-rs/src/mainui/controls/player_model_view.rs | `extdll_menu.h`, `BaseMenu.h`, `PlayerModelView.h` | 1 | 3 | W3-B159 |
| 354 | mainui/controls/PlayerModelView.h | 64 | xash3d-rs/src/mainui/controls/player_model_view.rs | `mathlib.h`, `const.h`, `keydefs.h`, `ref_params.h`, `cl_entity.h` | 1 | 3 | W3-B159 |
| 355 | mainui/controls/ProgressBar.cpp | 63 | xash3d-rs/src/mainui/controls/progress_bar.rs | `extdll_menu.h`, `BaseMenu.h`, `ProgressBar.h` | 1 | 3 | W3-B160 |
| 356 | mainui/controls/ProgressBar.h | 35 | xash3d-rs/src/mainui/controls/progress_bar.rs | `BaseItem.h` | 1 | 3 | W3-B160 |
| 357 | mainui/controls/ScrollView.cpp | 164 | xash3d-rs/src/mainui/controls/scroll_view.rs | `ScrollView.h`, `Scissor.h` | 1 | 3 | W3-B161 |
| 358 | mainui/controls/ScrollView.h | 34 | xash3d-rs/src/mainui/controls/scroll_view.rs | `ItemsHolder.h` | 1 | 3 | W3-B161 |
| 359 | mainui/controls/Slider.cpp | 210 | xash3d-rs/src/mainui/controls/slider.rs | `extdll_menu.h`, `BaseMenu.h`, `Slider.h`, `Utils.h` | 1 | 3 | W3-B162 |
| 360 | mainui/controls/Slider.h | 69 | xash3d-rs/src/mainui/controls/slider.rs | `Editable.h` | 1 | 3 | W3-B162 |
| 361 | mainui/controls/SpinControl.cpp | 369 | xash3d-rs/src/mainui/controls/spin_control.rs | `extdll_menu.h`, `BaseMenu.h`, `SpinControl.h`, `Utils.h`, `Scissor.h` | 2 | 3 | W3-B163 |
| 362 | mainui/controls/SpinControl.h | 71 | xash3d-rs/src/mainui/controls/spin_control.rs | `Editable.h`, `BaseArrayModel.h` | 1 | 3 | W3-B163 |
| 363 | mainui/controls/Switch.cpp | 267 | xash3d-rs/src/mainui/controls/switch.rs | `BaseMenu.h`, `Switch.h` | 1 | 3 | W3-B164 |
| 364 | mainui/controls/Switch.h | 70 | xash3d-rs/src/mainui/controls/switch.rs | `Editable.h` | 1 | 3 | W3-B164 |
| 365 | mainui/controls/TabView.cpp | 110 | xash3d-rs/src/mainui/controls/tab_view.rs | `TabView.h`, `Scissor.h` | 1 | 3 | W3-B166 |
| 366 | mainui/controls/TabView.h | 48 | xash3d-rs/src/mainui/controls/tab_view.rs | `ItemsHolder.h` | 1 | 3 | W3-B166 |
| 367 | mainui/controls/Table.cpp | 808 | xash3d-rs/src/mainui/controls/table.rs | `extdll_menu.h`, `BaseMenu.h`, `Table.h`, `Utils.h`, `Scissor.h` | 2 | 3 | W3-B165 |
| 368 | mainui/controls/Table.h | 193 | xash3d-rs/src/mainui/controls/table.rs | `BaseItem.h`, `BaseModel.h` | 1 | 3 | W3-B165 |
| 369 | mainui/controls/YesNoMessageBox.cpp | 263 | xash3d-rs/src/mainui/controls/yes_no_message_box.rs | `extdll_menu.h`, `BaseMenu.h`, `Action.h`, `PicButton.h`, `YesNoMessageBox.h` | 1 | 3 | W3-B167 |
| 370 | mainui/controls/YesNoMessageBox.h | 65 | xash3d-rs/src/mainui/controls/yes_no_message_box.rs | `PicButton.h`, `Action.h`, `ItemsHolder.h`, `BaseWindow.h` | 1 | 3 | W3-B167 |
| 371 | mainui/enginecallback_menu.h | 309 | xash3d-rs/src/mainui/enginecallback_menu.rs | `extdll_menu.h`, `Primitive.h`, `netadr.h` | 2 | 3 | W3-B135 |
| 372 | mainui/extdll_menu.h | 85 | xash3d-rs/src/mainui/extdll_menu.rs | `menu_int.h` | 1 | 3 | W3-B137 |
| 373 | mainui/font/BaseFontBackend.cpp | 513 | xash3d-rs/src/mainui/font/base_font_backend.rs | `BaseFontBackend.h`, `FontManager.h`, `Utils.h` | 2 | 3 | W3-B168 |
| 374 | mainui/font/BaseFontBackend.h | 120 | xash3d-rs/src/mainui/font/base_font_backend.rs | `port.h`, `BaseMenu.h`, `utlrbtree.h` | 1 | 3 | W3-B168 |
| 375 | mainui/font/BitmapFont.cpp | 121 | xash3d-rs/src/mainui/font/bitmap_font.rs | `BaseMenu.h`, `BaseFontBackend.h`, `menufont.h`, `BitmapFont.h` | 1 | 3 | W3-B169 |
| 376 | mainui/font/BitmapFont.h | 43 | xash3d-rs/src/mainui/font/bitmap_font.rs | `BaseFontBackend.h` | 1 | 3 | W3-B169 |
| 377 | mainui/font/FontManager.cpp | 534 | xash3d-rs/src/mainui/font/font_manager.rs | `FontManager.h`, `BaseMenu.h`, `Utils.h`, `BaseFontBackend.h`, `FreeTypeFont.h` | 2 | 3 | W3-B170 |
| 378 | mainui/font/FontManager.h | 86 | xash3d-rs/src/mainui/font/font_manager.rs | `utlvector.h`, `Primitive.h`, `FontRenderer.h` | 1 | 3 | W3-B170 |
| 379 | mainui/font/FontRenderer.h | 112 | xash3d-rs/src/mainui/font/font_renderer.rs | — | 1 | 3 | W3-B171 |
| 380 | mainui/font/FreeTypeFont.cpp | 292 | xash3d-rs/src/mainui/font/free_type_font.rs | `FontManager.h`, `FreeTypeFont.h`, `Utils.h` | 1 | 3 | W3-B172 |
| 381 | mainui/font/FreeTypeFont.h | 72 | xash3d-rs/src/mainui/font/free_type_font.rs | `BaseFontBackend.h`, `utlmemory.h`, `utlrbtree.h` | 1 | 3 | W3-B172 |
| 382 | mainui/font/StbFont.cpp | 422 | xash3d-rs/src/mainui/font/stb_font.rs | `FontManager.h`, `StbFont.h`, `Utils.h` | 2 | 3 | W3-B174 |
| 383 | mainui/font/StbFont.h | 65 | xash3d-rs/src/mainui/font/stb_font.rs | `BaseFontBackend.h`, `utlmemory.h`, `utlrbtree.h`, `stb_truetype.h` | 1 | 3 | W3-B174 |
| 384 | mainui/font/WinAPIFont.cpp | 335 | xash3d-rs/src/mainui/font/win_api_font.rs | `FontManager.h`, `WinAPIFont.h` | 2 | 3 | W3-B175 |
| 385 | mainui/font/WinAPIFont.h | 78 | xash3d-rs/src/mainui/font/win_api_font.rs | `BaseFontBackend.h`, `FontManager.h`, `utlmemory.h`, `utlrbtree.h` | 1 | 3 | W3-B175 |
| 386 | mainui/font/stb_truetype.h | 4566 | xash3d-rs/src/mainui/font/stb_truetype.rs | `stb_rect_pack.h`, `stb_truetype.h` | 2 | 3 | W3-B173 |
| 387 | mainui/menufont.h | 2553 | xash3d-rs/src/mainui/menufont.rs | — | 3 | 3 | W3-B138 |
| 388 | mainui/menus/AdvancedControls.cpp | 235 | xash3d-rs/src/mainui/menus/advanced_controls.rs | `Framework.h`, `kbutton.h`, `MenuStrings.h`, `Bitmap.h`, `PicButton.h` | 1 | 3 | W3-B176 |
| 389 | mainui/menus/Audio.cpp | 217 | xash3d-rs/src/mainui/menus/audio.rs | `Framework.h`, `Slider.h`, `Bitmap.h`, `PicButton.h`, `CheckBox.h` | 1 | 3 | W3-B177 |
| 390 | mainui/menus/Configuration.cpp | 99 | xash3d-rs/src/mainui/menus/configuration.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `YesNoMessageBox.h`, `keydefs.h` | 1 | 3 | W3-B178 |
| 391 | mainui/menus/ConnectionProgress.cpp | 392 | xash3d-rs/src/mainui/menus/connection_progress.rs | `extdll_menu.h`, `BaseMenu.h`, `ConnectionProgress.h`, `Utils.h`, `ItemsHolder.h` | 2 | 3 | W3-B179 |
| 392 | mainui/menus/ConnectionProgress.h | 24 | xash3d-rs/src/mainui/menus/connection_progress.rs | — | 1 | 3 | W3-B179 |
| 393 | mainui/menus/ConnectionWarning.cpp | 139 | xash3d-rs/src/mainui/menus/connection_warning.rs | `BaseWindow.h`, `CheckBox.h`, `ConnectionWarning.h`, `PicButton.h`, `Action.h` | 1 | 3 | W3-B180 |
| 394 | mainui/menus/ConnectionWarning.h | 6 | xash3d-rs/src/mainui/menus/connection_warning.rs | — | 1 | 3 | W3-B180 |
| 395 | mainui/menus/Controls.cpp | 428 | xash3d-rs/src/mainui/menus/controls.rs | `Framework.h`, `keydefs.h`, `Bitmap.h`, `PicButton.h`, `Action.h` | 2 | 3 | W3-B181 |
| 396 | mainui/menus/CreateGame.cpp | 342 | xash3d-rs/src/mainui/menus/create_game.rs | `Framework.h`, `keydefs.h`, `Bitmap.h`, `Field.h`, `CheckBox.h` | 2 | 3 | W3-B182 |
| 397 | mainui/menus/Credits.cpp | 242 | xash3d-rs/src/mainui/menus/credits.rs | `Framework.h`, `Bitmap.h` | 1 | 3 | W3-B183 |
| 398 | mainui/menus/CustomGame.cpp | 208 | xash3d-rs/src/mainui/menus/custom_game.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `Action.h`, `Table.h` | 1 | 3 | W3-B184 |
| 399 | mainui/menus/FileDialog.cpp | 163 | xash3d-rs/src/mainui/menus/file_dialog.rs | `Framework.h`, `Bitmap.h`, `Action.h`, `Table.h`, `StringArrayModel.h` | 1 | 3 | W3-B185 |
| 400 | mainui/menus/GameOptions.cpp | 319 | xash3d-rs/src/mainui/menus/game_options.rs | `Framework.h`, `keydefs.h`, `Bitmap.h`, `PicButton.h`, `SpinControl.h` | 2 | 3 | W3-B186 |
| 401 | mainui/menus/Gamepad.cpp | 296 | xash3d-rs/src/mainui/menus/gamepad.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `Slider.h`, `CheckBox.h` | 1 | 3 | W3-B187 |
| 402 | mainui/menus/InputDevices.cpp | 149 | xash3d-rs/src/mainui/menus/input_devices.rs | `Framework.h`, `kbutton.h`, `MenuStrings.h`, `Bitmap.h`, `PicButton.h` | 1 | 3 | W3-B188 |
| 403 | mainui/menus/LoadGame.cpp | 404 | xash3d-rs/src/mainui/menus/load_game.rs | `Framework.h`, `keydefs.h`, `Bitmap.h`, `PicButton.h`, `Table.h` | 2 | 3 | W3-B189 |
| 404 | mainui/menus/Main.cpp | 393 | xash3d-rs/src/mainui/menus/main.rs | `Framework.h`, `Action.h`, `Bitmap.h`, `PicButton.h`, `YesNoMessageBox.h` | 2 | 3 | W3-B190 |
| 405 | mainui/menus/Multiplayer.cpp | 118 | xash3d-rs/src/mainui/menus/multiplayer.rs | `Framework.h`, `Bitmap.h`, `YesNoMessageBox.h`, `keydefs.h`, `PlayerIntroduceDialog.h` | 1 | 3 | W3-B191 |
| 406 | mainui/menus/NewGame.cpp | 145 | xash3d-rs/src/mainui/menus/new_game.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `YesNoMessageBox.h`, `keydefs.h` | 1 | 3 | W3-B192 |
| 407 | mainui/menus/PlayerIntroduceDialog.cpp | 108 | xash3d-rs/src/mainui/menus/player_introduce_dialog.rs | `BaseWindow.h`, `PicButton.h`, `YesNoMessageBox.h`, `MessageBox.h`, `Field.h` | 1 | 3 | W3-B193 |
| 408 | mainui/menus/PlayerIntroduceDialog.h | 23 | xash3d-rs/src/mainui/menus/player_introduce_dialog.rs | — | 1 | 3 | W3-B193 |
| 409 | mainui/menus/PlayerSetup.cpp | 515 | xash3d-rs/src/mainui/menus/player_setup.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `CheckBox.h`, `Slider.h` | 2 | 3 | W3-B194 |
| 410 | mainui/menus/SaveLoad.cpp | 96 | xash3d-rs/src/mainui/menus/save_load.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `Action.h` | 1 | 3 | W3-B195 |
| 411 | mainui/menus/ServerBrowser.cpp | 646 | xash3d-rs/src/mainui/menus/server_browser.rs | `Framework.h`, `Bitmap.h`, `YesNoMessageBox.h`, `Table.h`, `keydefs.h` | 2 | 3 | W3-B196 |
| 412 | mainui/menus/Touch.cpp | 63 | xash3d-rs/src/mainui/menus/touch.rs | `Framework.h`, `Bitmap.h`, `PicButton.h` | 1 | 3 | W3-B197 |
| 413 | mainui/menus/TouchButtons.cpp | 573 | xash3d-rs/src/mainui/menus/touch_buttons.rs | `BaseMenu.h`, `Framework.h`, `mobility_int.h`, `Bitmap.h`, `PicButton.h` | 2 | 3 | W3-B198 |
| 414 | mainui/menus/TouchEdit.cpp | 118 | xash3d-rs/src/mainui/menus/touch_edit.rs | `Framework.h`, `keydefs.h` | 1 | 3 | W3-B199 |
| 415 | mainui/menus/TouchOptions.cpp | 462 | xash3d-rs/src/mainui/menus/touch_options.rs | `Framework.h`, `Bitmap.h`, `Slider.h`, `PicButton.h`, `CheckBox.h` | 2 | 3 | W3-B200 |
| 416 | mainui/menus/Video.cpp | 60 | xash3d-rs/src/mainui/menus/video.rs | `Framework.h`, `Bitmap.h`, `PicButton.h` | 1 | 3 | W3-B201 |
| 417 | mainui/menus/VideoModes.cpp | 311 | xash3d-rs/src/mainui/menus/video_modes.rs | `Framework.h`, `MenuStrings.h`, `Bitmap.h`, `PicButton.h`, `Table.h` | 2 | 3 | W3-B202 |
| 418 | mainui/menus/VideoOptions.cpp | 251 | xash3d-rs/src/mainui/menus/video_options.rs | `Framework.h`, `Bitmap.h`, `PicButton.h`, `Slider.h`, `CheckBox.h` | 1 | 3 | W3-B203 |
| 419 | mainui/menus/Zoo.cpp | 165 | xash3d-rs/src/mainui/menus/zoo.rs | `Framework.h`, `Action.h`, `Field.h`, `ScrollView.h` | 1 | 3 | W3-B204 |
| 420 | mainui/menus/dynamic/ScriptMenu.cpp | 367 | xash3d-rs/src/mainui/menus/dynamic/script_menu.rs | `Framework.h`, `CFGScript.h`, `Bitmap.h`, `PicButton.h`, `Editable.h` | 2 | 3 | W3-B205 |
| 421 | mainui/miniutl/bitstring.cpp | 250 | xash3d-rs/src/mainui/miniutl/bitstring.rs | — | 1 | 3 | W3-B206 |
| 422 | mainui/miniutl/bitstring.h | 584 | xash3d-rs/src/mainui/miniutl/bitstring.rs | — | 2 | 3 | W3-B206 |
| 423 | mainui/miniutl/fmtstr.h | 160 | xash3d-rs/src/mainui/miniutl/fmtstr.rs | `strtools.h` | 1 | 3 | W3-B207 |
| 424 | mainui/miniutl/generichash.h | 186 | xash3d-rs/src/mainui/miniutl/generichash.rs | `miniutl.h` | 1 | 3 | W3-B208 |
| 425 | mainui/miniutl/ipv6text.c | 377 | xash3d-rs/src/mainui/miniutl/ipv6text.rs | `ipv6text.h` | 2 | 3 | W3-B209 |
| 426 | mainui/miniutl/ipv6text.h | 54 | xash3d-rs/src/mainui/miniutl/ipv6text.rs | — | 1 | 3 | W3-B209 |
| 427 | mainui/miniutl/minbase_endian.h | 187 | xash3d-rs/src/mainui/miniutl/minbase_endian.rs | `miniutl.h` | 1 | 3 | W3-B210 |
| 428 | mainui/miniutl/miniutl.h | 208 | xash3d-rs/src/mainui/miniutl/miniutl.rs | `strtools.h` | 1 | 3 | W3-B211 |
| 429 | mainui/miniutl/strtools.cpp | 444 | xash3d-rs/src/mainui/miniutl/strtools.rs | `miniutl.h` | 2 | 3 | W3-B212 |
| 430 | mainui/miniutl/strtools.h | 86 | xash3d-rs/src/mainui/miniutl/strtools.rs | `miniutl.h` | 1 | 3 | W3-B212 |
| 431 | mainui/miniutl/utlbuffer.cpp | 1900 | xash3d-rs/src/mainui/miniutl/utlbuffer.rs | `utlbuffer.h`, `fmtstr.h` | 3 | 3 | W3-B213 |
| 432 | mainui/miniutl/utlbuffer.h | 802 | xash3d-rs/src/mainui/miniutl/utlbuffer.rs | `utlmemory.h`, `utlstring.h`, `minbase_endian.h` | 2 | 3 | W3-B213 |
| 433 | mainui/miniutl/utlhashmap.h | 807 | xash3d-rs/src/mainui/miniutl/utlhashmap.rs | `bitstring.h`, `utlvector.h` | 2 | 3 | W3-B214 |
| 434 | mainui/miniutl/utllinkedlist.h | 806 | xash3d-rs/src/mainui/miniutl/utllinkedlist.rs | `utlmemory.h` | 2 | 3 | W3-B215 |
| 435 | mainui/miniutl/utlmap.h | 371 | xash3d-rs/src/mainui/miniutl/utlmap.rs | `utlrbtree.h` | 2 | 3 | W3-B216 |
| 436 | mainui/miniutl/utlmemory.cpp | 384 | xash3d-rs/src/mainui/miniutl/utlmemory.rs | — | 2 | 3 | W3-B217 |
| 437 | mainui/miniutl/utlmemory.h | 270 | xash3d-rs/src/mainui/miniutl/utlmemory.rs | `miniutl.h` | 1 | 3 | W3-B217 |
| 438 | mainui/miniutl/utlpriorityqueue.h | 244 | xash3d-rs/src/mainui/miniutl/utlpriorityqueue.rs | `utlvector.h` | 1 | 3 | W3-B218 |
| 439 | mainui/miniutl/utlrbtree.h | 2089 | xash3d-rs/src/mainui/miniutl/utlrbtree.rs | `utlmemory.h` | 3 | 3 | W3-B219 |
| 440 | mainui/miniutl/utlstring.cpp | 545 | xash3d-rs/src/mainui/miniutl/utlstring.rs | `utlstring.h`, `utlvector.h` | 2 | 3 | W3-B220 |
| 441 | mainui/miniutl/utlstring.h | 685 | xash3d-rs/src/mainui/miniutl/utlstring.rs | `miniutl.h`, `generichash.h` | 2 | 3 | W3-B220 |
| 442 | mainui/miniutl/utlvector.h | 1062 | xash3d-rs/src/mainui/miniutl/utlvector.rs | `utlmemory.h` | 2 | 3 | W3-B221 |
| 443 | mainui/model/BaseArrayModel.h | 25 | xash3d-rs/src/mainui/model/base_array_model.rs | `BaseModel.h` | 1 | 3 | W3-B222 |
| 444 | mainui/model/BaseModel.h | 55 | xash3d-rs/src/mainui/model/base_model.rs | `extdll_menu.h` | 1 | 3 | W3-B223 |
| 445 | mainui/model/StringArrayModel.h | 57 | xash3d-rs/src/mainui/model/string_array_model.rs | `BaseArrayModel.h` | 1 | 3 | W3-B224 |
| 446 | mainui/udll_int.cpp | 82 | xash3d-rs/src/mainui/udll_int.rs | `extdll_menu.h`, `BaseMenu.h`, `Utils.h` | 1 | 3 | W3-B142 |
| 447 | mainui/unicode_strtools.cpp | 673 | xash3d-rs/src/mainui/unicode_strtools.rs | `unicode_strtools.h` | 2 | 3 | W3-B143 |
| 448 | mainui/unicode_strtools.h | 88 | xash3d-rs/src/mainui/unicode_strtools.rs | — | 1 | 3 | W3-B143 |
| 449 | ports/msvc6/dbghelp.h | 1536 | xash3d-rs/src/ports/msvc6/dbghelp.rs | — | 3 | 3 | W3-B225 |
| 450 | ports/msvc6/psapi.h | 155 | xash3d-rs/src/ports/msvc6/psapi.rs | — | 1 | 3 | W3-B226 |
| 451 | ports/msvc6/stdint.h | 260 | xash3d-rs/src/ports/msvc6/stdint.rs | — | 1 | 3 | W3-B227 |
| 452 | vgui_support/utlmemory.h | 368 | xash3d-rs/src/vgui_support/utlmemory.rs | `port.h` | 2 | 3 | W3-B228 |
| 453 | vgui_support/utlrbtree.h | 1289 | xash3d-rs/src/vgui_support/utlrbtree.rs | `port.h`, `utlmemory.h` | 3 | 3 | W3-B229 |
| 454 | vgui_support/utlvector.h | 605 | xash3d-rs/src/vgui_support/utlvector.rs | `port.h`, `utlmemory.h` | 2 | 3 | W3-B230 |
| 455 | vgui_support/vgui_clip.cpp | 124 | xash3d-rs/src/vgui_support/vgui_clip.rs | `vgui_main.h`, `wrect.h` | 1 | 3 | W3-B231 |
| 456 | vgui_support/vgui_font.cpp | 185 | xash3d-rs/src/vgui_support/vgui_font.rs | `vgui_main.h` | 1 | 3 | W3-B232 |
| 457 | vgui_support/vgui_input.cpp | 86 | xash3d-rs/src/vgui_support/vgui_input.rs | `vgui_main.h` | 1 | 3 | W3-B233 |
| 458 | vgui_support/vgui_int.cpp | 132 | xash3d-rs/src/vgui_support/vgui_int.rs | `vgui_main.h` | 1 | 3 | W3-B234 |
| 459 | vgui_support/vgui_main.h | 225 | xash3d-rs/src/vgui_support/vgui_main.rs | `vgui_api.h`, `utlvector.h`, `utlrbtree.h` | 3 | 3 | W3-B235 |
| 460 | vgui_support/vgui_surf.cpp | 339 | xash3d-rs/src/vgui_support/vgui_surf.rs | `vgui_main.h` | 2 | 3 | W3-B236 |

## 3. Сводка по волнам и рекомендуемый порядок

| wave | files | lines | batches (=modules) |
|---:|---:|---:|---:|
| 0 | 27 | 7902 | 24 |
| 1 | 50 | 11337 | 49 |
| 2 | 84 | 80001 | 76 |
| 3 | 299 | 136516 | 236 |
| **Итого** | **460** | **235756** | **385** |

**Первые 10 батчей (рекомендуемый порядок запуска):**
1. `W0-B020` (221 строк, wave 0, target `xash3d-rs/src/pm_shared/pm_defs.rs`): `pm_shared/pm_defs.h`
2. `W0-B024` (32 строк, wave 0, target `xash3d-rs/src/pm_shared/pm_shared.rs`): `pm_shared/pm_shared.h`
3. `W0-B013` (872 строк, wave 0, target `xash3d-rs/src/engine/common/mathlib.rs`): `engine/common/mathlib.c`, `engine/common/mathlib.h`
4. `W0-B010` (608 строк, wave 0, target `xash3d-rs/src/engine/common/crclib.rs`): `engine/common/crclib.c`
5. `W0-B017` (118 строк, wave 0, target `xash3d-rs/src/engine/common/random.rs`): `engine/common/random.c`
6. `W0-B016` (751 строк, wave 0, target `xash3d-rs/src/engine/common/net_buffer.rs`): `engine/common/net_buffer.c`, `engine/common/net_buffer.h`
7. `W0-B001` (783 строк, wave 0, target `xash3d-rs/src/common/const.rs`): `common/const.h`
8. `W0-B007` (33 строк, wave 0, target `xash3d-rs/src/common/xash3d_types.rs`): `common/xash3d_types.h`
9. `W0-B014` (811 строк, wave 0, target `xash3d-rs/src/engine/common/matrixlib.rs`): `engine/common/matrixlib.c`
10. `W0-B011` (886 строк, wave 0, target `xash3d-rs/src/engine/common/crtlib.rs`): `engine/common/crtlib.c`, `engine/common/crtlib.h`

Далее по волнам: добить wave-1 протокол/pm, затем wave-2 по подкаталогам `engine/common` (cmd/cvar/filesystem/host) -> `engine/server` -> `engine/client` (не-gl), в последнюю очередь wave-3.

## 3a. Parallel execution rules

- **1 батч = 1 субагент = 1 worktree + собственная `CARGO_TARGET_DIR`** (напр. `CARGO_TARGET_DIR=/tmp/opencode/target-<batch-id>` или внутри worktree `target/`). Два агента никогда не работают в одном дереве и не делят `target/` — нет гонок за артефакты и `Cargo.lock`.
- **Агент трогает только файл своего модуля** (`target` из таблицы). **Запрещено редактировать** `xash3d-rs/src/lib.rs`, `Cargo.toml`/`Cargo.lock`, общие `types.rs` и любые чужие модули — регистрацию модуля и зависимости в манифесте делает только оркестратор при мерже.
- **Оркестратор мёржит и тестирует:** после сдачи батча оркестратор сам подключает модуль в `lib.rs`/`Cargo.toml`, резолвит конфликты типов и гоняет `cargo test` (и `cargo build`) целиком. Агент локально проверяет только свой модуль (напр. через временный стенд/фичу), но его зелёный тест ≠ зелёный main.
- **Main всегда зелёный:** мерж в основную ветку — только после того, как оркестраторский `cargo test` проходит на смерженной ветке. Непрошедший батч остаётся в своём worktree, main не блокируется и не откатывается.
- **Гранулярность:** батч = 1 модуль (см. выше), поэтому мерж-конфликты возможны только в `lib.rs`/`Cargo.toml` (зона оркестратора), а не между агентами. Если модулю нужен чужой тип из ещё не готового батча — агент пишет свой локальный стаб-трейт в своём файле, оркестратор заменяет при мерже.

## 4. Риски

- **Большие файлы >3000 строк (10 шт.) — 1 файл ≠ 1 агент:** loader/win32.c (6633); engine/server/sv_game.c (5331); engine/client/gl_image.c (4623); mainui/font/stb_truetype.h (4566); engine/client/gl_studio.c (4149); engine/client/cl_game.c (4128); engine/client/gl_rsurf.c (4011); engine/common/filesystem.c (3989); engine/server/sv_client.c (3699); engine/common/model.c (3361). Каждый — одиночный батч-модуль с ручным разбиением по функциям внутри файла; потолок 800 всё равно пробит.
- **Батчей >800 строк: 89** (одиночные модули крупнее потолка, напр. `W3-B097` = 6667). Их нельзя дробить между `.c` и `.h` — пара остаётся в одном батче/модуле; резать только внутри модуля отдельными коммитами одного агента.
- **Платформа (64 файлов только в loader/platform):** `loader/win32.c`, `engine/platform/{sdl,win32,android}`, `input_evdevkey.c`, OpenSLES/evdev/WinAPI — в Rust это отдельные треиты/фичи, не транслитерация. `engine/platform/emscripten/` C-кода нет вообще (только js/html шаблоны).
- **Тяжёлые макросы/глобалы:** 11080 `#define` в 354 файлах, `extern` в 67 файлах. Реестры `cvar/cmd/host/cl/sv/g_` — глобальное состояние, в Rust нужен единый `engine::state`/`Context`, иначе каждый агент изобретёт свой синглтон.
- **loader/ — не портируется 1-в-1:** PE/ELF-лоадер, `ldt_keeper`, `mmap_anon`, `wrapper.S` (не в таблице), вендорные Wine-заголовки `loader/wine/{winuser.h,winnt.h,winbase.h,winerror.h}` (~9k строк) — заменять заглушками/отдельным подпроектом эмуляции Win32, а не Rust-модулями.
- **Вендор/третьи стороны:** `mainui/font/stb_truetype.h` (4566), `engine/common/stb/stb_sprintf.h`, `soundlib/libmpg/*`, `imagelib/*`, `mainui/miniutl/utl*`, `vgui_support/utl*` — это шаблоны/чужие либы; правильная замена — крейты (`fontdue/image/symphonia` и т.п.) или тонкие обёртки, дифф=2 в таблице именно про это.
- **C++ mainui/vgui:** виртуальные классы, `BaseMenu/Framework/WindowSystem`, шаблоны `utlvector/utlmap/utlrbtree` в двух копиях (`mainui/miniutl` и `vgui_support`) — нужен единый набор трейтов виджетов до старта wave-3, иначе агенты разойдутся.
- **Вне таблицы, но нужны для сборки:** `loader/{glfuncs.inc,glvars.inc,gldef.in,wrapper.S}`, `loader/wine/*.inc`, `game_launch/game.rc` — генераторы/ассемблер; при порте их надо либо генерировать, либо выкидывать вместе с loader.
- **ports/msvc6/*.h — не наш код:** `dbghelp.h/psapi.h/stdint.h` под MSVC; в Rust — `windows` crate / `libc`, в wave-3 помечены только для полноты учёта.
- **Дубли stem в разных каталогах** (напр. `mathlib.h` в `common/` и `engine/common/`, `utlvector.h` в mainui и vgui_support): зеркальный маппинг это не ломает, но при плоском рефакторинге crate начнутся коллизии имён — не сплющивать дерево без переименований.

Проверка: файлов найдено 460, строк таблицы 460, батчей 385, каждый батч -> ровно 1 target-модуль, ни один target не делится между батчами (assert в генераторе пройден). Волны 0–3: W0=24 батчей/27 файлов/7902 строк, W1=49 батчей/50 файлов/11337 строк, W2=76 батчей/84 файлов/80001 строк, W3=236 батчей/299 файлов/136516 строк.
