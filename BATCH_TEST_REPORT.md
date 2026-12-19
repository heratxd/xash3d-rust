# Batch test report
date: 2026-12-12T17:55:52+03:00

| batch | result | passed | failed |
|---|---|---:|---:|
| W0-B001 | PASS | 5 | 0 |
| W0-B002 | PASS | 12 | 0 |
| W0-B003 | PASS | 4 | 0 |
| W0-B005 | PASS | 4 | 0 |
| W0-B006 | PASS | 5 | 0 |
| W0-B007 | PASS | 7 | 0 |
| W0-B008 | PASS | 3 | 0 |
| W0-B009 | PASS | 5 | 0 |
| W0-B010 | PASS | 14 | 0 |
| W0-B011 | PASS | 26 | 0 |
| W0-B012 | PASS | 19 | 0 |
| W0-B013 | PASS | 26 | 0 |
| W0-B014 | PASS | 16 | 0 |
| W0-B015 | PASS | 8 | 0 |
| W0-B016 | PASS | 18 | 0 |
| W0-B017 | PASS | 15 | 0 |
| W0-B018 | PASS | 11 | 0 |
| W0-B019 | PASS | 6 | 0 |
| W0-B020 | PASS | 9 | 0 |
| W0-B021 | PASS | 3 | 0 |
| W0-B022 | PASS | 3 | 0 |
| W0-B023 | PASS | 4 | 0 |
| W0-B024 | PASS | 6 | 0 |
| W1-B001 | PASS | 6 | 0 |
| W1-B002 | PASS | 5 | 0 |
| W1-B003 | PASS | 8 | 0 |
| W1-B004 | PASS | 8 | 0 |
| W1-B005 | PASS | 6 | 0 |
| W1-B006 | PASS | 4 | 0 |
| W1-B007 | PASS | 4 | 0 |
| W1-B008 | PASS | 5 | 0 |
| W1-B009 | PASS | 6 | 0 |
| W1-B010 | PASS | 13 | 0 |
| W1-B011 | PASS | 7 | 0 |
| W1-B012 | PASS | 2 | 0 |
| W1-B013 | PASS | 5 | 0 |
| W1-B014 | PASS | 4 | 0 |
| W1-B015 | PASS | 2 | 0 |
| W1-B016 | PASS | 6 | 0 |
| W1-B017 | PASS | 5 | 0 |
| W1-B018 | PASS | 3 | 0 |
| W1-B019 | PASS | 5 | 0 |
| W1-B020 | PASS | 9 | 0 |
| W1-B021 | PASS | 9 | 0 |
| W1-B022 | PASS | 6 | 0 |
| W1-B023 | PASS | 5 | 0 |
| W1-B024 | PASS | 6 | 0 |
| W1-B025 | PASS | 7 | 0 |
| W1-B026 | PASS | 6 | 0 |
| W1-B027 | PASS | 5 | 0 |
| W1-B028 | PASS | 11 | 0 |
| W1-B029 | PASS | 6 | 0 |
| W1-B030 | PASS | 6 | 0 |
| W1-B031 | PASS | 6 | 0 |
| W1-B032 | PASS | 3 | 0 |
| W1-B033 | PASS | 3 | 0 |
| W1-B034 | PASS | 5 | 0 |
| W1-B035 | PASS | 8 | 0 |
| W1-B036 | PASS | 13 | 0 |
| W1-B037 | PASS | 8 | 0 |
| W1-B038 | PASS | 8 | 0 |
| W1-B039 | PASS | 7 | 0 |
| W1-B040 | PASS | 24 | 0 |
| W1-B041 | PASS | 36 | 0 |
| W1-B042 | PASS | 6 | 0 |
| W1-B043 | PASS | 9 | 0 |
| W1-B044 | PASS | 10 | 0 |
| W1-B045 | PASS | 15 | 0 |
| W1-B046 | PASS | 19 | 0 |
| W1-B047 | PASS | 29 | 0 |
| W1-B048 | PASS | 7 | 0 |
| W1-B049 | PASS | 19 | 0 |
| W2-B001 | PASS | 5 | 0 |
| W2-B002 | PASS | 7 | 0 |
| W2-B003 | PASS | 9 | 0 |
| W2-B004 | PASS | 4 | 0 |
| W2-B005 | PASS | 11 | 0 |
| W2-B006 | PASS | 5 | 0 |
| W2-B007 | PASS | 8 | 0 |
| W2-B008 | PASS | 31 | 0 |
| W2-B009 | PASS | 6 | 0 |
| W2-B010 | PASS | 8 | 0 |
| W2-B011 | PASS | 6 | 0 |
| W2-B012 | PASS | 8 | 0 |
| W2-B013 | PASS | 4 | 0 |
| W2-B014 | PASS | 13 | 0 |
| W2-B015 | PASS | 17 | 0 |
| W2-B016 | PASS | 31 | 0 |
| W2-B017 | FAIL | 0 | 0 |

## W2-B017 log (tail)
```
help: remove the extra argument
     |
1144 -                     ent.angles = interpolate_angles(&g.cur_angles, &g.prev_angles, &ent.angles.clone(), -1.0);
1144 +                     ent.angles = interpolate_angles(&g.cur_angles, &g.prev_angles, -1.0);
     |

error[E0308]: `if` and `else` have incompatible types
    --> src/lib.rs:1846:13
     |
1843 |           } else if ent.curstate.entity_type == ENTITY_BEAM {
     |  ________________-
1844 | |             ET_BEAM
     | |             ------- expected because of this
1845 | |         } else {
1846 | |             ET_NORMAL;
     | |             ^^^^^^^^^-
     | |             |        |
     | |             |        help: consider removing this semicolon
     | |             expected `i32`, found `()`
1847 | |         };
     | |_________- `if` and `else` have incompatible types

warning: value assigned to `newnum` is never read
    --> src/lib.rs:1636:27
     |
1636 |     let mut newnum: i32 = 0;
     |                           ^ this value is reassigned later and never used
1637 |     loop {
1638 |         newnum = source.read_word();
     |         --------------------------- `newnum` is overwritten here before the previous value is read
     |
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

Some errors have detailed explanations: E0061, E0308.
For more information about an error, try `rustc --explain E0061`.
warning: `w2_b017` (lib test) generated 1 warning
error: could not compile `w2_b017` (lib test) due to 2 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w2_b017` (lib) generated 1 warning (1 duplicate)
error: could not compile `w2_b017` (lib) due to 2 previous errors; 1 warning emitted
```
| W2-B018 | FAIL | 0 | 0 |

## W2-B018 log (tail)
```
   Compiling w2_b018 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B018)
error[E0277]: the trait bound `[wrect_t; 256]: Default` is not satisfied
   --> src/lib.rs:739:5
    |
735 | #[derive(Debug, Clone, Default, PartialEq)]
    |                        ------- in this derive macro expansion
...
739 |     pub rects: [wrect_t; 256],
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[wrect_t; 256]`
    |
    = help: the following other types implement trait `Default`:
              &[T]
              &mut [T]
              [T; 0]
              [T; 1]
              [T; 2]
              [T; 3]
              [T; 4]
              [T; 5]
            and 27 others

For more information about this error, try `rustc --explain E0277`.
error: could not compile `w2_b018` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b018` (lib) due to 1 previous error
```
| W2-B019 | PASS | 37 | 0 |
| W2-B020 | FAIL | 0 | 0 |

## W2-B020 log (tail)
```
    |
    = note: `format_cvar_value` must be defined only once in the value namespace of this module

error[E0428]: the name `default_extension` is defined multiple times
   --> src/lib.rs:693:1
    |
467 | pub fn default_extension(path: &str, extension: &str) -> String {
    | --------------------------------------------------------------- previous definition of the value `default_extension` here
...
693 | pub fn default_extension(path: &str, extension: &str) -> String {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `default_extension` redefined here
    |
    = note: `default_extension` must be defined only once in the value namespace of this module

error[E0428]: the name `logo_path` is defined multiple times
   --> src/lib.rs:706:1
    |
486 | pub fn logo_path(filename: &str) -> String {
    | ------------------------------------------ previous definition of the value `logo_path` here
...
706 | pub fn logo_path(filename: &str) -> String {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `logo_path` redefined here
    |
    = note: `logo_path` must be defined only once in the value namespace of this module

error[E0428]: the name `logo_time_advance` is defined multiple times
   --> src/lib.rs:711:1
    |
492 | pub fn logo_time_advance(cin_time: f32, realframetime: f32, logo_length: f32) -> f32 {
    | ------------------------------------------------------------------------------------ previous definition of the value `logo_time_advance` here
...
711 | pub fn logo_time_advance(cin_time: f32, realframetime: f32, logo_length: f32) -> f32 {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `logo_time_advance` redefined here
    |
    = note: `logo_time_advance` must be defined only once in the value namespace of this module

For more information about this error, try `rustc --explain E0428`.
error: could not compile `w2_b020` (lib test) due to 10 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b020` (lib) due to 10 previous errors
```
| W2-B021 | PASS | 18 | 0 |
| W2-B022 | PASS | 48 | 0 |
| W2-B023 | PASS | 27 | 0 |
| W2-B024 | FAIL | 28 | 3 |

## W2-B024 log (tail)
```
test pos_format_speed_and_vector ... ok
test plaque_gates ... ok
test screenshot_plan_mapping_and_viewsize ... ok
test rspeeds_position_and_gate ... ok
test register_textures_order_and_loading_bar_flag ... ok
test tile_clear_rects_all_sides ... ok
test size_up_down_clamp ... ok
test tile_clear_wrapper_rotation_and_fullscreen ... ok
test update_screen_routing ... ok
test vid_init_resets_and_sequence ... ok

failures:

---- begin_loading_plaque_order_and_gates stdout ----

thread 'begin_loading_plaque_order_and_gates' (200648) panicked at tests/api.rs:453:5:
assertion failed: begin_loading_plaque(&mut s, &mut h, true)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- fps_modes_min_max_avg stdout ----

thread 'fps_modes_min_max_avg' (200656) panicked at tests/api.rs:161:5:
assertion `left == right` failed
  left: "fps: ^1  60 min, ^3  60 cur, ^2  60 max | ^350.10 avg"
 right: "fps: ^1  60 min, ^3  60 cur, ^2  60 max | ^3 50.10 avg"

---- init_menu_load_failure_sets_developer stdout ----

thread 'init_menu_load_failure_sets_developer' (200659) panicked at tests/api.rs:721:5:
["msgNote \"SCR_Init()\\n\"", "cvar#scr_centertime", "cvar#cl_levelshot_name", "cvar#allow_levelshots", "cvar#scr_loading", "cvar#scr_download", "cvar#cl_testlights", "cvar#cl_envshot_size", "cvar#v_dark", "cvar#viewsize", "cmd#timerefresh", "cmd#skyname", "cmd#viewpos", "cmd#sizeup", "cmd#sizedown", "reset_lib_err", "ui_load", "warn \"can't initialize menu library:\\nboom\"", "dev=1", "crc#gfx.wad", "tex#gfx/creditsfont.fnt flags=6192", "file#gfx/creditsfont.fnt", "img#gfx/palette.lmp", "img#gfx/palette.pal", "img##valve.pal#768", "msgWarn \"CL_InstallParticlePalette: failed. Force to grayscale\\n\"", "tex#*white flags=6192", "tex#*particle flags=6192", "tex#*oldparticle flags=6192", "tex#gfx.wad/paused.lmp flags=6192", "tex#gfx.wad/lambda.lmp flags=6192", "tex#gfx.wad/backtile.lmp flags=4144", "sprite#sprites/shellchrome.spr", "init_cine", "init_netgraph", "gamma", "vgui 640x480", "menu_vidinit", "con_vidinit", "parm#-toconsole", "menu=true"]


failures:
    begin_loading_plaque_order_and_gates
    fps_modes_min_max_avg
    init_menu_load_failure_sets_developer

test result: FAILED. 28 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test api`
```
| W2-B025 | FAIL | 0 | 0 |

## W2-B025 log (tail)
```
error[E0384]: cannot assign twice to immutable variable `spot`
    --> src/lib.rs:1517:17
     |
1517 | /                 spot = [
1518 | |                     pos[0] + rng.rand_float(-0.5, 0.5) * size[0],
1519 | |                     pos[1] + rng.rand_float(-0.5, 0.5) * size[1],
1520 | |                     pos[2] + rng.rand_float(-0.5, 0.5) * size[2],
1521 | |                 ];
     | |_________________^ cannot assign twice to immutable variable
     |
help: consider making this binding mutable
     |
1515 |             let mut spot;
     |                 +++

error[E0689]: can't call method `powi` on ambiguous numeric type `{float}`
    --> src/lib.rs:3092:39
     |
3092 |         assert!((f - (250.0 / 2048.0).powi(2)).abs() < 1e-9);
     |                                       ^^^^

warning: value assigned to `use_part` is never read
    --> src/lib.rs:1779:36
     |
1779 |                 let mut use_part = false;
     |                                    ^^^^^ this value is reassigned later and never used
...
1785 |                     use_part = host.alloc_particle();
     |                     -------------------------------- `use_part` is overwritten here before the previous value is read
     |
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

Some errors have detailed explanations: E0384, E0618.
For more information about an error, try `rustc --explain E0384`.
warning: `w2_b025` (lib) generated 1 warning
error: could not compile `w2_b025` (lib) due to 2 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0384, E0618, E0689.
warning: `w2_b025` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w2_b025` (lib test) due to 3 previous errors; 1 warning emitted
```
| W2-B026 | PASS | 20 | 0 |
| W2-B027 | FAIL | 0 | 0 |

## W2-B027 log (tail)
```
1252 + #[derive(PartialEq)]
1253 | pub struct cl_user_message_t {
     |

error[E0369]: binary operation `==` cannot be applied to type `[net_request_t; 32]`
    --> src/lib.rs:1415:5
     |
1378 | #[derive(Debug, Clone, Copy, PartialEq)]
     |                              --------- in this derive macro expansion
...
1415 |     pub net_requests: [net_request_t; MAX_REQUESTS],
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
     |
note: an implementation of `PartialEq` might be missing for `net_request_t`
    --> src/lib.rs:1355:1
     |
1355 | pub struct net_request_t {
     | ^^^^^^^^^^^^^^^^^^^^^^^^ must implement `PartialEq`
help: consider annotating `net_request_t` with `#[derive(PartialEq)]`
     |
1355 + #[derive(PartialEq)]
1356 | pub struct net_request_t {
     |

Some errors have detailed explanations: E0277, E0369.
For more information about an error, try `rustc --explain E0277`.
warning: `w2_b027` (lib) generated 13 warnings (13 duplicates)
error: could not compile `w2_b027` (lib) due to 23 previous errors; 13 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: value assigned to `arr` is never read
    --> src/lib.rs:1912:13
     |
1912 |             arr[1].index = 42;
     |             ^^^^^^^^^^^^^^^^^
     |
     = help: maybe it is overwritten before being read?
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: `w2_b027` (lib test) generated 14 warnings
error: could not compile `w2_b027` (lib test) due to 23 previous errors; 14 warnings emitted
```
| W2-B028 | FAIL | 39 | 2 |

## W2-B028 log (tail)
```
test completion_via_key_console_tab ... ok
test utf_backspace_removes_multibyte ... ok
test utf_move_left_right ... ok
test utf_decoder_cp1251 ... ok
test key_console_ctrl_l_and_paging_keys ... FAILED
test key_console_enter_slash_and_active ... ok
test resize_reflows_bottom_aligned ... ok
test notify_active_lines_window ... ok
test resize_not_initialized_video_80 ... ok
test page_scroll_and_top_bottom ... ok
test notify_setters_bounds_expire_color ... ok
test message_mode_and_key_message ... ok
test run_console_animation_and_close ... ok
test toggle_console_decisions ... ok

failures:

---- buffer_append_and_newline stdout ----

thread 'buffer_append_and_newline' (201317) panicked at tests/console_tests.rs:98:5:
assertion `left == right` failed
  left: "world"
 right: ""
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- key_console_ctrl_l_and_paging_keys stdout ----

thread 'key_console_ctrl_l_and_paging_keys' (201344) panicked at tests/console_tests.rs:363:5:
assertion `left == right` failed
  left: 13111
 right: 13117


failures:
    buffer_append_and_newline
    key_console_ctrl_l_and_paging_keys

test result: FAILED. 39 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

error: test failed, to rerun pass `--test console_tests`
```
| W2-B029 | PASS | 16 | 0 |
| W2-B030 | FAIL | 51 | 1 |

## W2-B030 log (tail)
```
test tests::kbutton_two_sources_overlap ... ok
test tests::keyname_type_shape ... ok
test tests::look_filter_halves_then_converges ... ok
test tests::look_filter_off_passes_through_and_keeps_last ... ok
test tests::mouse_edges_beyond_buttons_ignored ... ok
test tests::mouse_edges_multi_and_order ... ok
test tests::mouse_edges_press_hold_release ... ok
test tests::mouse_event_blocked_states_keep_old ... ok
test tests::mouse_event_game_enginemouse_suppresses_client ... ok
test tests::mouse_event_game_warp_ignore_cycle ... ok
test tests::mouse_event_menu_emits_and_updates_old ... ok
test tests::q_isdigit_cases ... ok
test tests::scan_table_spot_checks ... ok
test tests::sensitivity_scales_linearly_with_fov ... ok
test tests::set_cursor_activates_only_in_menu ... ok
test tests::startup_variants ... ok
test tests::toggle_background_map_keeps_evdev_grab ... ok
test tests::toggle_game_to_menu_deactivates_and_ungrabs_evdev ... ok
test tests::toggle_game_touch_branch_skips_warp ... ok
test tests::toggle_menu_to_game_warps_and_grabs ... ok
test tests::toggle_same_state_is_noop ... ok
test tests::unsupported_platform_polling_is_todo - should panic ... ok

failures:

---- tests::joy_back_and_side_thresholds stdout ----

thread 'tests::joy_back_and_side_thresholds' (201802) panicked at src/lib.rs:1718:9:
assertion `left == right` failed
  left: ["-back", "-forward", "-moveleft", "-moveright", "-moveright"]
 right: ["-back", "-forward", "-moveleft", "-moveright"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::joy_back_and_side_thresholds

test result: FAILED. 51 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B031 | FAIL | 36 | 1 |

## W2-B031 log (tail)
```
test key_event_game_plain_binding ... ok
test key_event_menu_keyup_plus_still_releases ... ok
test key_event_escape_paths ... ok
test key_event_menu_printable_with_shift ... ok
test key_event_message_and_console_dispatch ... ok
test keydefs_constants ... ok
test key_event_out_of_range ... ok
test key_event_up_commands_in_console_mode ... ok
test keynum_to_string_cases ... ok
test keyname_roundtrip_spot_checks ... ok
test keynames_table_shape ... ok
test parse_key_up_commands_cases ... ok
test parse_key_down_plus_commands_cases ... FAILED
test set_binding_changed_flag ... ok
test set_binding_rules ... ok
test string_to_keynum_cases ... ok
test set_key_dest_paths ... ok
test set_key_dest_game_xashds_hacks ... ok
test string_to_keynum_hex_quirks ... ok
test unbind_f_cases ... ok
test unbindall_and_reset ... ok
test write_bindings_and_escape ... ok

failures:

---- parse_key_down_plus_commands_cases stdout ----

thread 'parse_key_down_plus_commands_cases' (202089) panicked at tests/api.rs:524:5:
assertion `left == right` failed
  left: ["+attack 241\n"]
 right: ["+attack 241\n", "", "\n"]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    parse_key_down_plus_commands_cases

test result: FAILED. 36 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test api`
```
| W2-B032 | PASS | 8 | 0 |
| W2-B033 | PASS | 20 | 0 |
| W2-B034 | PASS | 8 | 0 |
| W2-B035 | FAIL | 0 | 0 |

## W2-B035 log (tail)
```
   Compiling w2_b035 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B035)
error: expected identifier, found keyword `let`
   --> src/lib.rs:831:13
    |
830 |         while self.cpa_blockoffset as u64 + self.cpa_dst_used as u64 < offset as u64 {
    |                                                                                  --- while parsing this struct
831 |             let conv = match conv { Some(c) => c, None => return false };
    |             ^^^ expected identifier, found keyword

error: expected one of `,`, `:`, or `}`, found `)`
   --> src/lib.rs:834:64
    |
830 |         while self.cpa_blockoffset as u64 + self.cpa_dst_used as u64 < offset as u64 {
    |                                                                                  --- while parsing this struct
...
834 |             self.read_and_convert_block(self.cpa_blocknum, conv);
    |                                                                ^ expected one of `,`, `:`, or `}`

error: `<` is interpreted as a start of generic arguments for `u64`, not a comparison
   --> src/lib.rs:830:70
    |
830 |         while self.cpa_blockoffset as u64 + self.cpa_dst_used as u64 < offset as u64 {
    |                                                                      ^ --------- interpreted as generic arguments
    |                                                                      |
    |                                                                      not interpreted as comparison
    |
help: try comparing the cast value
    |
830 |         while self.cpa_blockoffset as u64 + (self.cpa_dst_used as u64) < offset as u64 {
    |                                             +                        +

error: could not compile `w2_b035` (lib test) due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b035` (lib) due to 3 previous errors
```
| W2-B036 | PASS | 16 | 0 |
| W2-B037 | PASS | 19 | 0 |
| W2-B038 | PASS | 19 | 0 |
| W2-B039 | FAIL | 37 | 4 |

## W2-B039 log (tail)
```

failures:

---- add_filter_text_drops_localonly stdout ----

thread 'add_filter_text_drops_localonly' (203889) panicked at tests/core.rs:386:5:
assertion `left == right` failed
  left: 3
 right: 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- if_not_equal_and_ge_le_quirks stdout ----

thread 'if_not_equal_and_ge_le_quirks' (203912) panicked at tests/core.rs:515:5:
assertion failed: !run(&mut s, "if 4 >= 4")

---- stuffcmds_builds_from_host_argv_once stdout ----

thread 'stuffcmds_builds_from_host_argv_once' (203921) panicked at tests/core.rs:539:5:
assertion `left == right` failed
  left: "map c1a0 \"dark city\"\necho hi +5bad\n"
 right: "map c1a0 \"dark city\"\necho hi\n"

---- tokenize_quotes stdout ----

thread 'tokenize_quotes' (203927) panicked at tests/core.rs:58:5:
assertion `left == right` failed
  left: ["say", "a\\\" b"]
 right: ["say", "a\\", "b"]


failures:
    add_filter_text_drops_localonly
    if_not_equal_and_ge_le_quirks
    stuffcmds_builds_from_host_argv_once
    tokenize_quotes

test result: FAILED. 37 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test core`
```
| W2-B040 | PASS | 6 | 0 |
| W2-B041 | PASS | 18 | 0 |
| W2-B042 | PASS | 13 | 0 |
| W2-B043 | PASS | 13 | 0 |
| W2-B044 | FAIL | 0 | 0 |

## W2-B044 log (tail)
```
     |     -------------   ^^^^^^^^^^^ expected `f32`, found `i32`
     |     |
     |     expected due to the type of this binding
     |
help: you can convert an `i32` to an `f32`, producing the floating point representation of the integer, rounded if necessary
     |
1229 |     model.maxs[1] = (bounds0 / 2) as f32;
     |                     +           ++++++++

error[E0308]: mismatched types
    --> src/lib.rs:1230:21
     |
1230 |     model.mins[2] = -bounds1 / 2;
     |     -------------   ^^^^^^^^^^^^ expected `f32`, found `i32`
     |     |
     |     expected due to the type of this binding
     |
help: you can convert an `i32` to an `f32`, producing the floating point representation of the integer, rounded if necessary
     |
1230 |     model.mins[2] = (-bounds1 / 2) as f32;
     |                     +            ++++++++

error[E0308]: mismatched types
    --> src/lib.rs:1231:21
     |
1231 |     model.maxs[2] = bounds1 / 2;
     |     -------------   ^^^^^^^^^^^ expected `f32`, found `i32`
     |     |
     |     expected due to the type of this binding
     |
help: you can convert an `i32` to an `f32`, producing the floating point representation of the integer, rounded if necessary
     |
1231 |     model.maxs[2] = (bounds1 / 2) as f32;
     |                     +           ++++++++

Some errors have detailed explanations: E0277, E0308.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w2_b044` (lib test) due to 8 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b044` (lib) due to 8 previous errors
```
| W2-B045 | FAIL | 8 | 2 |

## W2-B045 log (tail)
```
warning: `w2_b045` (lib) generated 4 warnings (2 duplicates) (run `cargo fix --lib -p w2_b045` to apply 1 suggestion)
warning: `w2_b045` (lib test) generated 4 warnings (2 duplicates)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.56s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w2_b045-b35565d20bd01455)

running 10 tests
test tests::buffer_refill_across_2048 ... ok
test tests::nasty_and_paths ... ok
test tests::pak_errors ... ok
test tests::pattern_match ... FAILED
test tests::pak_sorted_search_and_read ... FAILED
test tests::wad_parse_find_hint_read ... ok
test tests::load_file_wad_fallback_and_search_wad ... ok
test tests::wad_star_and_rawdata_conversion ... ok
test tests::wad_create_roundtrip ... ok
test tests::host_write_read_and_gamedir_priority ... ok

failures:

---- tests::pattern_match stdout ----

thread 'tests::pattern_match' (205272) panicked at src/lib.rs:2004:9:
assertion failed: matchpattern_with_separator("a/b", "*b", false, "/", true)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::pak_sorted_search_and_read stdout ----

thread 'tests::pak_sorted_search_and_read' (205271) panicked at src/lib.rs:1920:9:
assertion `left == right` failed
  left: 1
 right: 2


failures:
    tests::pak_sorted_search_and_read
    tests::pattern_match

test result: FAILED. 8 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B046 | PASS | 0 | 0 |
| W2-B047 | FAIL | 0 | 0 |

## W2-B047 log (tail)
```
   --> src/lib.rs:149:5
    |
147 | #[derive(Debug, Clone, PartialEq, Eq, Default)]
    |                                       ------- in this derive macro expansion
148 | pub struct Resource {
149 |     pub sz_file_name: [u8; 64],
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[u8; 64]`
    |
    = help: the following other types implement trait `Default`:
              &[T]
              &mut [T]
              [T; 0]
              [T; 1]
              [T; 2]
              [T; 3]
              [T; 4]
              [T; 5]
            and 27 others

Some errors have detailed explanations: E0106, E0277.
For more information about an error, try `rustc --explain E0106`.
error: could not compile `w2_b047` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
error[E0308]: mismatched types
    --> src/lib.rs:1218:33
     |
1218 |         e[0..8].copy_from_slice(b"decals\0\0"[..8]); // placeholder overwritten next
     |                 --------------- ^^^^^^^^^^^^^^^^^^ expected `&[u8]`, found `[u8]`
     |                 |
     |                 arguments to this method are incorrect
     |
note: method defined here
    --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/slice/mod.rs:4321:17
help: consider borrowing here
     |
1218 |         e[0..8].copy_from_slice(&b"decals\0\0"[..8]); // placeholder overwritten next
     |                                 +

Some errors have detailed explanations: E0106, E0277, E0308.
error: could not compile `w2_b047` (lib test) due to 3 previous errors
```
| W2-B048 | FAIL | 0 | 0 |

## W2-B048 log (tail)
```
   Compiling w2_b048 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B048)
error[E0277]: the `?` operator can only be used in a method that returns `Result` or `Option` (or another type that implements `FromResidual`)
   --> src/lib.rs:259:48
    |
258 |     fn list_dir(&self, prefix: &str) -> Vec<String> {
    |     ----------------------------------------------- this function should return `Result` or `Option` to accept `?`
259 |         let rd = std::fs::read_dir(prefix).ok()?;
    |                                                ^ cannot use the `?` operator in a method that returns `Vec<String>`

For more information about this error, try `rustc --explain E0277`.
error: could not compile `w2_b048` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b048` (lib) due to 1 previous error
```
| W2-B049 | PASS | 13 | 0 |
| W2-B050 | FAIL | 0 | 0 |

## W2-B050 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B050/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B051 | FAIL | 11 | 2 |

## W2-B051 log (tail)
```
running 13 tests
test tests::add_master_dedup_except_tail_quirk ... ok
test tests::add_master_truncates_to_255 ... ok
test tests::heartbeat_and_shutdown_exact_bytes ... ok
test tests::list_masters_format_and_clear ... ok
test tests::load_and_save_roundtrip ... ok
test tests::load_trailing_master_adds_empty_quirk ... ok
test tests::scan_request_exact_bytes ... ok
test tests::scan_request_rejects_bad_values_like_infostring ... ok
test tests::send_to_masters_empty_list_no_wait ... ok
test tests::send_to_masters_wait_and_sent_flags ... ok
test tests::serverlist_entries_parse_and_terminator ... FAILED
test tests::serverlist_reply_datagram ... FAILED
test tests::token_rules ... ok

failures:

---- tests::serverlist_entries_parse_and_terminator stdout ----

thread 'tests::serverlist_entries_parse_and_terminator' (206053) panicked at src/lib.rs:695:9:
assertion `left == right` failed
  left: 27038
 right: 27015
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::serverlist_reply_datagram stdout ----

thread 'tests::serverlist_reply_datagram' (206054) panicked at src/lib.rs:708:9:
assertion `left == right` failed
  left: 27038
 right: 27015


failures:
    tests::serverlist_entries_parse_and_terminator
    tests::serverlist_reply_datagram

test result: FAILED. 11 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B052 | PASS | 5 | 0 |
| W2-B053 | FAIL | 0 | 0 |

## W2-B053 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B053/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B054 | FAIL | 0 | 0 |

## W2-B054 log (tail)
```
612 |         28 | Q1BSP_VERSION as u32 | HLBSP_VERSION as u32 | XTBSP_VERSION as u32 => ModType::Brush,
    |                                                            ^^^^^^^^^^^^^^^^^^^^ not a pattern
    |
    = note: arbitrary expressions are not allowed in patterns: <https://doc.rust-lang.org/book/ch19-00-patterns.html>
help: consider moving the expression to a match arm guard
    |
612 -         28 | Q1BSP_VERSION as u32 | HLBSP_VERSION as u32 | XTBSP_VERSION as u32 => ModType::Brush,
612 +         28 | Q1BSP_VERSION as u32 | HLBSP_VERSION as u32 | val if val == XTBSP_VERSION as u32 => ModType::Brush,
    |
help: consider extracting the expression into a `const`
    |
608 +     const VAL: /* Type */ = XTBSP_VERSION as u32;
609 |     match magic {
610 |         IDSTUDIOHEADER => ModType::Studio,
611 |         IDSPRITEHEADER => ModType::Sprite,
612 |         IDALIASHEADER => ModType::Alias,
613 ~         28 | Q1BSP_VERSION as u32 | HLBSP_VERSION as u32 | VAL => ModType::Brush,
    |

error[E0425]: cannot find type `ModelKind` in this scope
   --> src/lib.rs:209:28
    |
209 |     ExternalLoader { kind: ModelKind },
    |                            ^^^^^^^^^ not found in this scope

error[E0599]: the method `concat` exists for array `[u32; 3]`, but its trait bounds were not satisfied
    --> src/lib.rs:1919:44
     |
1919 |             m.extend_from_slice(&[0u32; 3].concat());
     |                                            ^^^^^^ method cannot be called on `[u32; 3]` due to unsatisfied trait bounds
     |
     = note: the following trait bounds were not satisfied:
             `[u32]: Concat<_>`

For more information about this error, try `rustc --explain E0425`.
error: could not compile `w2_b054` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0425, E0599.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `w2_b054` (lib test) due to 5 previous errors
```
| W2-B055 | FAIL | 0 | 0 |

## W2-B055 log (tail)
```
2015 |                 let _ = b.process(&b.remote_address, &pkt, now);
     |                         ^^-------^-----------------^^^^^^^^^^^^
     |                         | |       |
     |                         | |       immutable borrow occurs here
     |                         | immutable borrow later used by call
     |                         mutable borrow occurs here

error[E0502]: cannot borrow `*a` as mutable because it is also borrowed as immutable
    --> src/lib.rs:2022:25
     |
2022 |                 let _ = a.process(&a.remote_address, &pkt, now + 0.001);
     |                         ^^-------^-----------------^^^^^^^^^^^^^^^^^^^^
     |                         | |       |
     |                         | |       immutable borrow occurs here
     |                         | immutable borrow later used by call
     |                         mutable borrow occurs here

error[E0502]: cannot borrow `b` as mutable because it is also borrowed as immutable
    --> src/lib.rs:2102:17
     |
2102 |         let r = b.process(&b.remote_address, &pkt, 1.0);
     |                 ^^-------^-----------------^^^^^^^^^^^^
     |                 | |       |
     |                 | |       immutable borrow occurs here
     |                 | immutable borrow later used by call
     |                 mutable borrow occurs here

error[E0502]: cannot borrow `b` as mutable because it is also borrowed as immutable
    --> src/lib.rs:2201:17
     |
2201 |         let _ = b.process(&b.remote_address, &pkt, 10.0);
     |                 ^^-------^-----------------^^^^^^^^^^^^^
     |                 | |       |
     |                 | |       immutable borrow occurs here
     |                 | immutable borrow later used by call
     |                 mutable borrow occurs here

For more information about this error, try `rustc --explain E0502`.
error: could not compile `w2_b055` (lib test) due to 17 previous errors
warning: build failed, waiting for other jobs to finish...
```
| W2-B056 | FAIL | 0 | 0 |

## W2-B056 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B056/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B058 | PASS | 17 | 0 |
| W2-B059 | FAIL | 0 | 0 |

## W2-B059 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B059/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B060 | FAIL | 23 | 1 |

## W2-B060 log (tail)
```
test tests::crlf_text_keeps_carriage_return ... ok
test tests::directive_inside_text_is_literal ... ok
test tests::directives_apply_and_persist ... ok
test tests::empty_and_unterminated_inputs ... ok
test tests::empty_message_text_quirk ... ok
test tests::find_title_is_case_insensitive ... ok
test tests::full_parse_two_messages_cumulative_parms ... ok
test tests::load_titles_from_memory_fs ... ok
test tests::log_level_codes_match_c_enum ... ok
test tests::long_line_is_split_into_511_byte_chunks ... ok
test tests::mem_fgets_chunking ... FAILED
test tests::parse_floats_skips_first_token_and_zero_fills ... ok
test tests::q_atof_rules ... ok
test tests::skip_helpers ... ok
test tests::stray_name_line_is_overwritten ... ok
test tests::std_fs_adapter_roundtrip ... ok
test tests::token_prefix_matching ... ok
test tests::name_heap_overflow_aborts ... ok
test tests::trim_space_rules ... ok
test tests::unexpected_close_brace_aborts_and_keeps_old_titles ... ok
test tests::unexpected_open_brace_in_text_aborts ... ok
test tests::too_many_messages_breaks_at_max ... ok

failures:

---- tests::mem_fgets_chunking stdout ----

thread 'tests::mem_fgets_chunking' (206896) panicked at src/lib.rs:1107:9:
assertion `left == right` failed
  left: Some([10])
 right: Some([10, 99])
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::mem_fgets_chunking

test result: FAILED. 23 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B061 | FAIL | 0 | 0 |

## W2-B061 log (tail)
```
    |        ^         ------  ------
help: use a float literal
    |
988 |             clip_maxs: v(0.0; 3.0),
    |                                ++
help: provide the argument
    |
988 -             clip_maxs: v(0.0; 3),
988 +             clip_maxs: v(0.0, /* f32 */, /* f32 */),
    |

error[E0061]: this function takes 3 arguments but 2 arguments were supplied
   --> src/lib.rs:997:62
    |
997 |         assert_eq!(hull.hull_point_contents(CONTENTS_WATER, &v(0.0; 3)), CONTENTS_WATER);
    |                                                              ^--------
    |                                                               |     |
    |                                                               |     expected `f32`, found integer
    |                                                               argument #3 of type `f32` is missing
    |
note: function defined here
   --> src/lib.rs:781:8
    |
781 |     fn v(x: f32, y: f32, z: f32) -> vec3_t {
    |        ^         ------  ------
help: use a float literal
    |
997 |         assert_eq!(hull.hull_point_contents(CONTENTS_WATER, &v(0.0; 3.0)), CONTENTS_WATER);
    |                                                                      ++
help: provide the argument
    |
997 -         assert_eq!(hull.hull_point_contents(CONTENTS_WATER, &v(0.0; 3)), CONTENTS_WATER);
997 +         assert_eq!(hull.hull_point_contents(CONTENTS_WATER, &v(0.0, /* f32 */, /* f32 */)), CONTENTS_WATER);
    |

error: could not compile `w2_b061` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0061, E0282, E0308.
For more information about an error, try `rustc --explain E0061`.
error: could not compile `w2_b061` (lib test) due to 8 previous errors
```
| W2-B062 | PASS | 15 | 0 |
| W2-B065 | FAIL | 0 | 0 |

## W2-B065 log (tail)
```
   Compiling w2_b065 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B065)
error[E0753]: expected outer doc comment
    --> src/lib.rs:1599:1
     |
1599 |   //! как в C, они остаются зарегистрированы при dedicated).
     |   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
1600 | / pub const KILL_OPERATOR_COMMANDS_ALWAYS: &[&str] = &[
1601 | |     "heartbeat",
1602 | |     "kick",
1603 | |     "status",
...    |
1619 | |     "sendreconnect",
1620 | | ];
     | |__- the inner doc comment doesn't annotate this constant item
     |
help: to annotate the constant item, change the doc comment from inner to outer style
     |
1599 - //! как в C, они остаются зарегистрированы при dedicated).
1599 + /// как в C, они остаются зарегистрированы при dedicated).
     |

For more information about this error, try `rustc --explain E0753`.
error: could not compile `w2_b065` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b065` (lib test) due to 1 previous error
```
| W2-B066 | PASS | 23 | 0 |
| W2-B067 | FAIL | 0 | 0 |

## W2-B067 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B067/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B068 | FAIL | 0 | 0 |

## W2-B068 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B068/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B070 | FAIL | 0 | 0 |

## W2-B070 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B070/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W2-B071 | PASS | 33 | 0 |
| W2-B073 | FAIL | 21 | 3 |

## W2-B073 log (tail)
```
test tests::step_direction_fly_links_always ... ok
test tests::vec_to_yaw_truncates_and_wraps ... ok
test tests::water_move_drowning_pain_and_breathing ... FAILED
test tests::water_move_lava_slime_enter_and_drag ... ok
test tests::water_move_leave_water_sound_and_flag ... ok
test tests::water_move_noclip_and_dead_monster ... ok

failures:

---- tests::anglemod_matches_c stdout ----

thread 'tests::anglemod_matches_c' (207929) panicked at src/lib.rs:987:9:
assertion `left == right` failed
  left: 4.9987793
 right: 5.0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::move_to_origin_normal_and_strafe stdout ----

thread 'tests::move_to_origin_normal_and_strafe' (207944) panicked at src/lib.rs:1235:9:
assertion `left == right` failed
  left: [5.9999995, 7.9999995, 18.0]
 right: [6.0, 8.0, 18.0]

---- tests::water_move_drowning_pain_and_breathing stdout ----

thread 'tests::water_move_drowning_pain_and_breathing' (207949) panicked at src/lib.rs:1337:9:
assertion `left == right` failed
  left: 0.0
 right: 17.0


failures:
    tests::anglemod_matches_c
    tests::move_to_origin_normal_and_strafe
    tests::water_move_drowning_pain_and_breathing

test result: FAILED. 21 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B074 | FAIL | 0 | 0 |

## W2-B074 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W2-B074/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W3-B005 | PASS | 12 | 0 |
| W3-B007 | PASS | 15 | 0 |
| W3-B008 | PASS | 2 | 0 |
| W3-B009 | PASS | 0 | 0 |
| W3-B011 | PASS | 10 | 0 |
| W3-B013 | FAIL | 0 | 0 |

## W3-B013 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W3-B013/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W3-B016 | FAIL | 24 | 2 |

## W3-B016 log (tail)
```
test calc_fov_narrower_height_gives_smaller_y ... ok
test concat_identity ... ok
test concat_translate_after_scale_applies_to_out ... ok
test concat_translate_rotate_scale3_on_identity ... ok
test concat_translations_add ... ok
test copy_macro_helper ... ok
test create_modelview_entries ... ok
test create_ortho_entries ... ok
test create_projection_entries ... ok
test create_projection_offset_terms ... ok
test create_rotate_90_about_z ... ok
test create_rotate_nonnormalized_axis_same_as_normalized ... ok
test create_rotate_zero_angle_is_identity ... ok
test create_translate_scale_entries ... ok
test deg_rad_roundtrip_and_constants ... ok
test create_rotate_zero_axis_quirk ... ok
test to_from_array_gl_roundtrip_and_order ... ok
test vec3_struct_and_alias ... ok

failures:

---- calc_fov_bad_values_clamped_to_90 stdout ----

thread 'calc_fov_bad_values_clamped_to_90' (208858) panicked at tests/port.rs:59:9:
bad=0 fov_y=76.292046
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- calc_fov_square_is_90 stdout ----

thread 'calc_fov_square_is_90' (208862) panicked at tests/port.rs:39:5:
fov_y=76.292046


failures:
    calc_fov_bad_values_clamped_to_90
    calc_fov_square_is_90

test result: FAILED. 24 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test port`
```
| W3-B018 | FAIL | 0 | 0 |

## W3-B018 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W3-B018/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W3-B022 | PASS | 2 | 0 |
| W3-B024 | PASS | 5 | 0 |
| W3-B025 | FAIL | 0 | 0 |

## W3-B025 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W3-B025/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```
| W3-B032 | FAIL | 0 | 0 |

## W3-B032 log (tail)
```
   Compiling w3_b032 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B032)
error: expected `;`, found `viability`
   --> src/lib.rs:271:41
    |
271 |             self.mouths.get_mut(&entnum)
    |                                         ^ help: add `;` here
272 |         viability: None
    |         --------- unexpected token

error: expected identifier, found `:`
   --> src/lib.rs:272:18
    |
272 |         viability: None
    |                  ^ expected identifier

error: could not compile `w3_b032` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b032` (lib test) due to 2 previous errors
```
| W3-B034 | PASS | 12 | 0 |
| W3-B039 | FAIL | 0 | 0 |

## W3-B039 log (tail)
```
error: failed to parse manifest at `/home/heratxd/dev/xash3drust/batches/W3-B039/Cargo.toml`

Caused by:
  no targets specified in the manifest
  either src/lib.rs, src/main.rs, a [lib] section, or [[bin]] section must be present
```

TOTAL: pass=119 fail=36
