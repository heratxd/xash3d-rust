# Batch test report
date: 2026-12-12T20:25:04+03:00

| batch | result | passed | failed |
|---|---|---:|---:|
| W0-B001 | PASS | 5 | 0 |
| W0-B002 | PASS | 12 | 0 |
| W0-B003 | PASS | 4 | 0 |
| W0-B004 | FAIL | 15 | 1 |

## W0-B004 log (tail)
```
   Compiling w0_b004 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W0-B004)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.23s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w0_b004-a9c1ef555aafa5eb)

running 16 tests
test tests::angle_matrices ... ok
test tests::angle_between ... ok
test tests::angle_vectors_basis ... ok
test tests::anglemod_values ... ok
test tests::basic_vector_ops ... ok
test tests::box_on_plane_side_cases ... ok
test tests::angle_vectors_transpose_values ... ok
test tests::concat_and_transform ... ok
test tests::constants_and_types ... ok
test tests::invert_matrix_values ... ok
test tests::normalize_and_interpolate_angles ... ok
test tests::is_nan_semantics ... ok
test tests::normalize_semantics ... ok
test tests::out_param_wrappers_aliasing ... ok
test tests::vector_matrix_cases ... ok
test tests::vector_angles_cases ... FAILED

failures:

---- tests::vector_angles_cases stdout ----

thread 'tests::vector_angles_cases' (416993) panicked at src/lib.rs:964:9:
got Vec3 { x: 340.0, y: 70.0, z: 0.0 } expected approx Vec3 { x: 20.0, y: 70.0, z: 0.0 }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::vector_angles_cases

test result: FAILED. 15 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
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
| W1-B042 | FAIL | 0 | 0 |

## W1-B042 log (tail)
```
   Compiling w1_b042 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W1-B042)
error[E0502]: cannot borrow `data` as immutable because it is also borrowed as mutable
  --> examples/dbg.rs:22:54
   |
20 |     let mut bf = Sizebuf::new(&mut data, None);
   |                               --------- mutable borrow occurs here
21 |     st.MSG_WriteClientData(&mut bf, &from, &to, 10.0);
22 |     println!("bits={} bytes={:02x?}", bf.i_cur_bit, &data[..8]);
   |                                                      ^^^^ immutable borrow occurs here
23 |     bf.BF_SeekToBit(0);
   |     -- mutable borrow later used here

For more information about this error, try `rustc --explain E0502`.
error: could not compile `w1_b042` (example "dbg") due to 1 previous error
warning: build failed, waiting for other jobs to finish...
```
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
| W2-B017 | FAIL | 43 | 7 |

## W2-B017 log (tail)
```
---- delta_entity_unchanged_copy stdout ----

thread 'delta_entity_unchanged_copy' (421400) panicked at tests/frame.rs:1170:5:
assertion `left == right` failed
  left: 0
 right: 1

---- flush_entity_packet_discards_and_invalidates stdout ----

thread 'flush_entity_packet_discards_and_invalidates' (421406) panicked at tests/frame.rs:1247:5:
assertion failed: !cl.frames[0].valid

---- interpolate_model_equal_times_copies_newer stdout ----

thread 'interpolate_model_equal_times_copies_newer' (421409) panicked at tests/frame.rs:537:5:
assertion failed: interpolate_model(&mut e, &cl.frame_view())

---- interpolate_model_midpoint_and_too_early stdout ----

thread 'interpolate_model_midpoint_and_too_early' (421411) panicked at tests/frame.rs:444:5:
assertion failed: interpolate_model(&mut e, &cl.frame_view())

---- update_entity_fields_slerp_step_ground_platform stdout ----

thread 'update_entity_fields_slerp_step_ground_platform' (421432) panicked at tests/frame.rs:829:5:
assertion failed: !update_entity_fields(&mut e, &view, &hooks)


failures:
    delta_entity_newent_and_nointerp_prevstate
    delta_entity_unchanged_copy
    find_interpolation_updates_cases
    flush_entity_packet_discards_and_invalidates
    interpolate_model_equal_times_copies_newer
    interpolate_model_midpoint_and_too_early
    update_entity_fields_slerp_step_ground_platform

test result: FAILED. 43 passed; 7 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

error: test failed, to rerun pass `--test frame`
```
| W2-B018 | PASS | 0 | 0 |
| W2-B019 | PASS | 37 | 0 |
| W2-B020 | PASS | 19 | 0 |
| W2-B021 | PASS | 18 | 0 |
| W2-B022 | PASS | 48 | 0 |
| W2-B023 | PASS | 27 | 0 |
| W2-B024 | PASS | 31 | 0 |
| W2-B025 | PASS | 15 | 0 |
| W2-B026 | PASS | 20 | 0 |
| W2-B027 | FAIL | 13 | 1 |

## W2-B027 log (tail)
```

running 10 tests
test tests::cl_edict_num_bounds ... ok
test tests::consts_match_c ... ok
test tests::cl_update_backup_default ... ok
test tests::enums_match_c ... ok
test tests::frame_and_predicted_layout ... ok
test tests::dep_sizes_match_c ... ok
test tests::large_sizes_only_no_stack_instantiation ... ok
test tests::large_struct_offsets_only ... ok
test tests::small_defaults_zeroed ... ok
test tests::small_struct_sizes_and_offsets ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/smoke.rs (/tmp/opencode/batch-target/debug/deps/smoke-256e79bab2b6f635)

running 4 tests
test consts_and_enums ... ok
test defaults ... ok
test small_sizes ... ok
test large_structs_sizes_only ... FAILED

failures:

---- large_structs_sizes_only stdout ----

thread 'large_structs_sizes_only' (423221) panicked at tests/smoke.rs:44:5:
assertion `left == right` failed
  left: 3731884
 right: 3731888
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    large_structs_sizes_only

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--test smoke`
```
| W2-B028 | PASS | 41 | 0 |
| W2-B029 | PASS | 16 | 0 |
| W2-B030 | PASS | 56 | 0 |
| W2-B031 | PASS | 37 | 0 |
| W2-B032 | PASS | 8 | 0 |
| W2-B033 | PASS | 20 | 0 |
| W2-B034 | PASS | 8 | 0 |
| W2-B035 | PASS | 26 | 0 |
| W2-B036 | PASS | 16 | 0 |
| W2-B037 | PASS | 19 | 0 |
| W2-B038 | PASS | 19 | 0 |
| W2-B039 | PASS | 41 | 0 |
| W2-B040 | PASS | 6 | 0 |
| W2-B041 | PASS | 18 | 0 |
| W2-B042 | PASS | 13 | 0 |
| W2-B043 | PASS | 13 | 0 |
| W2-B044 | PASS | 23 | 0 |
| W2-B045 | PASS | 10 | 0 |
| W2-B046 | FAIL | 30 | 2 |

## W2-B046 log (tail)
```
test tests::map_design_error_fatal_toggle ... ok
test tests::print_engine_features_bits ... ok
test tests::host_main_reaches_frame_loop ... ok
test tests::restart_ambient_sounds_filters_and_restarts ... ok
test tests::mem_stats_and_minimize_and_clear ... ok
test tests::restart_decals_custom_and_studio_branches ... ok
test tests::init_common_decisions_and_hook_order ... ok
test tests::init_decals_registers_search_results ... ok
test tests::userconfigd_queues_execs ... ok
test tests::server_state_roundtrip_via_cvar ... ok
test tests::shutdown_normal_errfatal_and_idempotent ... ok
test tests::instance_rodir_and_slash_helpers ... ok
test tests::shutdown_server_only_when_active ... ok
test tests::run_frame_deltas_and_zero_clock_quirk ... ok
test tests::local_game_client_combos ... ok
test tests::register_decal_slots_and_overflow ... ok

failures:

---- tests::filter_time_framerate_local_game_quirks stdout ----

thread 'tests::filter_time_framerate_local_game_quirks' (425935) panicked at src/lib.rs:2104:9:
realframetime всегда clamped delta
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::filter_time_fps_reject_accumulates_debt stdout ----

thread 'tests::filter_time_fps_reject_accumulates_debt' (425934) panicked at src/lib.rs:2066:9:
assertion `left == right` failed
  left: 0.0010000000474974513
 right: 0.001


failures:
    tests::filter_time_fps_reject_accumulates_debt
    tests::filter_time_framerate_local_game_quirks

test result: FAILED. 30 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

error: test failed, to rerun pass `--lib`
```
| W2-B047 | PASS | 16 | 0 |
| W2-B048 | PASS | 22 | 0 |
| W2-B049 | PASS | 13 | 0 |
| W2-B050 | FAIL | 18 | 4 |

## W2-B050 log (tail)
```
test tests::cache_unix_dll_loader_branch ... FAILED
test tests::cache_unix_finder_none_direct_fail_and_custom_loader_reject ... ok

failures:

---- tests::disk_finder_and_make_user stdout ----

thread 'tests::disk_finder_and_make_user' (427050) panicked at src/lib.rs:2717:9:
assertion `left == right` failed
  left: "client.dll"
 right: "/tmp/w2b050_finder_test/client.dll"
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::relocations_and_protection stdout ----

thread 'tests::relocations_and_protection' (427060) panicked at src/lib.rs:2491:9:
assertion `left == right` failed
  left: 4196
 right: 4352

---- tests::cache_win32_encrypted_and_host_crashed stdout ----

thread 'tests::cache_win32_encrypted_and_host_crashed' (427048) panicked at src/lib.rs:2682:9:
assertion failed: cache.messages.iter().any(|m| m.contains("hold client.dll for debugging"))

---- tests::cache_unix_dll_loader_branch stdout ----

thread 'tests::cache_unix_dll_loader_branch' (427044) panicked at src/lib.rs:2587:9:
assertion failed: com_get_library_error().contains("Library client.dll is encrypted. Cannot load")


failures:
    tests::cache_unix_dll_loader_branch
    tests::cache_win32_encrypted_and_host_crashed
    tests::disk_finder_and_make_user
    tests::relocations_and_protection

test result: FAILED. 18 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

error: test failed, to rerun pass `--lib`
```
| W2-B051 | FAIL | 11 | 2 |

## W2-B051 log (tail)
```
running 13 tests
test tests::heartbeat_and_shutdown_exact_bytes ... ok
test tests::add_master_dedup_except_tail_quirk ... ok
test tests::add_master_truncates_to_255 ... ok
test tests::scan_request_exact_bytes ... ok
test tests::scan_request_rejects_bad_values_like_infostring ... ok
test tests::load_and_save_roundtrip ... ok
test tests::list_masters_format_and_clear ... ok
test tests::send_to_masters_wait_and_sent_flags ... ok
test tests::token_rules ... ok
test tests::load_trailing_master_adds_empty_quirk ... ok
test tests::serverlist_reply_datagram ... FAILED
test tests::serverlist_entries_parse_and_terminator ... FAILED
test tests::send_to_masters_empty_list_no_wait ... ok

failures:

---- tests::serverlist_reply_datagram stdout ----

thread 'tests::serverlist_reply_datagram' (427102) panicked at src/lib.rs:708:9:
assertion `left == right` failed
  left: 27038
 right: 27015
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::serverlist_entries_parse_and_terminator stdout ----

thread 'tests::serverlist_entries_parse_and_terminator' (427101) panicked at src/lib.rs:695:9:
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
     |

warning: unnecessary parentheses around assigned value
    --> src/lib.rs:1193:25
     |
1193 |         let mut pitch = (forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI);
     |                         ^                                                    ^
     |
help: remove these parentheses
     |
1193 -         let mut pitch = (forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI);
1193 +         let mut pitch = forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI;
     |

warning: variable does not need to be mutable
   --> src/lib.rs:479:9
    |
479 |     let mut i32f = |buf: &[u8], o: &mut usize| -> Result<i32, StudioError> {
    |         ----^^^^
    |         |
    |         help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

error[E0506]: cannot assign to `buf[_]` because it is borrowed
    --> src/lib.rs:2351:9
     |
2350 |         let b = slice_at(buf, off, 2)?;
     |                          --- `buf[_]` is borrowed here
2351 |         buf[off] = b[1];
     |         ^^^^^^^^^^^^^^^ `buf[_]` is assigned to here but it was already borrowed
2352 |         buf[off + 1] = b[0];
     |                        ---- borrow later used here

For more information about this error, try `rustc --explain E0506`.
warning: `w2_b053` (lib) generated 3 warnings
error: could not compile `w2_b053` (lib) due to 2 previous errors; 3 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w2_b053` (lib test) generated 3 warnings (3 duplicates)
error: could not compile `w2_b053` (lib test) due to 2 previous errors; 3 warnings emitted
```
| W2-B054 | PASS | 13 | 0 |
| W2-B055 | FAIL | 18 | 1 |

## W2-B055 log (tail)
```
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w2_b055-282ac43f031b5805)

running 19 tests
test tests::choke_can_packet_and_cleartime ... ok
test tests::dropped_packets_counted ... ok
test tests::duplicate_and_stale_and_wrong_address_dropped ... ok
test tests::empty_reliable_and_empty_unreliable_still_sends_packet ... ok
test tests::fragid_roundtrip ... ok
test tests::netsplit_roundtrip_out_of_order_and_dup ... ok
test tests::flow_accounting_advances ... ok
test tests::netadr_compare_semantics ... ok
test tests::out_of_band_is_connectionless ... ok
test tests::normal_fragments_roundtrip ... ok
test tests::reliable_plus_unreliable_in_one_packet ... ok
test tests::reliable_ack_clears_buffer_and_toggles ... ok
test tests::progress_and_receive_via_transport_trait ... ok
test tests::setup_defaults ... ok
test tests::file_fragments_roundtrip_and_path_rejection ... ok
test tests::sizebuf_bit_semantics ... FAILED
test tests::resend_detected_after_higher_ack_without_reliable ... ok
test tests::unreliable_roundtrip_and_ack_fields ... ok
test tests::split_channel_uses_netsplit_when_oversized ... ok

failures:

---- tests::sizebuf_bit_semantics stdout ----

thread 'tests::sizebuf_bit_semantics' (427781) panicked at src/lib.rs:2199:9:
assertion `left == right` failed
  left: [65, 66, 67, 67]
 right: [65, 67, 67]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::sizebuf_bit_semantics

test result: FAILED. 18 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B056 | FAIL | 0 | 0 |

## W2-B056 log (tail)
```
...
385 |         10093 => "WSANOTINITIALISED",
386 ~         VAL => "WSAECONNRESET",
    |

error[E0308]: `match` arms have incompatible types
   --> src/lib.rs:628:17
    |
624 |           let cache = match cache {
    |                       ----------- `match` arms have incompatible types
625 |               Some(c) => c,
    |                          - this is found to be of type `&mut NsResolveCache`
...
628 | /                 match resolver.resolve_ipv4(&host) {
629 | |                     Some(v) => v,
630 | |                     None => return SockaddrResult::Failed,
631 | |                 }
    | |_________________^ expected `&mut NsResolveCache`, found `[u8; 4]`

error[E0369]: cannot add `&str` to `&str`
    --> src/lib.rs:3346:64
     |
3346 |         assert!(lines[0].contains("http://example.test:80//dl" + "a.bsp"));
     |                                   ---------------------------- ^ ------- &str
     |                                   |                            |
     |                                   |                            `+` cannot be used to concatenate two `&str` strings
     |                                   &str
     |
     = note: string concatenation requires an owned `String` on the left
help: create an owned `String` from a string reference
     |
3346 |         assert!(lines[0].contains("http://example.test:80//dl".to_owned() + "a.bsp"));
     |                                                               +++++++++++

For more information about this error, try `rustc --explain E0308`.
error: could not compile `w2_b056` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
Some errors have detailed explanations: E0308, E0369.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `w2_b056` (lib test) due to 3 previous errors
```
| W2-B057 | PASS | 0 | 0 |
| W2-B058 | PASS | 17 | 0 |
| W2-B059 | FAIL | 37 | 1 |

## W2-B059 log (tail)
```
test tests::msg_and_msgdev_dispatch ... ok
test tests::msg_dev_format_levels ... ok
test tests::msgbox_stderr_format ... ok
test tests::parse_command_line_censors ... ok
test tests::perf_counter_and_timespec_math ... ok
test tests::parse_tracer_pid_cases ... ok
test tests::raw_load_library_wrapper ... ok
test tests::send_key_events_quit_on_get_message_false ... ok
test tests::shell_execute_with_quit_hook ... ok
test tests::strerror_table_and_fallback ... ok
test tests::stub_check_mmx_panics - should panic ... ok
test tests::stub_setup_crash_handler_panics - should panic ... ok
test tests::stub_wcon_input_panics - should panic ... ok
test tests::sys_break_flow_branches ... ok
test tests::sys_print_orchestration_orders ... ok
test tests::sys_error_flow_and_guard ... ok
test tests::sys_quit_exit_codes ... ok
test tests::sys_warn_flow ... ok
test tests::trait_default_clipboard_is_todo - should panic ... ok
test tests::trait_default_loader_is_todo - should panic ... ok
test tests::update_page_normalization_and_plans ... ok
test tests::w32con_transform_rules ... FAILED
test tests::wait_for_quit_sleeps_between_messages ... ok

failures:

---- tests::w32con_transform_rules stdout ----

thread 'tests::w32con_transform_rules' (428328) panicked at src/lib.rs:1951:9:
assertion `left == right` failed
  left: ([104, 105, 94], [104, 105, 94])
 right: ([51, 104, 105, 94], [51, 104, 105, 94])


failures:
    tests::w32con_transform_rules

test result: FAILED. 37 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B060 | PASS | 24 | 0 |
| W2-B061 | PASS | 12 | 0 |
| W2-B062 | PASS | 15 | 0 |
| W2-B063 | PASS | 0 | 0 |
| W2-B064 | FAIL | 0 | 0 |

## W2-B064 log (tail)
```
    --> src/lib.rs:785:5
     |
 785 |     fn write_table_field(&mut self, _buf: &mut BitBuf, _table: i32, _field: i32) {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

warning: variable does not need to be mutable
   --> src/lib.rs:820:9
    |
820 |     let mut backtrack = unlagsamples.max(1).min(cap);
    |         ----^^^^^^^^^
    |         |
    |         help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

error[E0502]: cannot borrow `*self` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1578:48
     |
1578 |         for cl in self.clients.iter_mut().take(self.maxclients()) {
     |                   ------------            ---- ^^^^ immutable borrow occurs here
     |                   |                       |
     |                   |                       mutable borrow later used by call
     |                   mutable borrow occurs here

Some errors have detailed explanations: E0308, E0502, E0599.
For more information about an error, try `rustc --explain E0308`.
warning: `w2_b064` (lib) generated 1 warning
error: could not compile `w2_b064` (lib) due to 5 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: variable does not need to be mutable
    --> src/lib.rs:3555:13
     |
3555 |         let mut t = RecTransport::default();
     |             ----^
     |             |
     |             help: remove this `mut`

Some errors have detailed explanations: E0308, E0407, E0502, E0599.
warning: `w2_b064` (lib test) generated 2 warnings (1 duplicate)
error: could not compile `w2_b064` (lib test) due to 6 previous errors; 2 warnings emitted
```
| W2-B065 | PASS | 15 | 0 |
| W2-B066 | PASS | 23 | 0 |
| W2-B067 | FAIL | 0 | 0 |

## W2-B067 log (tail)
```
   Compiling w2_b067 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B067)
warning: value assigned to `cur` is never read
   --> src/lib.rs:568:13
    |
568 |             cur = Some(seq);
    |             ^^^^^^^^^^^^^^^ this value is reassigned later and never used
...
576 |             cur = self.cid_filters.get(pos + 1).map(|f| f.seq);
    |             -------------------------------------------------- `cur` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: value assigned to `cur` is never read
   --> src/lib.rs:622:13
    |
622 |             cur = Some(seq);
    |             ^^^^^^^^^^^^^^^ this value is reassigned later and never used
...
631 |             cur = self.ip_filters.get(pos + 1).map(|e| e.seq);
    |             ------------------------------------------------- `cur` is overwritten here before the previous value is read

error[E0308]: mismatched types
    --> src/lib.rs:1062:28
     |
1062 |                 useragent: "\\i\\999\\name\\ghost",
     |                            ^^^^^^^^^^^^^^^^^^^^^^^ expected `String`, found `&str`
     |
help: try using a conversion method
     |
1062 |                 useragent: "\\i\\999\\name\\ghost".to_string(),
     |                                                   ++++++++++++

For more information about this error, try `rustc --explain E0308`.
warning: `w2_b067` (lib test) generated 2 warnings (2 duplicates)
error: could not compile `w2_b067` (lib test) due to 1 previous error; 2 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w2_b067` (lib) generated 2 warnings
```
| W2-B068 | FAIL | 0 | 0 |

## W2-B068 log (tail)
```
   Compiling w2_b068 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B068)
error[E0119]: conflicting implementations of trait `Default` for type `NetChanStub`
   --> src/lib.rs:298:41
    |
298 | #[derive(Debug, Clone, Copy, PartialEq, Default)]
    |                                         ^^^^^^^ conflicting implementation for `NetChanStub`
...
309 | impl Default for NetChanStub {
    | ---------------------------- first implementation here

warning: value assigned to `send_message` is never read
    --> src/lib.rs:1504:21
     |
1499 |                 send_message = true;
     |                 ------------------- `send_message` is overwritten here before the previous value is read
...
1504 |                     send_message = false;
     |                     ^^^^^^^^^^^^^^^^^^^^ this value is reassigned later and never used
     |
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: value assigned to `send_message` is never read
    --> src/lib.rs:1499:17
     |
1499 |                 send_message = true;
     |                 ^^^^^^^^^^^^^^^^^^^
     |
     = help: maybe it is overwritten before being read?

For more information about this error, try `rustc --explain E0119`.
warning: `w2_b068` (lib) generated 2 warnings
error: could not compile `w2_b068` (lib) due to 1 previous error; 2 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w2_b068` (lib test) generated 2 warnings (2 duplicates)
error: could not compile `w2_b068` (lib test) due to 1 previous error; 2 warnings emitted
```
| W2-B069 | PASS | 0 | 0 |
| W2-B070 | FAIL | 16 | 1 |

## W2-B070 log (tail)
```
   Compiling w2_b070 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B070)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.50s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w2_b070-c319254beed1adb6)

running 17 tests
test tests::activate_server_frames_state_and_noop_when_uninitialized ... ok
test tests::create_baseline_only_valid_plus_instanced ... ok
test tests::generic_index_found_before_loading_gate_new_only_in_loading ... ok
test tests::level_init_paths_loadgame_and_fresh ... ok
test tests::entity_script_patch_freshness ... ok
test tests::free_old_entities_killme_and_trailing_trim ... ok
test tests::model_index_dedupe_fixslashes_bang_and_broadcast ... ok
test tests::force_error_and_progs_guards ... ok
test tests::deactivate_server_resets_globals_and_clamps ... FAILED
test tests::spawn_server_returns_false_when_not_initialized ... ok
test tests::fs_helpers_mapfilebase_and_extensions ... ok
test tests::sound_index_bang_rejected_and_reslist_reset_only_on_new ... ok
test tests::init_game_load_progs_failure_returns_uninitialized ... ok
test tests::spawn_server_wipes_restores_and_registers_submodels ... ok
test tests::init_game_dm_all_flags_and_singleplayer_modes ... ok
test tests::new_game_end_to_end_and_guards ... ok
test tests::event_index_overflow_host_error ... ok

failures:

---- tests::deactivate_server_resets_globals_and_clamps stdout ----

thread 'tests::deactivate_server_resets_globals_and_clamps' (430248) panicked at src/lib.rs:1932:9:
assertion `left == right` failed
  left: 32
 right: 40
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::deactivate_server_resets_globals_and_clamps

test result: FAILED. 16 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

error: test failed, to rerun pass `--lib`
```
| W2-B071 | PASS | 33 | 0 |
| W2-B072 | FAIL | 18 | 1 |

## W2-B072 log (tail)
```
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w2_b072-0ff7953b33ead1a3)

running 19 tests
test tests::check_cmd_times_window ... ok
test tests::classify_and_read_packets_uninit ... ok
test tests::packet_loss ... ok
test tests::classify_post_init_and_read_client ... ok
test tests::heartbeat_and_master ... ok
test tests::localinfo_and_mask ... ok
test tests::final_message_and_shutdown ... ok
test tests::pings_and_active ... ok
test tests::add_to_master_builder ... ok
test tests::info_helpers ... ok
test tests::process_user_agent_cases ... ok
test tests::movevars_clamp_and_delta ... FAILED
test tests::read_fragments_and_zombie ... ok
test tests::prep_and_download ... ok
test tests::simulating_matrix_and_frame_order ... ok
test tests::serverinfo_update ... ok
test tests::timeouts_zombie_drop_local_pause ... ok
test tests::sv_init_registers ... ok
test tests::netsplit_merge_path ... ok

failures:

---- tests::movevars_clamp_and_delta stdout ----

thread 'tests::movevars_clamp_and_delta' (430592) panicked at src/lib.rs:1250:48:
assertion `left == right` failed
  left: 0.0
 right: 800.0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::movevars_clamp_and_delta

test result: FAILED. 18 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B073 | FAIL | 21 | 2 |

## W2-B073 log (tail)
```
test tests::move_step_fraction1_partialground_moves_by_move_vector ... ok
test tests::move_step_fraction1_without_partialground_fails ... ok
test tests::move_step_ground_success_sets_groundentity ... ok
test tests::move_step_fly_enemy_height_adjust_and_swim_exit ... ok
test tests::move_test_uses_world_only_traces ... ok
test tests::move_to_origin_normal_and_strafe ... ok
test tests::new_chase_dir_direct_diagonal ... ok
test tests::new_chase_dir_stuck_sets_partialground ... ok
test tests::step_direction_and_fly_direction_always_link ... ok
test tests::valid_edict_helper ... ok
test tests::vec_to_yaw_truncates_like_c_int_cast ... ok
test tests::move_step_ground_bottom_fail_restores_origin ... ok
test tests::water_move_lava_slime_enter_and_velocity_damp ... ok
test tests::water_move_drowning_and_breathing ... FAILED
test tests::water_move_leave_water_sound_and_flag ... ok
test tests::water_move_noclip_and_dead_monster_early_outs ... ok

failures:

---- tests::anglemod_wraps_like_c stdout ----

thread 'tests::anglemod_wraps_like_c' (430715) panicked at src/lib.rs:1021:9:
assertion failed: (anglemod(725.3) - 5.0).abs() < 0.01
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::water_move_drowning_and_breathing stdout ----

thread 'tests::water_move_drowning_and_breathing' (430734) panicked at src/lib.rs:1367:9:
assertion `left == right` failed
  left: 0.0
 right: 17.0


failures:
    tests::anglemod_wraps_like_c
    tests::water_move_drowning_and_breathing

test result: FAILED. 21 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W2-B074 | FAIL | 0 | 0 |

## W2-B074 log (tail)
```
   Compiling w2_b074 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W2-B074)
error[E0502]: cannot borrow `*host` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1320:21
     |
1317 |         let ent = &mut host.ents_mut()[id];
     |                        ---- mutable borrow occurs here
...
1320 |         ent.ltime = host.cfg().frametime;
     |         ------------^^^^----------------
     |         |           |
     |         |           immutable borrow occurs here
     |         mutable borrow later used here
     |
help: try adding a local storing this...
    --> src/lib.rs:1320:21
     |
1320 |         ent.ltime = host.cfg().frametime;
     |                     ^^^^^^^^^^
help: ...and then using that local here
    --> src/lib.rs:1320:9
     |
1320 |         ent.ltime = host.cfg().frametime;
     |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0502`.
error: could not compile `w2_b074` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b074` (lib test) due to 1 previous error
```
| W2-B075 | FAIL | 0 | 0 |

## W2-B075 log (tail)
```
error[E0277]: the size for values of type `str` cannot be known at compilation time
    --> src/lib.rs:1473:5
     |
1473 | /     for name in fs.search("save/*.hl?") {
1474 | |         fs.delete(&name);
1475 | |     }
     | |_____^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `Option`
    --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/option.rs:597:0

error[E0277]: the size for values of type `str` cannot be known at compilation time
    --> src/lib.rs:1563:9
     |
1563 |     for fname in fs.search(p_path) {
     |         ^^^^^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
     = note: all local variables must have a statically known size

error[E0277]: the size for values of type `str` cannot be known at compilation time
    --> src/lib.rs:1563:5
     |
1563 | /     for fname in fs.search(p_path) {
1564 | |         let mut sz_name = [0u8; SAVENAME_LENGTH];
1565 | |         copy_fixed(&mut sz_name, file_without_path(&fname));
...    |
1583 | |     }
     | |_____^ doesn't have a size known at compile-time
     |
     = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `Option`
    --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/option.rs:597:0

Some errors have detailed explanations: E0277, E0308, E0433, E0573.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w2_b075` (lib) due to 50 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w2_b075` (lib test) due to 58 previous errors
```
| W2-B076 | PASS | 24 | 0 |
| W3-B001 | FAIL | 16 | 2 |

## W3-B001 log (tail)
```
test tests::draw_scaled_character_invalid_font_returns_zero ... ok
test tests::draw_scaled_character_masks_number_before_utf ... ok
test tests::enable_text_input_forwards_with_force_false ... ok
test tests::draw_scaled_character_offscreen_top_returns_zero ... ok
test tests::engfuncs_table_is_fully_populated ... ok
test tests::get_native_object_null_skips_backend ... ok
test tests::global_shims_dispatch_to_registered_state ... ok
test tests::mobile_init_with_export_calls_it_with_table ... ok
test tests::mobile_init_without_export_logs_and_registers ... ok
test tests::mobile_shutdown_removes_only_vibrate_command ... ok
test tests::q_atof_parses_prefix_like_c_atof ... ok
test tests::touch_and_id_delegates_forward_to_host ... ok
test tests::vibrate_command_usage_and_happy_path ... ok
test tests::vibrate_disabled_does_nothing ... FAILED
test tests::vibrate_scales_life_by_vibration_length ... ok
test tests::vibrate_negative_warns_and_does_not_call_platform ... FAILED

failures:

---- tests::vibrate_disabled_does_nothing stdout ----

thread 'tests::vibrate_disabled_does_nothing' (431236) panicked at src/lib.rs:1023:9:
assertion failed: c.host.dev.is_empty()
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::vibrate_negative_warns_and_does_not_call_platform stdout ----

thread 'tests::vibrate_negative_warns_and_does_not_call_platform' (431237) panicked at src/lib.rs:1032:9:
assertion `left == right` failed
  left: 2
 right: 1


failures:
    tests::vibrate_disabled_does_nothing
    tests::vibrate_negative_warns_and_does_not_call_platform

test result: FAILED. 16 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B002 | PASS | 17 | 0 |
| W3-B003 | FAIL | 16 | 3 |

## W3-B003 log (tail)
```
test tests::tex_coord_array_mode_switching ... ok
test tests::tex_gen_bits_and_disable_all ... ok
test tests::tex_matrix_identity_cache_and_transpose ... ok
test tests::texture_target_transitions ... ok
test tests::screenshot_dims_per_type ... FAILED
test tests::show_textures_paging_and_draw ... FAILED

failures:

---- tests::cleanup_texture_units_descends stdout ----

thread 'tests::cleanup_texture_units_descends' (431759) panicked at src/lib.rs:1582:9:
assertion `left == right` failed
  left: 0
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::screenshot_dims_per_type stdout ----

thread 'tests::screenshot_dims_per_type' (431768) panicked at src/lib.rs:1711:9:
assertion `left == right` failed
  left: 0
 right: 1048576

---- tests::show_textures_paging_and_draw stdout ----

thread 'tests::show_textures_paging_and_draw' (431771) panicked at src/lib.rs:1788:9:
assertion `left == right` failed
  left: 997
 right: 998


failures:
    tests::cleanup_texture_units_descends
    tests::screenshot_dims_per_type
    tests::show_textures_paging_and_draw

test result: FAILED. 16 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B004 | PASS | 16 | 0 |
| W3-B005 | PASS | 12 | 0 |
| W3-B006 | FAIL | 0 | 0 |

## W3-B006 log (tail)
```
            and 27 others

warning: variable does not need to be mutable
   --> src/lib.rs:982:13
    |
982 |         let mut idx = existing?;
    |             ----^^^
    |             |
    |             help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

error[E0502]: cannot borrow `*list` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1673:26
     |
1673 |         list[..total.min(list.len())].sort_by(decal_depth_compare);
     |         -----------------^^^^--------
     |         |   |            |
     |         |   |            immutable borrow occurs here
     |         |   mutable borrow later used here
     |         mutable borrow occurs here
     |
help: try adding a local storing this...
    --> src/lib.rs:1673:26
     |
1673 |         list[..total.min(list.len())].sort_by(decal_depth_compare);
     |                          ^^^^^^^^^^
help: ...and then using that local here
    --> src/lib.rs:1673:13
     |
1673 |         list[..total.min(list.len())].sort_by(decal_depth_compare);
     |             ^^^^^^^^^^^^^^^^^^^^^^^^^

Some errors have detailed explanations: E0277, E0502.
For more information about an error, try `rustc --explain E0277`.
warning: `w3_b006` (lib) generated 1 warning
error: could not compile `w3_b006` (lib) due to 3 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b006` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b006` (lib test) due to 3 previous errors; 1 warning emitted
```
| W3-B007 | PASS | 15 | 0 |
| W3-B008 | PASS | 2 | 0 |
| W3-B009 | PASS | 0 | 0 |
| W3-B010 | FAIL | 0 | 0 |

## W3-B010 log (tail)
```
     |
3713 |         let (target, texnum, mut tflags, format, samples, in_format, tex_type, num_sides) = {
     |                              ^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_tflags`
     |
     = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: value assigned to `tflags2` is never read
    --> src/lib.rs:3764:27
     |
3764 |         let mut tflags2 = tex.flags;
     |                           ^^^^^^^^^ this value is reassigned later and never used
...
3789 |         tflags2 = tex.flags;
     |         ------------------- `tflags2` is overwritten here before the previous value is read
     |
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

Some errors have detailed explanations: E0308, E0499, E0506.
For more information about an error, try `rustc --explain E0308`.
warning: `w3_b010` (lib) generated 6 warnings
error: could not compile `w3_b010` (lib) due to 3 previous errors; 6 warnings emitted
warning: build failed, waiting for other jobs to finish...
error: this arithmetic operation will overflow
    --> src/lib.rs:4632:29
     |
4632 |         assert_eq!(buf[0], (0 + 100 + 200 + 40) / 4);
     |                             ^^^^^^^^^^^^^ attempt to compute `100_u8 + 200_u8`, which would overflow
     |
     = note: `#[deny(arithmetic_overflow)]` on by default

warning: variable does not need to be mutable
    --> src/lib.rs:4661:13
     |
4661 |         let mut caps2 = GlCaps { round_down: true, ..Default::default() };
     |             ----^^^^^
     |             |
     |             help: remove this `mut`

warning: `w3_b010` (lib test) generated 7 warnings (6 duplicates)
error: could not compile `w3_b010` (lib test) due to 4 previous errors; 7 warnings emitted
```
| W3-B011 | PASS | 10 | 0 |
| W3-B012 | FAIL | 0 | 0 |

## W3-B012 log (tail)
```
   Compiling w3_b012 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B012)
error[E0308]: mismatched types
   --> src/lib.rs:795:61
    |
795 |             ctx.ri.frustum[5].signbits = signbits_for_plane(plane.normal);
    |                                          ------------------ ^^^^^^^^^^^^ expected `&[f32; 3]`, found `[f32; 3]`
    |                                          |
    |                                          arguments to this function are incorrect
    |
note: function defined here
   --> src/lib.rs:278:8
    |
278 | pub fn signbits_for_plane(normal: &Vec3) -> u8 {
    |        ^^^^^^^^^^^^^^^^^^ -------------
help: consider borrowing here
    |
795 |             ctx.ri.frustum[5].signbits = signbits_for_plane(&plane.normal);
    |                                                             +

For more information about this error, try `rustc --explain E0308`.
error: could not compile `w3_b012` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b012` (lib test) due to 1 previous error
```
| W3-B013 | PASS | 17 | 0 |
| W3-B014 | FAIL | 0 | 0 |

## W3-B014 log (tail)
```
   Compiling w3_b014 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B014)
error[E0277]: the trait bound `Vec3: Default` is not satisfied
   --> src/lib.rs:243:5
    |
241 | #[derive(Debug, Clone, Copy, PartialEq, Default)]
    |                                         ------- in this derive macro expansion
242 | pub struct ExtraSurf {
243 |     pub mins: Vec3,
    |     ^^^^^^^^^^^^^^ the trait `Default` is not implemented for `Vec3`
    |
help: consider annotating `Vec3` with `#[derive(Default)]`
    |
 43 + #[derive(Default)]
 44 | pub struct Vec3 {
    |

error[E0277]: the trait bound `Vec3: Default` is not satisfied
   --> src/lib.rs:244:5
    |
241 | #[derive(Debug, Clone, Copy, PartialEq, Default)]
    |                                         ------- in this derive macro expansion
...
244 |     pub maxs: Vec3,
    |     ^^^^^^^^^^^^^^ the trait `Default` is not implemented for `Vec3`
    |
help: consider annotating `Vec3` with `#[derive(Default)]`
    |
 43 + #[derive(Default)]
 44 | pub struct Vec3 {
    |

For more information about this error, try `rustc --explain E0277`.
error: could not compile `w3_b014` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b014` (lib test) due to 2 previous errors
```
| W3-B015 | FAIL | 0 | 0 |

## W3-B015 log (tail)
```
   Compiling w3_b015 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B015)
error[E0277]: the trait bound `ModType: Default` is not satisfied
   --> src/lib.rs:549:5
    |
547 | #[derive(Debug, Clone, PartialEq, Default)]
    |                                   ------- in this derive macro expansion
548 | pub struct ModelInfo {
549 |     pub ty: ModType,
    |     ^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `ModType`
    |
help: consider annotating `ModType` with `#[derive(Default)]`
    |
357 + #[derive(Default)]
358 | pub enum ModType {
    |

warning: value assigned to `blend` is never read
   --> src/lib.rs:981:26
    |
981 |     let mut blend: i32 = 0;
    |                          ^ this value is reassigned later and never used
...
984 |             blend = (render_amt as f32 + 0x40 as f32 * (time * 2.0 + offset).sin()) as i32;
    |             ------------------------------------------------------------------------------ `blend` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

For more information about this error, try `rustc --explain E0277`.
warning: `w3_b015` (lib) generated 1 warning
error: could not compile `w3_b015` (lib) due to 1 previous error; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b015` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b015` (lib test) due to 1 previous error; 1 warning emitted
```
| W3-B016 | PASS | 26 | 0 |
| W3-B017 | FAIL | 0 | 0 |

## W3-B017 log (tail)
```
   Compiling w3_b017 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B017)
error[E0106]: missing lifetime specifier
   --> src/lib.rs:348:81
    |
348 | pub fn r_find_tex_filter(registry: &TexFilterRegistry, texname: &str) -> Option<&ImgFilter> {
    |                                    ------------------           ----            ^ expected named lifetime parameter
    |
    = help: this function's return type contains a borrowed value, but the signature does not say whether it is borrowed from `registry` or `texname`
help: consider introducing a named lifetime parameter
    |
348 | pub fn r_find_tex_filter<'a>(registry: &'a TexFilterRegistry, texname: &'a str) -> Option<&'a ImgFilter> {
    |                         ++++            ++                              ++                 ++

For more information about this error, try `rustc --explain E0106`.
error: could not compile `w3_b017` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b017` (lib test) due to 1 previous error
```
| W3-B018 | FAIL | 0 | 0 |

## W3-B018 log (tail)
```
help: ...and then using that local here
    --> src/lib.rs:1921:13
     |
1921 |             part.die = s.particles[p].die; // = time(0) -> life computed below
     |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0502]: cannot borrow `s.particles` as mutable because it is also borrowed as immutable
    --> src/lib.rs:1928:41
     |
1926 |         let ctx = s.frame_ctx(&pal, &scr);
     |                   - immutable borrow occurs here
1927 |         // frac=0 -> s=0, e=-100 clamped to 0 -> both zero -> None (C early return)
1928 |         assert!(bullet_tracer_draw(&mut s.particles[p], 0.0, &ctx).is_none());
     |                                         ^^^^^^^^^^^          ---- immutable borrow later used here
     |                                         |
     |                                         mutable borrow occurs here

error[E0502]: cannot borrow `s.particles` as mutable because it is also borrowed as immutable
    --> src/lib.rs:1929:44
     |
1926 |         let ctx = s.frame_ctx(&pal, &scr);
     |                   - immutable borrow occurs here
...
1929 |         let prim = bullet_tracer_draw(&mut s.particles[p], 0.01, &ctx).expect("quad after ft");
     |                                            ^^^^^^^^^^^           ---- immutable borrow later used here
     |                                            |
     |                                            mutable borrow occurs here

warning: variable does not need to be mutable
    --> src/lib.rs:1966:13
     |
1966 |         let mut s = ParticleSystem::new(4, 1);
     |             ----^
     |             |
     |             help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: `w3_b018` (lib test) generated 1 warning
error: could not compile `w3_b018` (lib test) due to 14 previous errors; 1 warning emitted
```
| W3-B019 | FAIL | 0 | 0 |

## W3-B019 log (tail)
```
322 |     fn msg_dev_warn(&mut self, message: &str) {
    |                                ^^^^^^^ help: if this is intentional, prefix it with an underscore: `_message`

warning: unused variable: `text`
   --> src/lib.rs:326:39
    |
326 |     fn con_draw_string_len(&mut self, text: &str) -> (i32, i32) {
    |                                       ^^^^ help: if this is intentional, prefix it with an underscore: `_text`

warning: unused variable: `x`
   --> src/lib.rs:330:35
    |
330 |     fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
    |                                   ^ help: if this is intentional, prefix it with an underscore: `_x`

warning: unused variable: `y`
   --> src/lib.rs:330:43
    |
330 |     fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
    |                                           ^ help: if this is intentional, prefix it with an underscore: `_y`

warning: unused variable: `text`
   --> src/lib.rs:330:51
    |
330 |     fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
    |                                                   ^^^^ help: if this is intentional, prefix it with an underscore: `_text`

warning: unused variable: `color`
   --> src/lib.rs:330:63
    |
330 |     fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
    |                                                               ^^^^^ help: if this is intentional, prefix it with an underscore: `_color`

Some errors have detailed explanations: E0308, E0599.
For more information about an error, try `rustc --explain E0308`.
warning: `w3_b019` (lib test) generated 25 warnings (1 duplicate)
error: could not compile `w3_b019` (lib test) due to 2 previous errors; 25 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b019` (lib) generated 25 warnings (24 duplicates)
error: could not compile `w3_b019` (lib) due to 2 previous errors; 25 warnings emitted
```
| W3-B020 | FAIL | 0 | 0 |

## W3-B020 log (tail)
```
help: remove the extra argument
     |
3379 -                             gl.tex_sub_image2d(0, surf_clone.light_s, surf_clone.light_t, smax, tmax, &temp.clone());
3379 +                             gl.tex_sub_image2d(0, surf_clone.light_s, surf_clone.light_t, smax, &temp.clone());
     |

error[E0061]: this method takes 5 arguments but 6 arguments were supplied
    --> src/lib.rs:3389:24
     |
3389 |                     gl.tex_sub_image2d(0, surf_clone.light_s, surf_clone.light_t, smax, tmax, &temp);
     |                        ^^^^^^^^^^^^^^^                                                  ---- unexpected argument #5 of type `i32`
     |
note: method defined here
    --> src/lib.rs:1103:8
     |
1103 |     fn tex_sub_image2d(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8]);
     |        ^^^^^^^^^^^^^^^
help: remove the extra argument
     |
3389 -                     gl.tex_sub_image2d(0, surf_clone.light_s, surf_clone.light_t, smax, tmax, &temp);
3389 +                     gl.tex_sub_image2d(0, surf_clone.light_s, surf_clone.light_t, smax, &temp);
     |

warning: variable does not need to be mutable
    --> src/lib.rs:4283:9
     |
4283 |     let mut push = |cref: ChainRef, out: &mut Vec<(ChainRef, usize)>| {
     |         ----^^^^
     |         |
     |         help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

Some errors have detailed explanations: E0061, E0277.
For more information about an error, try `rustc --explain E0061`.
warning: `w3_b020` (lib) generated 1 warning
error: could not compile `w3_b020` (lib) due to 4 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b020` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b020` (lib test) due to 4 previous errors; 1 warning emitted
```
| W3-B021 | PASS | 31 | 0 |
| W3-B022 | PASS | 2 | 0 |
| W3-B023 | PASS | 25 | 0 |
| W3-B024 | PASS | 5 | 0 |
| W3-B025 | PASS | 15 | 0 |
| W3-B026 | PASS | 5 | 0 |
| W3-B027 | PASS | 15 | 0 |
| W3-B028 | PASS | 14 | 0 |
| W3-B029 | FAIL | 21 | 1 |

## W3-B029 log (tail)
```
test tests::default_sound_fields ... ok
test tests::fix_slashes ... ok
test tests::ambient_registration ... ok
test tests::hash_key_exact ... ok
test tests::find_and_register_basic ... ok
test tests::find_name_too_long_and_dma_off ... ok
test tests::end_registration_frees_stale ... ok
test tests::load_real_wav_and_star_strip ... ok
test tests::free_sound_unlinks_and_reuses_slot ... ok
test tests::load_mpg_via_host_default_wav ... ok
test tests::free_sounds_resets ... ok
test tests::load_fallback_and_star_default ... ok
test tests::sound_list_report ... ok
test tests::test_and_skip_sound_char ... ok
test tests::wav_errors ... ok
test tests::wav_mpeg_in_wav_offset ... ok
test tests::wav_pcm16_mono ... ok
test tests::wav_pcm8_stereo_converts_signed ... ok
test tests::wav_cue_loop ... ok
test tests::memprint_exact ... FAILED
test tests::sentence_handle ... ok
test tests::resample_dispatch ... ok

failures:

---- tests::memprint_exact stdout ----

thread 'tests::memprint_exact' (434747) panicked at src/lib.rs:1081:9:
assertion `left == right` failed
  left: "86.13 Kb"
 right: "88,200 bytes"
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::memprint_exact

test result: FAILED. 21 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B030 | PASS | 0 | 0 |
| W3-B031 | FAIL | 0 | 0 |

## W3-B031 log (tail)
```
   Compiling w3_b031 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B031)
warning: variable does not need to be mutable
   --> src/lib.rs:900:13
    |
900 |         let mut apply = |buf: &mut [SamplePair]| {
    |             ----^^^^^
    |             |
    |             help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

error[E0502]: cannot borrow `self.streambuffer` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1168:57
     |
1168 |                 for s in &mut self.streambuffer[..n.min(self.streambuffer.len())] {
     |                               --------------------------^^^^^^^^^^^^^^^^^--------
     |                               |                |        |
     |                               |                |        immutable borrow occurs here
     |                               |                mutable borrow later used here
     |                               mutable borrow occurs here

For more information about this error, try `rustc --explain E0502`.
warning: `w3_b031` (lib) generated 1 warning
error: could not compile `w3_b031` (lib) due to 1 previous error; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b031` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b031` (lib test) due to 1 previous error; 1 warning emitted
```
| W3-B032 | PASS | 17 | 0 |
| W3-B033 | PASS | 16 | 0 |
| W3-B034 | PASS | 12 | 0 |
| W3-B035 | FAIL | 0 | 0 |

## W3-B035 log (tail)
```
   Compiling w3_b035 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B035)
error[E0606]: casting `&u8` as `i8` is invalid
   --> src/lib.rs:210:43
    |
210 |         buffer.get(idx).map(|b| i32::from(b as i8))
    |                                           ^^^^^^^
    |
help: dereference the expression
    |
210 |         buffer.get(idx).map(|b| i32::from(*b as i8))
    |                                           +

For more information about this error, try `rustc --explain E0606`.
error: could not compile `w3_b035` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b035` (lib test) due to 1 previous error
```
| W3-B036 | FAIL | 6 | 5 |

## W3-B036 log (tail)
```

---- tests::isolated_param_block_in_sentence stdout ----

thread 'tests::isolated_param_block_in_sentence' (435786) panicked at src/lib.rs:1187:9:
assertion `left == right` failed
  left: ["vox/ello.wav", "vox/world.wav"]
 right: ["vox/hello.wav", "vox/world.wav"]

---- tests::load_sound_and_mix_sequence stdout ----

thread 'tests::load_sound_and_mix_sequence' (435787) panicked at src/lib.rs:1089:9:
assertion `left == right` failed
  left: [1000]
 right: [1000, 1000, 1000, 1000]

---- tests::parse_string_words_and_pauses stdout ----

thread 'tests::parse_string_words_and_pauses' (435791) panicked at src/lib.rs:970:9:
assertion `left == right` failed
  left: ["hello", "(note)", "world"]
 right: ["hello (note)", "world"]

---- tests::volume_and_pitch stdout ----

thread 'tests::volume_and_pitch' (435794) panicked at src/lib.rs:1057:9:
assertion `left == right` failed
  left: 100.1
 right: 101.0


failures:
    tests::get_directory_cases
    tests::isolated_param_block_in_sentence
    tests::load_sound_and_mix_sequence
    tests::parse_string_words_and_pauses
    tests::volume_and_pitch

test result: FAILED. 6 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B037 | FAIL | 22 | 4 |

## W3-B037 log (tail)
```
test tests::precision_flag_flow ... ok
test tests::visibility_sp_mp_clientonly ... FAILED
test tests::wildcard_match_and_hide ... FAILED
test tests::write_config_file_dance ... ok

failures:

---- tests::client_button_aspect_and_flags stdout ----

thread 'tests::client_button_aspect_and_flags' (436037) panicked at src/lib.rs:2777:9:
0.3733334
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::key_event_emulation stdout ----

thread 'tests::key_event_emulation' (436051) panicked at src/lib.rs:3069:9:
assertion `left == right` failed
  left: []
 right: ["+jump\n"]

---- tests::visibility_sp_mp_clientonly stdout ----

thread 'tests::visibility_sp_mp_clientonly' (436058) panicked at src/lib.rs:2746:9:
assertion failed: s.is_visible(&s.list_user[mp].clone(), 32)

---- tests::wildcard_match_and_hide stdout ----

thread 'tests::wildcard_match_and_hide' (436059) panicked at src/lib.rs:2754:9:
assertion failed: is_match("jum?", "jump")


failures:
    tests::client_button_aspect_and_flags
    tests::key_event_emulation
    tests::visibility_sp_mp_clientonly
    tests::wildcard_match_and_hide

test result: FAILED. 22 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B038 | PASS | 36 | 0 |
| W3-B039 | PASS | 4 | 0 |
| W3-B040 | FAIL | 19 | 1 |

## W3-B040 log (tail)
```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.35s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b040-235d87852b241cc0)

running 20 tests
test tests::bmp_t_layout_roundtrip ... ok
test tests::load_16bpp_byte_exact ... ok
test tests::load_16bpp_odd_width_pad ... ok
test tests::load_1bpp_bits ... FAILED
test tests::load_24bpp_file_size_mismatch_only_warns ... ok
test tests::load_8bpp_colors_zero_means_256 ... ok
test tests::load_8bpp_keep_8bit ... ok
test tests::load_errors ... ok
test tests::load_overview_green_to_alpha ... ok
test tests::load_negative_height_abs_and_offset_ignored ... ok
test tests::load_4bpp_two_pixels_per_byte_and_pad ... ok
test tests::load_24bpp_bottom_up_and_color ... ok
test tests::save_clipboard_has_no_file_header ... ok
test tests::load_qfont_4bpp ... ok
test tests::load_32bpp_alpha_flag ... ok
test tests::load_8bpp_palette_expanded ... ok
test tests::save_indexed32_and_24_palette ... ok
test tests::save_rgba32_file_bytes_and_roundtrip ... ok
test tests::save_rgb24_swaps_rb ... ok
test tests::save_guards ... ok

failures:

---- tests::load_1bpp_bits stdout ----

thread 'tests::load_1bpp_bits' (436553) panicked at src/lib.rs:544:29:
index out of bounds: the len is 40 but the index is 40
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::load_1bpp_bits

test result: FAILED. 19 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B041 | PASS | 17 | 0 |
| W3-B042 | FAIL | 0 | 0 |

## W3-B042 log (tail)
```
128 | pub enum SideHint {
    |

Some errors have detailed explanations: E0277, E0425.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w3_b042` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
error[E0308]: mismatched types
    --> src/lib.rs:1490:70
     |
1490 | ...a", "cubenx.tga", "cubepy.tga", "cuben y.tga".replace(' ', ""), "cubepz.tga", "cuben这边z.tga".replace("边", "")]);
     |                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `&str`, found `String`
     |
help: consider borrowing here
     |
1490 |         assert_eq!(names, ["cubepx.tga", "cubenx.tga", "cubepy.tga", &"cuben y.tga".replace(' ', ""), "cubepz.tga", "cuben这边z.tga".replace("边", "")]);
     |                                                                      +

error[E0716]: temporary value dropped while borrowed
    --> src/lib.rs:1334:32
     |
1334 |         let calls: Vec<&str> = fs.calls.borrow().iter().map(|c| c.0.as_str()).collect();
     |                                ^^^^^^^^^^^^^^^^^                                       - temporary value is freed at the end of this statement
     |                                |
     |                                creates a temporary value which is freed while still in use
1335 |         assert_eq!(calls[..2], ["img.tga", "img.bmp"]);
     |                    ----- borrow later used here
     |
help: consider consuming the `Ref<'_, Vec<(String, bool)>>` when turning it into an `Iterator`
     |
1334 |         let calls: Vec<&str> = fs.calls.borrow().into_iter().map(|c| c.0.as_str()).collect();
     |                                                  +++++
help: consider using a `let` binding to create a longer lived value
     |
1334 ~         let binding = fs.calls.borrow();
1335 ~         let calls: Vec<&str> = binding.iter().map(|c| c.0.as_str()).collect();
     |

Some errors have detailed explanations: E0277, E0308, E0425, E0716.
error: could not compile `w3_b042` (lib test) due to 6 previous errors
```
| W3-B043 | FAIL | 14 | 1 |

## W3-B043 log (tail)
```
    = note: `#[warn(non_snake_case)]` (part of `#[warn(nonstandard_style)]`) on by default

warning: `w3_b043` (lib test) generated 1 warning
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.29s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b043-95044c5f29392de6)

running 15 tests
test tests::altersingle_half_and_full_alpha ... ok
test tests::constants_and_pfdesc_bpp ... ok
test tests::alterneigh_moves_only_neighbors_within_radius ... ok
test tests::image_quantize_already_indexed_is_noop ... ok
test tests::contest_updates_freq_bias_and_returns_best_bias ... ok
test tests::image_quantize_errors_on_truncated_and_unknown ... ok
test tests::initnet_gradient_freq_bias ... ok
test tests::quantize_buffer_rejects_bad_inputs ... FAILED
test tests::inxbuild_sorts_by_green_and_inxsearch_exact ... ok
test tests::inxsearch_fresh_gray_and_out_of_range_green ... ok
test tests::image_quantize_replaces_buffer_and_sets_indexed24 ... ok
test tests::learn_tiny_image_does_not_panic_on_zero_delta ... ok
test tests::unbias_rounds_and_clamps_upper_only ... ok
test tests::quantize_buffer_rgba_ignores_alpha_channel ... ok
test tests::quantize_buffer_uniform_color ... ok

failures:

---- tests::quantize_buffer_rejects_bad_inputs stdout ----

thread 'tests::quantize_buffer_rejects_bad_inputs' (437093) panicked at src/lib.rs:955:9:
assertion `left == right` failed
  left: Err(BufferTooSmall { needed: 25769803770, actual: 48 })
 right: Err(DimensionsOverflow)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::quantize_buffer_rejects_bad_inputs

test result: FAILED. 14 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

error: test failed, to rerun pass `--lib`
```
| W3-B044 | FAIL | 17 | 1 |

## W3-B044 log (tail)
```
warning: `w3_b044` (lib) generated 11 warnings
warning: `w3_b044` (lib test) generated 11 warnings (11 duplicates)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.29s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b044-982e2ec2f0bc09fe)

running 18 tests
test tests::encode_rgb24_and_bgr24 ... ok
test tests::encode_rgba32_alpha_exact_and_roundtrip ... ok
test tests::encode_unsupported_and_short ... ok
test tests::header_size_is_18 ... ok
test tests::header_parse_file_order ... ok
test tests::load_24bit_bottom_up_flips ... ok
test tests::load_24bit_top_origin_no_flip_and_dontflip ... ok
test tests::load_32bit_alpha_flag ... ok
test tests::load_colormap24_and_oob_index_white ... ok
test tests::load_grayscale_8_and_16 ... ok
test tests::load_colormap32_alpha ... FAILED
test tests::load_luma_name_case_insensitive ... ok
test tests::load_rejections ... ok
test tests::load_rle_grayscale_type11 ... ok
test tests::load_rle_run_spans_rows_and_raw ... ok
test tests::load_unknown_type_zero_pixels ... ok
test tests::pixformat_desc_table ... ok
test tests::save_tga_file_behaviour ... ok

failures:

---- tests::load_colormap32_alpha stdout ----

thread 'tests::load_colormap32_alpha' (437266) panicked at src/lib.rs:867:50:
called `Option::unwrap()` on a `None` value
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::load_colormap32_alpha

test result: FAILED. 17 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B045 | FAIL | 0 | 0 |

## W3-B045 log (tail)
```
   --> src/lib.rs:285:44
    |
285 |         light_gamma_rgba(&mut self.buffer, self.pixel_count(), tex_gamma)
    |         ---------------- ----------------  ^^^^ immutable borrow occurs here
    |         |                |
    |         |                mutable borrow occurs here
    |         mutable borrow later used by call

Some errors have detailed explanations: E0425, E0502.
For more information about an error, try `rustc --explain E0425`.
error: could not compile `w3_b045` (lib) due to 9 previous errors
warning: build failed, waiting for other jobs to finish...
error[E0382]: borrow of partially moved value: `pic`
    --> src/lib.rs:2052:18
     |
2048 |         let p = pic.palette.unwrap();
     |                             -------- `pic.palette` partially moved due to this method call
...
2052 |         assert!(!pic.convert_pal_to24bit());
     |                  ^^^ value borrowed here after partial move
     |
note: `Option::<T>::unwrap` takes ownership of the receiver `self`, which moves `pic.palette`
    --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/option.rs:1010:24
     = note: partial move occurs because `pic.palette` has type `Option<Vec<u8>>`, which does not implement the `Copy` trait
help: consider calling `.as_ref()` to borrow the value's contents
     |
2048 |         let p = pic.palette.as_ref().unwrap();
     |                            +++++++++
help: consider calling `.as_mut()` to mutably borrow the value's contents
     |
2048 |         let p = pic.palette.as_mut().unwrap();
     |                            +++++++++
help: you can `clone` the value and consume it, but this might not be your desired behavior
     |
2048 |         let p = pic.palette.clone().unwrap();
     |                            ++++++++

Some errors have detailed explanations: E0382, E0425, E0502.
For more information about an error, try `rustc --explain E0382`.
error: could not compile `w3_b045` (lib test) due to 16 previous errors
```
| W3-B046 | FAIL | 0 | 0 |

## W3-B046 log (tail)
```
...
1105 |             rendermode = lump_rendermode::NORMAL;
     |             ------------------------------------ `rendermode` is overwritten here before the previous value is read

Some errors have detailed explanations: E0308, E0506.
For more information about an error, try `rustc --explain E0308`.
warning: `w3_b046` (lib) generated 4 warnings
error: could not compile `w3_b046` (lib) due to 3 previous errors; 4 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: variable does not need to be mutable
    --> src/lib.rs:1416:17
     |
1416 |             let mut p = [0u8; 768];
     |                 ----^
     |                 |
     |                 help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

error[E0502]: cannot borrow `buf` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1660:53
     |
1660 |         assert!(!st.image_load_spr("spr", &mut buf, buf.len()));
     |                     --------------        --------  ^^^ immutable borrow occurs here
     |                     |                     |
     |                     |                     mutable borrow occurs here
     |                     mutable borrow later used by call

error[E0502]: cannot borrow `buf` as immutable because it is also borrowed as mutable
    --> src/lib.rs:1678:52
     |
1678 |         assert!(st.image_load_spr("spr", &mut buf, buf.len()));
     |                    --------------        --------  ^^^ immutable borrow occurs here
     |                    |                     |
     |                    |                     mutable borrow occurs here
     |                    mutable borrow later used by call

Some errors have detailed explanations: E0308, E0502, E0506.
warning: `w3_b046` (lib test) generated 5 warnings (4 duplicates)
error: could not compile `w3_b046` (lib test) due to 5 previous errors; 5 warnings emitted
```
| W3-B047 | FAIL | 0 | 0 |

## W3-B047 log (tail)
```
   Compiling w3_b047 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B047)
error[E0382]: use of partially moved value: `pack`
   --> src/lib.rs:453:18
    |
452 |             drop(pack.buffer); // Mem_Free(pack->buffer)
    |                  ----------- value partially moved here
453 |             drop(pack); // Mem_Free(pack)
    |                  ^^^^ value used here after partial move
    |
    = note: partial move occurs because `pack.buffer` has type `Option<Vec<u8>>`, which does not implement the `Copy` trait

For more information about this error, try `rustc --explain E0382`.
error: could not compile `w3_b047` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b047` (lib test) due to 1 previous error
```
| W3-B048 | PASS | 9 | 0 |
| W3-B049 | FAIL | 0 | 0 |

## W3-B049 log (tail)
```
    |            ^^^^^^^^^^^^ help: convert the identifier to upper camel case: `LoadwavfmtT`

warning: type `streamfmt_t` should have an upper camel case name
   --> src/lib.rs:198:12
    |
198 | pub struct streamfmt_t {
    |            ^^^^^^^^^^^ help: convert the identifier to upper camel case: `StreamfmtT`

warning: type `sndlib_t` should have an upper camel case name
   --> src/lib.rs:289:12
    |
289 | pub struct sndlib_t {
    |            ^^^^^^^^ help: convert the identifier to upper camel case: `SndlibT`

error[E0308]: mismatched types
   --> src/lib.rs:396:60
    |
396 |     let _approx_samples = (wav.nSamplesPerSec.wrapping_mul(wav.nChannels) as f32) * seconds;
    |                                               ------------ ^^^^^^^^^^^^^ expected `i32`, found `i16`
    |                                               |
    |                                               arguments to this method are incorrect
    |
note: method defined here
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/num/int_macros.rs:2237:21
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/num/mod.rs:425:4
   ::: /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/num/mod.rs:444:5
    |
    = note: in this macro invocation
    = note: this error originates in the macro `int_impl` (in Nightly builds, run with -Z macro-backtrace for more info)
help: you can convert an `i16` to an `i32`
    |
396 |     let _approx_samples = (wav.nSamplesPerSec.wrapping_mul(wav.nChannels.into()) as f32) * seconds;
    |                                                                         +++++++

For more information about this error, try `rustc --explain E0308`.
warning: `w3_b049` (lib) generated 15 warnings
error: could not compile `w3_b049` (lib) due to 1 previous error; 15 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b049` (lib test) generated 15 warnings (15 duplicates)
error: could not compile `w3_b049` (lib test) due to 1 previous error; 15 warnings emitted
```
| W3-B050 | FAIL | 0 | 0 |

## W3-B050 log (tail)
```
    --> src/lib.rs:1552:27
     |
1552 |         assert_eq!(f.seek(0x7zzz_friendly, SEEK_SET), 0);
     |                           ^^^^^^^^^^^^^^^ invalid suffix `zzz_friendly`
     |
     = help: the suffix must be one of the numeric types (`u32`, `isize`, `f32`, etc.)

error[E0308]: mismatched types
    --> src/lib.rs:1175:42
     |
1175 |         assert_eq!(qboolean::from(TRUE), true);
     |                                          ^^^^ expected `qboolean`, found `bool`
     |
help: call `Into::into` on this expression to convert `bool` into `qboolean`
     |
1175 |         assert_eq!(qboolean::from(TRUE), true.into());
     |                                              +++++++

warning: `w3_b050` (lib) generated 1 warning (run `cargo fix --lib -p w3_b050` to apply 1 suggestion)
warning: variable does not need to be mutable
    --> src/lib.rs:1506:25
     |
1506 |         let (mut sound, mut fs2, st) = open_stream(b"NOPE1234xxxx".to_vec());
     |                         ----^^^
     |                         |
     |                         help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `fs2`
    --> src/lib.rs:1506:25
     |
1506 |         let (mut sound, mut fs2, st) = open_stream(b"NOPE1234xxxx".to_vec());
     |                         ^^^^^^^ help: if this is intentional, prefix it with an underscore: `_fs2`
     |
     = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

For more information about this error, try `rustc --explain E0308`.
warning: `w3_b050` (lib test) generated 3 warnings (1 duplicate)
error: could not compile `w3_b050` (lib test) due to 2 previous errors; 3 warnings emitted
```
| W3-B051 | PASS | 5 | 0 |
| W3-B052 | PASS | 5 | 0 |
| W3-B053 | PASS | 5 | 0 |
| W3-B054 | PASS | 4 | 0 |
| W3-B055 | PASS | 15 | 0 |
| W3-B056 | FAIL | 0 | 0 |

## W3-B056 log (tail)
```
              [T; 4]
              [T; 5]
            and 27 others

error[E0277]: `{integer}` is not an iterator
   --> src/lib.rs:890:18
    |
890 |         for _ in 10 { bits.push(0); }
    |                  ^^ `{integer}` is not an iterator
    |
    = help: the trait `Iterator` is not implemented for `{integer}`
    = note: if you want to iterate between `start` until a value `end`, use the exclusive range syntax `start..end` or the inclusive range syntax `start..=end`
    = note: required for `{integer}` to implement `IntoIterator`

error[E0277]: `{integer}` is not an iterator
   --> src/lib.rs:891:18
    |
891 |         for _ in 9 { bits.push(0); }
    |                  ^ `{integer}` is not an iterator
    |
    = help: the trait `Iterator` is not implemented for `{integer}`
    = note: if you want to iterate between `start` until a value `end`, use the exclusive range syntax `start..end` or the inclusive range syntax `start..=end`
    = note: required for `{integer}` to implement `IntoIterator`

Some errors have detailed explanations: E0277, E0308.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w3_b056` (lib) due to 7 previous errors
warning: build failed, waiting for other jobs to finish...
warning: variable does not need to be mutable
   --> src/lib.rs:842:37
    |
842 |     fn offset_zero_spf_safe() { let mut fr = FrameHandle::new(); assert_eq!(fr.offset(100), 0); assert_eq!(fr.expect_outsamples(), ...
    |                                     ----^^
    |                                     |
    |                                     help: remove this `mut`
    |
    = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: `w3_b056` (lib test) generated 1 warning
error: could not compile `w3_b056` (lib test) due to 9 previous errors; 1 warning emitted
```
| W3-B057 | PASS | 12 | 0 |
| W3-B059 | PASS | 10 | 0 |
| W3-B060 | FAIL | 0 | 0 |

## W3-B060 log (tail)
```
    | |         |
    | |         expected due to the type of this binding
367 | |             (0.5 * (M_PI / 72.0 * (2.0 * f18 + 1.0)).sin() / (M_PI * (2.0 * f18 + 19.0) / 72.0).cos()) as f32;
    | |_____________________________________________________________________________________________________________^ expected `f32`, found `()`

error[E0308]: mismatched types
    --> src/lib.rs:2091:17
     |
2089 |             iii_hybrid(
     |             ---------- arguments to this function are incorrect
2090 |                 &hybrid_in[ch_u],
2091 |                 &mut hybrid_out[ch_u],
     |                 ^^^^^^^^^^^^^^^^^^^^^ expected `&mut [f32]`, found `&mut [[f32; 32]; 18]`
     |
     = note: expected mutable reference `&mut [f32]`
                found mutable reference `&mut [[f32; 32]; 18]`
note: function defined here
    --> src/lib.rs:1826:8
     |
1826 | pub fn iii_hybrid(
     |        ^^^^^^^^^^
1827 |     fs_in: &[f32],
1828 |     ts_out: &mut [f32],
     |     ------------------

warning: value assigned to `mi` is never read
    --> src/lib.rs:1387:21
     |
1387 |                     mi += 1;
     |                     ^^^^^^^
     |
     = help: maybe it is overwritten before being read?
     = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

For more information about this error, try `rustc --explain E0308`.
warning: `w3_b060` (lib) generated 3 warnings
error: could not compile `w3_b060` (lib) due to 3 previous errors; 3 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b060` (lib test) generated 3 warnings (3 duplicates)
error: could not compile `w3_b060` (lib test) due to 3 previous errors; 3 warnings emitted
```
| W3-B061 | PASS | 17 | 0 |
| W3-B062 | PASS | 0 | 0 |
| W3-B063 | PASS | 20 | 0 |
| W3-B064 | PASS | 16 | 0 |
| W3-B065 | FAIL | 16 | 5 |

## W3-B065 log (tail)
```

---- tests::bc_forget_shifts_fileoff_and_pools stdout ----

thread 'tests::bc_forget_shifts_fileoff_and_pools' (439766) panicked at src/lib.rs:1309:9:
assertion `left == right` failed
  left: 0
 right: 4

---- tests::feed_forget_compacts stdout ----

thread 'tests::feed_forget_compacts' (439770) panicked at src/lib.rs:1404:9:
assertion `left == right` failed
  left: 0
 right: 4

---- tests::nonseekable_seekbuffer_switches_to_buffered stdout ----

thread 'tests::nonseekable_seekbuffer_switches_to_buffered' (439776) panicked at src/lib.rs:1486:9:
assertion `left == right` failed
  left: 0
 right: 50

---- tests::seek_frame_with_hooks stdout ----

thread 'tests::seek_frame_with_hooks' (439780) panicked at src/lib.rs:1603:9:
assertion `left == right` failed
  left: 12
 right: 8


failures:
    tests::bc_add_give_across_buffers
    tests::bc_forget_shifts_fileoff_and_pools
    tests::feed_forget_compacts
    tests::nonseekable_seekbuffer_switches_to_buffered
    tests::seek_frame_with_hooks

test result: FAILED. 16 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B066 | PASS | 7 | 0 |
| W3-B067 | FAIL | 0 | 0 |

## W3-B067 log (tail)
```
658 |         window -= 0x800 / BLOCK - BACKPEDAL;
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^ expected `isize`, found `i32`

error[E0277]: cannot subtract-assign `i32` from `isize`
   --> src/lib.rs:658:16
    |
658 |         window -= 0x800 / BLOCK - BACKPEDAL;
    |                ^^ no implementation for `isize -= i32`
    |
    = help: the trait `SubAssign<i32>` is not implemented for `isize`
help: `isize` implements trait `SubAssign<Rhs>`
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/ops/arith.rs:857:8
    |
    = note: `SubAssign`
   ::: /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/ops/arith.rs:870:0
    |
    = note: in this macro invocation
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/internal_macros.rs:61:8
    |
    = note: `SubAssign<&isize>`
    = note: this error originates in the macro `sub_assign_impl` (in Nightly builds, run with -Z macro-backtrace for more info)

warning: value assigned to `b2` is never read
   --> src/lib.rs:302:5
    |
302 |     b2 += 32;
    |     ^^^^^^^^ this value is reassigned later and never used
...
307 |     b2 = b1 + 8;
    |     ----------- `b2` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

Some errors have detailed explanations: E0277, E0308.
For more information about an error, try `rustc --explain E0277`.
warning: `w3_b067` (lib) generated 1 warning
error: could not compile `w3_b067` (lib) due to 12 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b067` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b067` (lib test) due to 12 previous errors; 1 warning emitted
```
| W3-B068 | PASS | 7 | 0 |
| W3-B069 | PASS | 13 | 0 |
| W3-B070 | PASS | 3 | 0 |
| W3-B071 | FAIL | 0 | 0 |

## W3-B071 log (tail)
```
   Compiling w3_b071 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B071)
error[E0053]: method `egl_get_current_surface` has an incompatible type for trait
    --> src/lib.rs:1587:57
     |
1587 |         fn egl_get_current_surface(&mut self, draw: i32) {
     |                                                         ^ expected `u64`, found `()`
     |
note: type in trait
    --> src/lib.rs:431:58
     |
 431 |     fn egl_get_current_surface(&mut self, _draw: i32) -> u64 {
     |                                                          ^^^
     = note: expected signature `fn(&mut MockGl, _) -> u64`
                found signature `fn(&mut MockGl, _) -> ()`
help: change the output type to match the trait
     |
1587 |         fn egl_get_current_surface(&mut self, draw: i32) -> u64 {
     |                                                          ++++++

error[E0308]: mismatched types
    --> src/lib.rs:1590:17
     |
1587 |         fn egl_get_current_surface(&mut self, draw: i32) {
     |                                                         - expected `()` because of default return type
...
1590 |                 9 // return value below is via wrapper
     |                 ^ expected `()`, found integer

error[E0308]: mismatched types
    --> src/lib.rs:1592:17
     |
1587 |         fn egl_get_current_surface(&mut self, draw: i32) {
     |                                                         - expected `()` because of default return type
...
1592 |                 self.surface
     |                 ^^^^^^^^^^^^ expected `()`, found `u64`

Some errors have detailed explanations: E0053, E0308.
For more information about an error, try `rustc --explain E0053`.
error: could not compile `w3_b071` (lib test) due to 3 previous errors
```
| W3-B072 | PASS | 10 | 0 |
| W3-B073 | PASS | 7 | 0 |
| W3-B074 | FAIL | 0 | 0 |

## W3-B074 log (tail)
```
   Compiling w3_b074 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B074)
error[E0369]: binary operation `==` cannot be applied to type `dma_t`
   --> src/lib.rs:490:5
    |
487 | #[derive(Debug, Clone, PartialEq)]
    |                        --------- in this derive macro expansion
...
490 |     pub dma: dma_t,
    |     ^^^^^^^^^^^^^^
    |
note: an implementation of `PartialEq` might be missing for `dma_t`
   --> src/lib.rs:180:1
    |
180 | pub struct dma_t {
    | ^^^^^^^^^^^^^^^^ must implement `PartialEq`
help: consider annotating `dma_t` with `#[derive(PartialEq)]`
    |
180 + #[derive(PartialEq)]
181 | pub struct dma_t {
    |

For more information about this error, try `rustc --explain E0369`.
error: could not compile `w3_b074` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b074` (lib test) due to 1 previous error
```
| W3-B075 | PASS | 15 | 0 |
| W3-B076 | PASS | 20 | 0 |
| W3-B077 | PASS | 13 | 0 |
| W3-B078 | FAIL | 0 | 0 |

## W3-B078 log (tail)
```
    |                                ^^^^^^^^^^^^
help: ...and then using that local here
   --> src/lib.rs:315:19
    |
315 |             stream[..first.min(stream.len())]
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^

error[E0502]: cannot borrow `*stream` as immutable because it is also borrowed as mutable
   --> src/lib.rs:316:90
    |
315 |             stream[..first.min(stream.len())]
    |             ------ mutable borrow occurs here
316 |                 .copy_from_slice(&self.dma.buffer[pos as usize..pos as usize + first.min(stream.len())]);
    |                  --------------- mutable borrow later used by call                       ^^^^^^ immutable borrow occurs here

error[E0502]: cannot borrow `*stream` as immutable because it is also borrowed as mutable
   --> src/lib.rs:317:46
    |
317 |             let rest = &mut stream[first.min(stream.len())..];
    |                             -----------------^^^^^^----------
    |                             |     |          |
    |                             |     |          immutable borrow occurs here
    |                             |     mutable borrow later used here
    |                             mutable borrow occurs here
    |
help: try adding a local storing this...
   --> src/lib.rs:317:46
    |
317 |             let rest = &mut stream[first.min(stream.len())..];
    |                                              ^^^^^^^^^^^^
help: ...and then using that local here
   --> src/lib.rs:317:35
    |
317 |             let rest = &mut stream[first.min(stream.len())..];
    |                                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^

For more information about this error, try `rustc --explain E0502`.
error: could not compile `w3_b078` (lib) due to 3 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b078` (lib test) due to 3 previous errors
```
| W3-B079 | PASS | 20 | 0 |
| W3-B080 | PASS | 17 | 0 |
| W3-B081 | PASS | 15 | 0 |
| W3-B082 | PASS | 3 | 0 |
| W3-B083 | PASS | 2 | 0 |
| W3-B084 | PASS | 2 | 0 |
| W3-B085 | PASS | 17 | 0 |
| W3-B086 | PASS | 12 | 0 |
| W3-B087 | PASS | 1 | 0 |
| W3-B088 | PASS | 17 | 0 |
| W3-B089 | PASS | 10 | 0 |
| W3-B090 | PASS | 5 | 0 |
| W3-B091 | PASS | 12 | 0 |
| W3-B092 | PASS | 28 | 0 |
| W3-B093 | PASS | 10 | 0 |
| W3-B094 | PASS | 10 | 0 |
| W3-B095 | FAIL | 0 | 0 |

## W3-B095 log (tail)
```
    |                  - value partially moved here
...
862 |     with_global(|r| {
    |                 ^^^ value used here after partial move
863 |         r.reg_query_value_ex(key, val.as_deref(), type_out, data_slice, count_out)
    |                                                                         --------- use occurs due to use in closure
    |
    = note: partial move occurs because value has type `&mut i32`, which does not implement the `Copy` trait
help: borrow this binding in the pattern to avoid moving the value
    |
857 |             Some(ref c) => (*c).max(0) as usize,
    |                  +++

error[E0503]: cannot use `count_tmp` because it was mutably borrowed
   --> src/lib.rs:964:19
    |
959 |         Some(&mut count_tmp)
    |              -------------- `count_tmp` is borrowed here
...
964 |         let cap = count_tmp.max(0) as usize;
    |                   ^^^^^^^^^ use of borrowed `count_tmp`
...
967 |     let code = with_global(|r| r.reg_enum_value_a(hkey, index, type_arg, data_slice, count_arg));
    |                                                                                      --------- borrow later captured here by closure

Some errors have detailed explanations: E0382, E0503.
For more information about an error, try `rustc --explain E0382`.
warning: `w3_b095` (lib) generated 1 warning
error: could not compile `w3_b095` (lib) due to 2 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: variable does not need to be mutable
    --> src/lib.rs:1013:13
     |
1013 |         let mut r = mem();
     |             ----^
     |             |
     |             help: remove this `mut`

warning: `w3_b095` (lib test) generated 2 warnings (1 duplicate)
error: could not compile `w3_b095` (lib test) due to 2 previous errors; 2 warnings emitted
```
| W3-B096 | PASS | 22 | 0 |
| W3-B097 | PASS | 18 | 0 |
| W3-B098 | PASS | 0 | 0 |
| W3-B099 | PASS | 6 | 0 |
| W3-B100 | FAIL | 0 | 0 |

## W3-B100 log (tail)
```
    |

error[E0599]: no method named `to_bits` found for type `i32` in the current scope
   --> src/lib.rs:318:39
    |
318 |         assert_eq!(win64::MINHALF_PTR.to_bits(), 0x8000_0000);
    |                                       ^^^^^^^
    |
help: there is a method `to_be` with a similar name
    |
318 -         assert_eq!(win64::MINHALF_PTR.to_bits(), 0x8000_0000);
318 +         assert_eq!(win64::MINHALF_PTR.to_be(), 0x8000_0000);
    |

error[E0599]: no method named `to_bits` found for type `i32` in the current scope
   --> src/lib.rs:334:38
    |
334 |         assert_eq!(win32::MININT_PTR.to_bits(), 0x8000_0000);
    |                                      ^^^^^^^
    |
help: there is a method `to_be` with a similar name
    |
334 -         assert_eq!(win32::MININT_PTR.to_bits(), 0x8000_0000);
334 +         assert_eq!(win32::MININT_PTR.to_be(), 0x8000_0000);
    |

error[E0599]: no method named `to_bits` found for type `i16` in the current scope
   --> src/lib.rs:338:39
    |
338 |         assert_eq!(win32::MINHALF_PTR.to_bits(), 0x8000);
    |                                       ^^^^^^^
    |
help: there is a method `to_be` with a similar name
    |
338 -         assert_eq!(win32::MINHALF_PTR.to_bits(), 0x8000);
338 +         assert_eq!(win32::MINHALF_PTR.to_be(), 0x8000);
    |

For more information about this error, try `rustc --explain E0599`.
error: could not compile `w3_b100` (lib test) due to 4 previous errors
```
| W3-B101 | FAIL | 0 | 0 |

## W3-B101 log (tail)
```
   Compiling w3_b101 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B101)
error[E0277]: `*const i8` cannot be shared between threads safely
   --> src/lib.rs:482:32
    |
482 |         static __dbch_default: *const ::std::os::raw::c_char =
    |                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `*const i8` cannot be shared between threads safely
...
505 |         crate::DEFAULT_DEBUG_CHANNEL!(dbch_defchan);
    |         ------------------------------------------- in this macro invocation
    |
    = help: the trait `Sync` is not implemented for `*const i8`
    = note: shared static variables must have a type that implements `Sync`
    = note: this error originates in the macro `crate::DEFAULT_DEBUG_CHANNEL` (in Nightly builds, run with -Z macro-backtrace for more info)

warning: unnecessary `unsafe` block
   --> src/lib.rs:583:9
    |
583 |         unsafe {
    |         ^^^^^^ unnecessary `unsafe` block
    |
    = note: `#[warn(unused_unsafe)]` (part of `#[warn(unused)]`) on by default

warning: unnecessary `unsafe` block
   --> src/lib.rs:633:13
    |
633 |             unsafe { std::ptr::addr_of!(dbch_defchan) as *const c_char };
    |             ^^^^^^ unnecessary `unsafe` block

For more information about this error, try `rustc --explain E0277`.
warning: `w3_b101` (lib test) generated 2 warnings
error: could not compile `w3_b101` (lib test) due to 1 previous error; 2 warnings emitted
```
| W3-B102 | FAIL | 0 | 0 |

## W3-B102 log (tail)
```
   Compiling w3_b102 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B102)
error[E0277]: the trait bound `[i8; 128]: Default` is not satisfied
   --> src/lib.rs:215:5
    |
210 | #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    |                                             ------- in this derive macro expansion
...
215 |     pub szAliasName: [CHAR; 128],
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[i8; 128]`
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
error: could not compile `w3_b102` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b102` (lib test) due to 1 previous error
```
| W3-B103 | PASS | 2 | 0 |
| W3-B104 | PASS | 5 | 0 |
| W3-B105 | PASS | 11 | 0 |
| W3-B106 | PASS | 4 | 0 |
| W3-B107 | PASS | 13 | 0 |
| W3-B108 | PASS | 8 | 0 |
| W3-B109 | PASS | 6 | 0 |
| W3-B110 | PASS | 6 | 0 |
| W3-B111 | PASS | 4 | 0 |
| W3-B112 | FAIL | 5 | 2 |

## W3-B112 log (tail)
```
   Compiling w3_b112 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B112)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.26s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b112-94be2ccc7d057aa5)

running 7 tests
test tests::dedup_scalar_and_callback_sizes ... ok
test tests::elf_modref_layout ... ok
test tests::elf_stdcall_stub_is_26_packed_bytes ... ok
test tests::pe_header_struct_layouts ... ok
test tests::pe_modref_layout ... FAILED
test tests::section_header_misc_union_aliases ... FAILED
test tests::pe_header_and_sections_on_synthetic_image ... ok

failures:

---- tests::pe_modref_layout stdout ----

thread 'tests::pe_modref_layout' (446580) panicked at src/lib.rs:589:9:
assertion `left == right` failed
  left: 32
 right: 28
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::section_header_misc_union_aliases stdout ----

thread 'tests::section_header_misc_union_aliases' (446581) panicked at src/lib.rs:656:9:
assertion `left == right` failed
  left: IMAGE_SECTION_HEADER_Misc { PhysicalAddress: 0, VirtualSize: 0 }
 right: IMAGE_SECTION_HEADER_Misc { PhysicalAddress: 305419896, VirtualSize: 305419896 }


failures:
    tests::pe_modref_layout
    tests::section_header_misc_union_aliases

test result: FAILED. 5 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B113 | PASS | 1 | 0 |
| W3-B114 | PASS | 1 | 0 |
| W3-B115 | PASS | 1 | 0 |
| W3-B116 | PASS | 1 | 0 |
| W3-B117 | PASS | 1 | 0 |
| W3-B118 | PASS | 6 | 0 |
| W3-B119 | PASS | 5 | 0 |
| W3-B120 | PASS | 11 | 0 |
| W3-B121 | PASS | 2 | 0 |
| W3-B122 | PASS | 4 | 0 |
| W3-B123 | PASS | 2 | 0 |
| W3-B124 | PASS | 7 | 0 |
| W3-B125 | PASS | 5 | 0 |
| W3-B126 | PASS | 1 | 0 |
| W3-B127 | PASS | 31 | 0 |
| W3-B128 | FAIL | 0 | 0 |

## W3-B128 log (tail)
```
481 |         assert_eq!(hdr.width, 8);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = note: this struct is 1-byte aligned, but the type of this field may require higher alignment
    = note: creating a misaligned reference is undefined behavior (even if that reference is never dereferenced)
    = help: copy the field contents to a local variable, or replace the reference with a raw pointer and use `read_unaligned`/`write_unaligned` (loads and stores via `*p` must be properly aligned even when using raw pointers)

error[E0793]: reference to field of packed struct is unaligned
   --> src/lib.rs:482:9
    |
482 |         assert_eq!(hdr.height, 4);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = note: this struct is 1-byte aligned, but the type of this field may require higher alignment
    = note: creating a misaligned reference is undefined behavior (even if that reference is never dereferenced)
    = help: copy the field contents to a local variable, or replace the reference with a raw pointer and use `read_unaligned`/`write_unaligned` (loads and stores via `*p` must be properly aligned even when using raw pointers)

error[E0793]: reference to field of packed struct is unaligned
   --> src/lib.rs:483:9
    |
483 |         assert_eq!(hdr.bitmapDataSize, 8 * 4 * 4);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = note: this struct is 1-byte aligned, but the type of this field may require higher alignment
    = note: creating a misaligned reference is undefined behavior (even if that reference is never dereferenced)
    = help: copy the field contents to a local variable, or replace the reference with a raw pointer and use `read_unaligned`/`write_unaligned` (loads and stores via `*p` must be properly aligned even when using raw pointers)

error[E0793]: reference to field of packed struct is unaligned
   --> src/lib.rs:484:9
    |
484 |         assert_eq!(hdr.fileSize, 54 + 128);
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |
    = note: this struct is 1-byte aligned, but the type of this field may require higher alignment
    = note: creating a misaligned reference is undefined behavior (even if that reference is never dereferenced)
    = help: copy the field contents to a local variable, or replace the reference with a raw pointer and use `read_unaligned`/`write_unaligned` (loads and stores via `*p` must be properly aligned even when using raw pointers)

Some errors have detailed explanations: E0502, E0793.
For more information about an error, try `rustc --explain E0502`.
error: could not compile `w3_b128` (lib test) due to 20 previous errors
```
| W3-B129 | PASS | 12 | 0 |
| W3-B130 | FAIL | 0 | 0 |

## W3-B130 log (tail)
```
   |
89 |     #[default] PC_ACTIVATE = 63,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
90 |     #[default] PC_INSTALL = 64,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
91 |     #[default] PC_VISIT_WEB_SITE = 65,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
92 |     #[default] PC_REFRESH_LIST = 66,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
93 |     #[default] PC_DEACTIVATE = 67,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
94 |     #[default] PC_ADV_OPT2 = 68,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
95 |     #[default] PC_SPECTATE_GAME = 69,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
96 |     #[default] PC_SPECTATE_GAMES = 70,
   |     ++++++++++
help: make this unit variant default by placing `#[default]` on it
   |
98 |     #[default] PC_BUTTONCOUNT = 71,
   |     ++++++++++

For more information about this error, try `rustc --explain E0665`.
error: could not compile `w3_b130` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b130` (lib test) due to 1 previous error
```
| W3-B131 | FAIL | 0 | 0 |

## W3-B131 log (tail)
```
   Compiling w3_b131 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B131)
error[E0384]: cannot assign twice to immutable variable `c`
   --> src/lib.rs:185:13
    |
185 |             c = data[idx];
    |             ^^^^^^^^^^^^^ cannot assign twice to immutable variable
    |
help: consider making this binding mutable
    |
179 |     let mut c: u8;
    |         +++

For more information about this error, try `rustc --explain E0384`.
error: could not compile `w3_b131` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b131` (lib test) due to 1 previous error
```
| W3-B132 | PASS | 9 | 0 |
| W3-B133 | PASS | 6 | 0 |
| W3-B134 | PASS | 13 | 0 |
| W3-B135 | PASS | 2 | 0 |
| W3-B136 | PASS | 10 | 0 |
| W3-B137 | FAIL | 2 | 1 |

## W3-B137 log (tail)
```
   Compiling w3_b137 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B137)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.09s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b137-4340ea6612b038d8)

running 3 tests
test tests::cmpfunc_accepts_none_and_some ... ok
test tests::typedef_sizes_match_c ... ok
test tests::false_true_verbatim ... FAILED

failures:

---- tests::false_true_verbatim stdout ----

thread 'tests::false_true_verbatim' (449310) panicked at src/lib.rs:86:9:
assertion `left == right` failed
  left: -1
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::false_true_verbatim

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B138 | PASS | 4 | 0 |
| W3-B139 | PASS | 18 | 0 |
| W3-B140 | PASS | 9 | 0 |
| W3-B141 | PASS | 9 | 0 |

## W3-B141 log (tail)
```
   Compiling w3_b141 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B141)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.17s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b141-11e8f3e1ff85eae9)

running 9 tests
test tests::crop_clips_all_sides ... ok
test tests::crop_inside_unchanged ... ok
test tests::crop_disjoint_negative_size_quirk ... ok
test tests::noop_backend_still_tracks_stack ... ok
test tests::pop_empty_is_noop_with_log ... ok
test tests::push_limit_exceeded_at_16 ... ok
test tests::push_outside_previous_passes_negative_size_through ... ok
test tests::push_point_size_overload_matches ... ok
test tests::push_pop_nested_sequence ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
| W3-B142 | FAIL | 0 | 0 |

## W3-B142 log (tail)
```
    = help: consider casting the fn item to a fn pointer: `dummy_mouse_in_rect as unsafe extern "C" fn() -> i32`

error[E0277]: `unsafe extern "C" fn() -> i32 {dummy_mouse_in_rect}` doesn't implement `Debug`
   --> src/lib.rs:806:9
    |
672 |     unsafe extern "C" fn dummy_mouse_in_rect() -> c_int {
    |                          ------------------- consider calling this function
...
806 |         assert_eq!(t.pfnMouseInRect, Some(dummy_mouse_in_rect));
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Debug` is not implemented for fn item `unsafe extern "C" fn() -> i32 {dummy_mouse_in_rect}`
    |
    = help: use parentheses to call this function: `dummy_mouse_in_rect()`

error[E0308]: mismatched types
   --> src/lib.rs:807:42
    |
807 |         assert_eq!(t.pfnAddServerToList, Some(dummy_add_server));
    |                                          ^^^^^^^^^^^^^^^^^^^^^^ expected `Option<unsafe extern "C" fn(..., ...)>`, found `Option<...>`
    |
    = note: expected enum `Option<unsafe extern "C" fn(NetAdr, _)>`
               found enum `Option<unsafe extern "C" fn(NetAdr, _) {dummy_add_server}>`
    = note: fn items are distinct from fn pointers
    = help: consider casting the fn item to a fn pointer: `dummy_add_server as unsafe extern "C" fn(NetAdr, *const i8)`

error: could not compile `w3_b142` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error[E0277]: `unsafe extern "C" fn(NetAdr, *const i8) {dummy_add_server}` doesn't implement `Debug`
   --> src/lib.rs:807:9
    |
671 |     unsafe extern "C" fn dummy_add_server(_adr: NetAdr, _info: *const c_char) {}
    |                          ---------------- consider calling this function
...
807 |         assert_eq!(t.pfnAddServerToList, Some(dummy_add_server));
    |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Debug` is not implemented for fn item `unsafe extern "C" fn(NetAdr, *const i8) {dummy_add_server}`
    |
    = help: use parentheses to call this function: `dummy_add_server(/* NetAdr */, /* *const i8 */)`

Some errors have detailed explanations: E0277, E0308.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w3_b142` (lib test) due to 7 previous errors
```
| W3-B143 | PASS | 17 | 0 |
| W3-B144 | PASS | 16 | 0 |
| W3-B145 | FAIL | 19 | 2 |

## W3-B145 log (tail)
```
test tests::rect_is_inside_contains_inclusive ... ok
test tests::remove_demos_hack ... ok
test tests::remove_last_in_main_stack_closes_menu_or_goes_console ... ok
test tests::remove_marks_closing_and_reactivates_next_nonclosing ... ok
test tests::remove_not_in_stack_logs_but_continues ... ok
test tests::update_closing_window_is_swept_but_active_index_adjusted ... ok
test tests::update_animation_in_finishes_and_draws_out_animates_once ... FAILED
test tests::update_debug_prints_window_stack ... ok
test tests::update_empty_stack_is_noop ... ok
test tests::update_hidden_skipped_transition_drawn ... FAILED
test tests::update_maximized_current_stops_lower_windows_but_they_think ... ok
test tests::update_maximized_middle_window_stops_search_below ... ok
test tests::update_region_test_skips_fully_covered_window ... ok
test tests::vid_init_restores_cursor_only_when_called_once_and_valid ... ok

failures:

---- tests::update_animation_in_finishes_and_draws_out_animates_once stdout ----

thread 'tests::update_animation_in_finishes_and_draws_out_animates_once' (451167) panicked at src/lib.rs:1299:9:
assertion `left == right` failed
  left: 2
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::update_hidden_skipped_transition_drawn stdout ----

thread 'tests::update_hidden_skipped_transition_drawn' (451171) panicked at src/lib.rs:1275:9:
assertion `left == right` failed
  left: 1
 right: 0


failures:
    tests::update_animation_in_finishes_and_draws_out_animates_once
    tests::update_hidden_skipped_transition_drawn

test result: FAILED. 19 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B146 | PASS | 19 | 0 |
| W3-B147 | PASS | 31 | 0 |
| W3-B148 | PASS | 9 | 0 |
| W3-B149 | PASS | 22 | 0 |
| W3-B150 | PASS | 22 | 0 |
| W3-B151 | FAIL | 0 | 0 |

## W3-B151 log (tail)
```
   Compiling w3_b151 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B151)
error: 9 positional arguments in format string, but there are 8 arguments
   --> src/lib.rs:824:31
    |
824 |                 "draw_string:f{},{}x{},h{}:#{:08x}:{}:{}:{}:{}",
    |                               ^^ ^^ ^^  ^^  ^^^^^^ ^^ ^^ ^^ ^^
825 |                 font, size.w, size.h, char_h, color, text, justify, flags
    |                 ----  ------  ------  ------  -----  ----  -------  -----
    |
    = note: for information about formatting flags, visit https://doc.rust-lang.org/std/fmt/index.html

error: 2 positional arguments in format string, but there is 1 argument
    --> src/lib.rs:1175:72
     |
1175 |             env.calls[0].starts_with(&format!("draw_string:f7,736x128,h{}:#fff0b418:Play:{}:", UI_BIG_CHAR_HEIGHT)),
     |                                                                        ^^                ^^    ------------------

error: could not compile `w3_b151` (lib test) due to 2 previous errors
```
| W3-B152 | FAIL | 20 | 2 |

## W3-B152 log (tail)
```
test tests::draw_focused_variants ... FAILED
test tests::draw_no_focus_empty_or_check ... ok
test tests::draw_status_notify_positions ... ok
test tests::draw_text_flags_shadow_only_with_dropshadow ... FAILED
test tests::key_down_does_not_toggle_by_default ... ok
test tests::key_up_enter_toggles_on_release_order ... ok
test tests::link_cvar_forces_value_type_and_updates ... ok
test tests::mouse_gate_requires_mouse_focus ... ok
test tests::mouseonly_blocks_keyboard_not_mouse ... ok
test tests::set_cvar_value_immediate_write ... ok
test tests::set_picture_custom ... ok
test tests::silent_suppresses_sound_but_toggles ... ok
test tests::string_cvar_path_and_truncation ... ok
test tests::unpack_rgb_matches_utils_h ... ok
test tests::update_cvar_get_hook_quirk_skips_update_editable ... ok
test tests::update_editable_from_cvar_float ... ok
test tests::vid_init_text_geometry_and_color ... ok
test tests::write_cvar_hook_suppresses_engine_set ... ok

failures:

---- tests::draw_focused_variants stdout ----

thread 'tests::draw_focused_variants' (452334) panicked at src/lib.rs:1429:9:
assertion failed: r.log[1].starts_with("pic:gfx/shell/cb_checked")
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::draw_text_flags_shadow_only_with_dropshadow stdout ----

thread 'tests::draw_text_flags_shadow_only_with_dropshadow' (452338) panicked at src/lib.rs:1474:9:
["str:f1@58,20/77x26 '' col=0xff7f7f7f ch=26 al=5 fl=5", "pic:gfx/shell/cb_empty col=0xffffffff mode=QM_DRAWNORMAL"]


failures:
    tests::draw_focused_variants
    tests::draw_text_flags_shadow_only_with_dropshadow

test result: FAILED. 20 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B153 | PASS | 15 | 0 |
| W3-B154 | PASS | 34 | 0 |
| W3-B155 | FAIL | 0 | 0 |

## W3-B155 log (tail)
```
   Compiling w3_b155 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B155)
error[E0499]: cannot borrow `mock` as mutable more than once at a time
    --> src/lib.rs:1254:27
     |
1254 |         f.show(&mut mock, &mut mock);
     |           ---- ---------  ^^^^^^^^^ second mutable borrow occurs here
     |           |    |
     |           |    first mutable borrow occurs here
     |           first borrow later used by call

error[E0499]: cannot borrow `mock` as mutable more than once at a time
    --> src/lib.rs:1265:27
     |
1265 |         f.hide(&mut mock, &mut mock);
     |           ---- ---------  ^^^^^^^^^ second mutable borrow occurs here
     |           |    |
     |           |    first mutable borrow occurs here
     |           first borrow later used by call

error[E0499]: cannot borrow `mock` as mutable more than once at a time
    --> src/lib.rs:1273:27
     |
1273 |         f.hide(&mut mock, &mut mock);
     |           ---- ---------  ^^^^^^^^^ second mutable borrow occurs here
     |           |    |
     |           |    first mutable borrow occurs here
     |           first borrow later used by call

error[E0499]: cannot borrow `mock` as mutable more than once at a time
    --> src/lib.rs:1303:46
     |
1303 |         assert!(!f.draw_animation(&mut mock, &mut mock));
     |                    -------------- ---------  ^^^^^^^^^ second mutable borrow occurs here
     |                    |              |
     |                    |              first mutable borrow occurs here
     |                    first borrow later used by call

For more information about this error, try `rustc --explain E0499`.
error: could not compile `w3_b155` (lib test) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
```
| W3-B156 | FAIL | 20 | 2 |

## W3-B156 log (tail)
```
test tests::grayed_cursor_item_gets_no_key_but_navigation_proceeds ... ok
test tests::init_loads_res_once_and_hooks_fire ... ok
test tests::key_dispatch_and_release_tracking ... ok
test tests::load_res_failures ... ok
test tests::load_res_happy_path_and_unknown_skip ... ok
test tests::load_res_self_tag_goes_to_base_key_value ... ok
test tests::mouse_key_checked_against_item_bounds ... ok
test tests::mouse_move_hover_sets_cursor_focus_and_time ... ok
test tests::named_events_register_and_find ... ok
test tests::mouse_move_invisible_item_with_focus_updates_last_focus ... FAILED
test tests::navigation_skips_hidden_inactive_mouseonly_and_wraps ... ok
test tests::navigation_without_wrap_returns_false_but_cursor_still_wraps ... ok
test tests::remove_item_clears_parent_and_bounds ... ok
test tests::set_cursor_validation_and_to_item ... ok

failures:

---- tests::draw_skips_hidden_and_border_clip_rect stdout ----

thread 'tests::draw_skips_hidden_and_border_clip_rect' (453012) panicked at src/lib.rs:1828:9:
assertion `left == right` failed
  left: 1
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::mouse_move_invisible_item_with_focus_updates_last_focus stdout ----

thread 'tests::mouse_move_invisible_item_with_focus_updates_last_focus' (453024) panicked at src/lib.rs:1809:9:
assertion `left != right` failed
  left: 0
 right: 0


failures:
    tests::draw_skips_hidden_and_border_clip_rect
    tests::mouse_move_invisible_item_with_focus_updates_last_focus

test result: FAILED. 20 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B157 | PASS | 10 | 0 |
| W3-B158 | PASS | 41 | 0 |
| W3-B159 | PASS | 25 | 0 |
| W3-B160 | PASS | 7 | 0 |
| W3-B161 | FAIL | 0 | 0 |

## W3-B161 log (tail)
```
...
1312 |     impl ScrollItem for SpyItem {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^ `SpyItem`
note: required by a bound in `ScrollView`
    --> src/lib.rs:524:26
     |
 524 | pub struct ScrollView<I: ScrollItem = BaseItemCore> {
     |                          ^^^^^^^^^^ required by this bound in `ScrollView`
help: consider giving `v` an explicit type, where the type for type parameter `I` is specified
     |
1124 |         let mut v: ScrollView<I> = ScrollView::new();
     |                  +++++++++++++++

error[E0283]: type annotations needed for `ScrollView<_>`
    --> src/lib.rs:1363:13
     |
1363 |         let mut v = ScrollView::new();
     |             ^^^^^   ---------- type must be known at this point
     |
     = note: the type must implement `ScrollItem`
help: the following types implement trait `ScrollItem`
    --> src/lib.rs:327:1
     |
 327 | impl ScrollItem for BaseItemCore {
     | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `BaseItemCore`
...
1312 |     impl ScrollItem for SpyItem {
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^ `SpyItem`
note: required by a bound in `ScrollView`
    --> src/lib.rs:524:26
     |
 524 | pub struct ScrollView<I: ScrollItem = BaseItemCore> {
     |                          ^^^^^^^^^^ required by this bound in `ScrollView`
help: consider giving `v` an explicit type, where the type for type parameter `I` is specified
     |
1363 |         let mut v: ScrollView<I> = ScrollView::new();
     |                  +++++++++++++++

For more information about this error, try `rustc --explain E0283`.
error: could not compile `w3_b161` (lib test) due to 2 previous errors
```
| W3-B162 | FAIL | 17 | 1 |

## W3-B162 log (tail)
```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.27s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b162-c517c6c06c0bae3c)

running 18 tests
test tests::color_set_default_only_first ... ok
test tests::ctor_defaults ... ok
test tests::draw_basic_rect_pic_string_focus ... ok
test tests::draw_status_notify_text ... ok
test tests::key_down_arrows_notify_buzz_and_boundary ... ok
test tests::key_down_mouse_press_math_and_outside ... ok
test tests::link_cvar_value_immediate_and_not ... ok
test tests::draw_drag_outside_expanded_rect_releases_without_notify ... ok
test tests::key_up_flushes_only_when_keeping_and_always_true ... ok
test tests::draw_drag_inside_expanded_rect_updates_before_draw ... FAILED
test tests::noop_backend_pure_math ... ok
test tests::pure_math_press_drag_and_slider_x ... ok
test tests::pure_helpers_bound_and_cursor_in_rect ... ok
test tests::set_char_size_variants ... ok
test tests::setup_no_recompute_and_set_current_value_clamp ... ok
test tests::silent_suppresses_sounds_but_not_notify ... ok
test tests::update_editable_no_clamp_then_draw_clamps ... ok
test tests::vid_init_steps_center_range_clamp_and_colors ... ok

failures:

---- tests::draw_drag_inside_expanded_rect_updates_before_draw stdout ----

thread 'tests::draw_drag_inside_expanded_rect_updates_before_draw' (453884) panicked at src/lib.rs:1227:9:
assertion `left == right` failed
  left: 0
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::draw_drag_inside_expanded_rect_updates_before_draw

test result: FAILED. 17 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B163 | FAIL | 0 | 0 |

## W3-B163 log (tail)
```
error: literal out of range for `i32`
    --> src/lib.rs:1269:58
     |
1269 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDD, UI_RIGHTARROW)));
     |                                                          ^^^^^^^^^^
     |
     = note: the literal `0xAABBCCDD` (decimal `2864434397`) does not fit into the type `i32` and will become `-1430532899i32`
     = help: consider using the type `u32` instead
help: to use as a negative number (decimal `-1430532899`), consider using the type `u32` for the literal and cast it to `i32`
     |
1269 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32 as i32, UI_RIGHTARROW)));
     |                                                                    ++++++++++

error: literal out of range for `i32`
    --> src/lib.rs:1286:58
     |
1286 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDD, UI_LEFTARROWFOCUS)), "{}", out);
     |                                                          ^^^^^^^^^^
     |
     = note: the literal `0xAABBCCDD` (decimal `2864434397`) does not fit into the type `i32` and will become `-1430532899i32`
     = help: consider using the type `u32` instead
help: to use as a negative number (decimal `-1430532899`), consider using the type `u32` for the literal and cast it to `i32`
     |
1286 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32 as i32, UI_LEFTARROWFOCUS)), "{}", out);
     |                                                                    ++++++++++

error: literal out of range for `i32`
    --> src/lib.rs:1287:58
     |
1287 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDD, UI_RIGHTARROW)));
     |                                                          ^^^^^^^^^^
     |
     = note: the literal `0xAABBCCDD` (decimal `2864434397`) does not fit into the type `i32` and will become `-1430532899i32`
     = help: consider using the type `u32` instead
help: to use as a negative number (decimal `-1430532899`), consider using the type `u32` for the literal and cast it to `i32`
     |
1287 |         assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32 as i32, UI_RIGHTARROW)));
     |                                                                    ++++++++++

error: could not compile `w3_b163` (lib test) due to 4 previous errors
```
| W3-B164 | PASS | 22 | 0 |
| W3-B165 | FAIL | 16 | 1 |

## W3-B165 log (tail)
```
   Compiling w3_b165 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B165)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.38s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b165-883d0b99cecf08ff)

running 17 tests
test tests::ctor_defaults ... ok
test tests::draw_header_sort_icon_shifts_text ... ok
test tests::draw_image_cell_mode ... ok
test tests::draw_smoke_headers_and_rows ... ok
test tests::header_and_width_bounds ... ok
test tests::key_down_mouse_track_starts_sliding ... ok
test tests::key_down_navigation_and_delete ... ok
test tests::key_up_enter_activates ... ok
test tests::key_up_mouse_header_sort_toggle ... ok
test tests::key_up_mouse_row_and_double_click ... ok
test tests::move_cursor_bounds ... ok
test tests::move_view_quirk ... ok
test tests::set_current_index_bound_inclusive_rows ... ok
test tests::set_model_calls_update ... ok
test tests::sorting_supported_and_unsupported ... ok
test tests::vid_init_fixed_summ_scaled ... ok
test tests::vid_init_geometry ... FAILED

failures:

---- tests::vid_init_geometry stdout ----

thread 'tests::vid_init_geometry' (454294) panicked at src/lib.rs:1727:9:
assertion `left == right` failed
  left: 98
 right: 115
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::vid_init_geometry

test result: FAILED. 16 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B166 | PASS | 14 | 0 |
| W3-B167 | FAIL | 19 | 2 |

## W3-B167 log (tail)
```
test tests::draw_fills_dim_then_base_draw ... ok
test tests::highlight_choice_table ... ok
test tests::init_alert_has_no_no_item_but_defaults_both_buttons ... ok
test tests::init_installs_ok_cancel_noop_bg_and_items ... ok
test tests::init_preserves_preset_buttons_and_callbacks_and_is_guarded ... ok
test tests::is_escape_table_and_noop_backend ... ok
test tests::key_down_escape_hides_then_calls_negative_and_returns_true ... ok
test tests::key_down_other_goes_to_base_verbatim ... ok
test tests::make_open_event_toggles_visibility_both_ways ... ok
test tests::release_yes_no_autohide_order_and_callbacks ... ok
test tests::set_buttons_extrawidth_math_including_odd_negative ... ok
test tests::set_message_goes_to_dlg_message_name ... ok
test tests::show_message_box_input_branch_second_call_keeps_setup_reapplies_coord ... ok
test tests::show_message_box_alert_branch ... FAILED
test tests::show_message_box_input_devices_branch ... FAILED
test tests::vid_init_places_dialog_and_message ... ok
test tests::void_callback_variant_invokes_without_target ... ok
test tests::show_message_box_truncates_to_1023_bytes ... ok

failures:

---- tests::show_message_box_alert_branch stdout ----

thread 'tests::show_message_box_alert_branch' (454607) panicked at src/lib.rs:1592:9:
assertion failed: !state.input_dev_box().is_visible()
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::show_message_box_input_devices_branch stdout ----

thread 'tests::show_message_box_input_devices_branch' (454609) panicked at src/lib.rs:1631:13:
assertion failed: !state.alert_box().is_visible()


failures:
    tests::show_message_box_alert_branch
    tests::show_message_box_input_devices_branch

test result: FAILED. 19 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B168 | FAIL | 0 | 0 |

## W3-B168 log (tail)
```
    |                   -------------------- ---- borrow occurs due to use of `*data` in closure
    |                   |
    |                   `*data` is borrowed here
160 |     let put_u16 = |off: usize, v: u16| data[off..off + 2].copy_from_slice(&v.to_le_bytes());
161 |     data[0] = b'B';
    |     ^^^^^^^ use of borrowed `*data`
162 |     data[1] = b'M';
163 |     put_u32(2, file_size);
    |     ------- borrow later used here

error[E0506]: cannot assign to `data[_]` because it is borrowed
   --> src/lib.rs:161:5
    |
159 |     let put_u32 = |off: usize, v: u32| data[off..off + 4].copy_from_slice(&v.to_le_bytes());
    |                   -------------------- ---- borrow occurs due to use in closure
    |                   |
    |                   `data[_]` is borrowed here
160 |     let put_u16 = |off: usize, v: u16| data[off..off + 2].copy_from_slice(&v.to_le_bytes());
161 |     data[0] = b'B';
    |     ^^^^^^^^^^^^^^ `data[_]` is assigned to here but it was already borrowed
162 |     data[1] = b'M';
163 |     put_u32(2, file_size);
    |     ------- borrow later used here

Some errors have detailed explanations: E0503, E0506, E0524, E0596.
For more information about an error, try `rustc --explain E0503`.
error: could not compile `w3_b168` (lib) due to 5 previous errors
warning: build failed, waiting for other jobs to finish...
warning: variable does not need to be mutable
    --> src/lib.rs:1367:13
     |
1367 |         let mut core0 = BaseFontCore::new();
     |             ----^^^^^
     |             |
     |             help: remove this `mut`
     |
     = note: `#[warn(unused_mut)]` (part of `#[warn(unused)]`) on by default

warning: `w3_b168` (lib test) generated 1 warning
error: could not compile `w3_b168` (lib test) due to 5 previous errors; 1 warning emitted
```
| W3-B169 | PASS | 16 | 0 |
| W3-B170 | FAIL | 0 | 0 |

## W3-B170 log (tail)
```
   Compiling w3_b170 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B170)
error: lifetime may not live long enough
   --> src/lib.rs:634:30
    |
628 |     fn get_ifont_from_handle_mut(&mut self, font: HFont) -> Option<&mut dyn BaseFont> {
    |                                  - let's call the lifetime of this reference `'1`
...
634 |             .and_then(|slot| slot.as_deref_mut())
    |                              ^^^^^^^^^^^^^^^^^^^ returning this value requires that `'1` must outlive `'static`
    |
help: to declare that the trait object captures data from argument `self`, you can add an explicit `'_` lifetime bound
    |
628 |     fn get_ifont_from_handle_mut(&mut self, font: HFont) -> Option<&mut dyn BaseFont + '_> {
    |                                                                                      ++++
help: consider adding 'move' keyword before the nested closure
    |
634 |             .and_then(move |slot| slot.as_deref_mut())
    |                       ++++

error[E0596]: cannot borrow `*self` as mutable, as it is behind a `&` reference
   --> src/lib.rs:993:26
    |
993 |         if let Some(f) = self.get_ifont_from_handle_mut(font_handle) {
    |                          ^^^^ `self` is a `&` reference, so it cannot be borrowed as mutable
    |
help: consider changing this to be a mutable reference
    |
992 |     pub fn upload_texture_for_font(&mut self, font_handle: HFont) {
    |                                     +++

For more information about this error, try `rustc --explain E0596`.
error: could not compile `w3_b170` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b170` (lib test) due to 2 previous errors
```
| W3-B171 | PASS | 9 | 0 |
| W3-B172 | FAIL | 16 | 2 |

## W3-B172 log (tail)
```
test tests::constants_match_system_headers ... ok
test tests::adjust_abc_widths_matches_c_quirks ... FAILED
test tests::create_find_fail_clears_name_but_keeps_fields ... ok
test tests::create_new_face_fail_keeps_name ... ok
test tests::create_no_match_also_clears_name ... ok
test tests::create_success_sets_metrics_and_spec ... ok
test tests::find_font_data_file_truncates_to_buffer ... ok
test tests::get_char_rgba_blits_white_on_alpha_with_offset ... ok
test tests::get_char_rgba_without_face_leaves_draw_size ... ok
test tests::glyph_clip_matches_c_formulas ... ok
test tests::name_truncated_to_31_chars ... ok
test tests::pack_rgba_layout ... ok
test tests::pixel_rounds_up_including_negatives ... FAILED
test tests::unimplemented_stubs_constructible ... ok

failures:

---- tests::adjust_abc_widths_matches_c_quirks stdout ----

thread 'tests::adjust_abc_widths_matches_c_quirks' (455113) panicked at src/lib.rs:1095:9:
assertion `left == right` failed
  left: (-3, 12, 1)
 right: (-3, 12, -1)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::pixel_rounds_up_including_negatives stdout ----

thread 'tests::pixel_rounds_up_including_negatives' (455125) panicked at src/lib.rs:1084:9:
assertion `left == right` failed
  left: -1
 right: 0


failures:
    tests::adjust_abc_widths_matches_c_quirks
    tests::pixel_rounds_up_including_negatives

test result: FAILED. 16 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B173 | PASS | 12 | 0 |
| W3-B174 | PASS | 19 | 0 |
| W3-B175 | PASS | 8 | 0 |
| W3-B176 | PASS | 11 | 0 |
| W3-B177 | PASS | 10 | 0 |
| W3-B178 | PASS | 10 | 0 |
| W3-B179 | FAIL | 0 | 0 |

## W3-B179 log (tail)
```
   Compiling w3_b179 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B179)
warning: unused import: `std::collections::HashMap`
  --> src/lib.rs:28:5
   |
28 | use std::collections::HashMap;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: `#[warn(unused_imports)]` (part of `#[warn(unused)]`) on by default

error[E0308]: mismatched types
   --> src/lib.rs:320:18
    |
320 |     Disconnect = PC_DISCONNECT,
    |                  ^^^^^^^^^^^^^ expected `isize`, found `i32`
    |
    = note: enum variant discriminant can only be of a primitive type compatible with the enum's `repr`

error[E0308]: mismatched types
   --> src/lib.rs:321:15
    |
321 |     Console = PC_CONSOLE,
    |               ^^^^^^^^^^ expected `isize`, found `i32`
    |
    = note: enum variant discriminant can only be of a primitive type compatible with the enum's `repr`

For more information about this error, try `rustc --explain E0308`.
warning: `w3_b179` (lib) generated 1 warning
error: could not compile `w3_b179` (lib) due to 2 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b179` (lib test) due to 2 previous errors
```
| W3-B180 | PASS | 15 | 0 |
| W3-B181 | PASS | 15 | 0 |
| W3-B182 | PASS | 20 | 0 |
| W3-B183 | PASS | 15 | 0 |
| W3-B184 | PASS | 11 | 0 |
| W3-B185 | PASS | 21 | 0 |
| W3-B186 | PASS | 11 | 0 |
| W3-B187 | PASS | 11 | 0 |
| W3-B188 | PASS | 9 | 0 |
| W3-B189 | PASS | 25 | 0 |
| W3-B190 | FAIL | 0 | 0 |

## W3-B190 log (tail)
```
    |
694 | #[derive(Clone, Debug, Default, PartialEq, Eq)]
    |                                 --------- in this derive macro expansion
695 | pub struct MenuBackgroundBitmap {
696 |     pub base: MenuBaseItem,
    |     ^^^^^^^^^^^^^^^^^^^^^^
    |
note: an implementation of `PartialEq` might be missing for `MenuBaseItem`
   --> src/lib.rs:461:1
    |
461 | pub struct MenuBaseItem {
    | ^^^^^^^^^^^^^^^^^^^^^^^ must implement `PartialEq`
help: consider annotating `MenuBaseItem` with `#[derive(PartialEq)]`
    |
461 + #[derive(PartialEq)]
462 | pub struct MenuBaseItem {
    |

error[E0277]: the trait bound `MenuBaseItem: Eq` is not satisfied
   --> src/lib.rs:696:5
    |
694 | #[derive(Clone, Debug, Default, PartialEq, Eq)]
    |                                            -- in this derive macro expansion
695 | pub struct MenuBackgroundBitmap {
696 |     pub base: MenuBaseItem,
    |     ^^^^^^^^^^^^^^^^^^^^^^ the trait `Eq` is not implemented for `MenuBaseItem`
    |
note: required by a bound in `std::cmp::AssertParamIsEq`
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/cmp.rs:380:0
help: consider annotating `MenuBaseItem` with `#[derive(Eq)]`
    |
461 + #[derive(Eq)]
462 | pub struct MenuBaseItem {
    |

Some errors have detailed explanations: E0277, E0369.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `w3_b190` (lib) due to 4 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b190` (lib test) due to 4 previous errors
```
| W3-B191 | PASS | 13 | 0 |
| W3-B192 | PASS | 9 | 0 |
| W3-B193 | FAIL | 0 | 0 |

## W3-B193 log (tail)
```
   Compiling w3_b193 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B193)
error[E0277]: `(dyn MenuWindow + 'static)` doesn't implement `Debug`
   --> src/lib.rs:433:5
    |
424 | #[derive(Debug)]
    |          ----- in this derive macro expansion
...
433 |     pub p_caller: Option<CallerRef>,
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `Debug` is not implemented for `(dyn MenuWindow + 'static)`
    |
help: the following other types implement trait `Debug`
   --> /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/any.rs:152:0
    |
    = note: `dyn Any`
   ::: /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/any.rs:162:0
    |
    = note: `dyn Any + Send`
   ::: /rustc/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/core/src/any.rs:169:0
    |
    = note: `dyn Any + Send + Sync`

For more information about this error, try `rustc --explain E0277`.
error: could not compile `w3_b193` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b193` (lib test) due to 1 previous error
```
| W3-B194 | FAIL | 15 | 1 |

## W3-B194 log (tail)
```
   Compiling w3_b194 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B194)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.46s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b194-ba1851e17aac6f65)

running 16 tests
test tests::apply_color_to_logo_preview_cases ... ok
test tests::helpers_file_base_and_stricmp ... ok
test tests::logo_colors_table ... ok
test tests::init_defaults_items_and_rects ... ok
test tests::logos_list_update_remapped ... ok
test tests::logo_preview_draw_cases ... ok
test tests::init_hlrally_nomodels_oldengine_empty ... ok
test tests::model_list_update_and_cap ... FAILED
test tests::precache_and_menu_entry_and_game_options ... ok
test tests::reload_order ... ok
test tests::save_and_pop_invalid_then_valid ... ok
test tests::update_logo_normal_empty_and_none ... ok
test tests::set_config_order_and_new_logo ... ok
test tests::update_model_custom_and_player ... ok
test tests::update_model_without_model_forces_display ... ok
test tests::write_new_logo_disabled_and_missing_bmp ... ok

failures:

---- tests::model_list_update_and_cap stdout ----

thread 'tests::model_list_update_and_cap' (459429) panicked at src/lib.rs:1463:9:
assertion `left == right` failed
  left: 1
 right: 63
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::model_list_update_and_cap

test result: FAILED. 15 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B195 | PASS | 12 | 0 |
| W3-B196 | PASS | 16 | 0 |
| W3-B197 | PASS | 8 | 0 |
| W3-B198 | FAIL | 20 | 1 |

## W3-B198 log (tail)
```
running 21 tests
test tests::bitmask_checkboxes_drive_curflags ... ok
test tests::delete_and_reset_commands ... ok
test tests::escape_command_quotes_scripting_and_len ... ok
test tests::flag_constants_match_mobility_int ... ok
test tests::color_packing_and_preview_draw ... ok
test tests::model_update_requires_initialized_and_issues_commands ... ok
test tests::init_sets_widgets_and_item_order ... ok
test tests::slider_clamps_like_c ... ok
test tests::exit_done_cancel_editor_and_presses ... ok
test tests::file_dialog_patterns_and_callback ... ok
test tests::precache_menu_and_get_button_list ... ok
test tests::save_new_button_commands_and_clears_name ... ok
test tests::msg_boxes_dispatch ... ok
test tests::save_escapes_dollar_only_with_scripting ... ok
test tests::save_existing_button_commands ... ok
test tests::model_add_gated_by_getting_list_and_truncates ... ok
test tests::update_texture_hash_and_empty_give_zero ... ok
test tests::sp_mp_mutually_exclusive ... FAILED
test tests::vid_init_coordinates ... ok
test tests::update_fields_empty_list_is_zero_entry ... ok
test tests::update_fields_from_entry ... ok

failures:

---- tests::sp_mp_mutually_exclusive stdout ----

thread 'tests::sp_mp_mutually_exclusive' (460744) panicked at src/lib.rs:1501:9:
assertion `left != right` failed
  left: 0
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::sp_mp_mutually_exclusive

test result: FAILED. 20 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B199 | PASS | 14 | 0 |
| W3-B200 | PASS | 24 | 0 |
| W3-B201 | PASS | 8 | 0 |
| W3-B202 | PASS | 32 | 0 |
| W3-B203 | PASS | 11 | 0 |
| W3-B204 | FAIL | 9 | 1 |

## W3-B204 log (tail)
```
   Compiling w3_b204 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B204)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.23s
     Running unittests src/lib.rs (/tmp/opencode/batch-target/debug/deps/w3_b204-5bb8d4dca3eb5575)

running 10 tests
test tests::init_loads_all_pics_in_order ... ok
test tests::init_sets_scroll_view_rect_and_adds_background_then_scroll_view ... ok
test tests::init_sets_bmp_fields_per_original ... ok
test tests::new_zoo_is_example_menu_with_declared_but_unused_members ... ok
test tests::ok_and_cancel_commands_hide_menu ... ok
test tests::init_stacks_bmp_by_previous_y_plus_current_height ... ok
test tests::pack_rgba_packs_argb_like_utils_h ... ok
test tests::pics_table_matches_original_order_and_count ... FAILED
test tests::vid_init_and_precache_are_noops_ui_zoo_menu_shows ... ok
test tests::repeat_init_has_no_guard_like_original ... ok

failures:

---- tests::pics_table_matches_original_order_and_count stdout ----

thread 'tests::pics_table_matches_original_order_and_count' (461790) panicked at src/lib.rs:449:9:
assertion `left == right` failed
  left: "gfx/shell/head_video.tga"
 right: "gfx/shell/head_touch.tga"
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    tests::pics_table_matches_original_order_and_count

test result: FAILED. 9 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B205 | PASS | 12 | 0 |
| W3-B206 | PASS | 34 | 0 |
| W3-B207 | PASS | 15 | 0 |
| W3-B208 | PASS | 10 | 0 |
| W3-B209 | PASS | 10 | 0 |
| W3-B210 | PASS | 9 | 0 |
| W3-B211 | FAIL | 0 | 0 |

## W3-B211 log (tail)
```
   Compiling w3_b211 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B211)
error: expected item, found `!`
  --> src/lib.rs:24:1
   |
24 | !
   | ^ expected item
   |
   = note: for a full list of items that can appear in modules, see <https://doc.rust-lang.org/reference/items.html>

error: could not compile `w3_b211` (lib test) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b211` (lib) due to 1 previous error
```
| W3-B212 | PASS | 15 | 0 |
| W3-B213 | PASS | 13 | 0 |
| W3-B214 | FAIL | 0 | 0 |

## W3-B214 log (tail)
```
     |        |             |
     |        |             unsatisfied trait bound introduced here
     |        unsatisfied trait bound introduced here
 167 |     H: Fn(&K) -> u32,
     |        ^^^^^^^^^^^^^
     |        |         |
     |        |         unsatisfied trait bound introduced here
     |        unsatisfied trait bound introduced here

error[E0599]: the method `element_mut` exists for mutable reference `&mut CUtlHashMap<K, T, L, H>`, but its trait bounds were not satisfied
    --> src/lib.rs:1011:14
     |
1011 |         self.element_mut(i)
     |              ^^^^^^^^^^^ method cannot be called on `&mut CUtlHashMap<K, T, L, H>` due to unsatisfied trait bounds
     |
note: the following trait bounds were not satisfied:
      `H: Fn<(&K,)>`
      `H: FnOnce<(&K,)>`
      `L: Fn<(&K, &K)>`
      `L: FnOnce<(&K, &K)>`
    --> src/lib.rs:166:8
     |
 164 | impl<K, T, L, H> CUtlHashMap<K, T, L, H>
     |                  -----------------------
 165 | where
 166 |     L: Fn(&K, &K) -> bool,
     |        ^^^^^^^^^^^^^^^^^^
     |        |             |
     |        |             unsatisfied trait bound introduced here
     |        unsatisfied trait bound introduced here
 167 |     H: Fn(&K) -> u32,
     |        ^^^^^^^^^^^^^
     |        |         |
     |        |         unsatisfied trait bound introduced here
     |        unsatisfied trait bound introduced here

For more information about this error, try `rustc --explain E0599`.
error: could not compile `w3_b214` (lib) due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
error: could not compile `w3_b214` (lib test) due to 2 previous errors
```
| W3-B215 | FAIL | 23 | 1 |

## W3-B215 log (tail)
```
running 24 tests
test tests::add_to_tail_and_head_order ... ok
test tests::alloc_multilist_marks_invalid_links ... ok
test tests::calc_new_allocation_count_rules ... ok
test tests::alloc_not_in_list_until_linked ... ok
test tests::debug_prints_items ... ok
test tests::doubling_growth_and_init_size ... ok
test tests::destructors_run_on_remove_and_remove_all ... ok
test tests::empty_list ... ok
test tests::element_of_freed_slot_panics - should panic ... ok
test tests::ensure_capacity_exact ... ok
test tests::external_capacity_no_grow ... ok
test tests::external_overflow_panics - should panic ... ok
test tests::find_and_remove ... ok
test tests::fixed_grow_size_allocation_counts ... ok
test tests::free_slot_reuse_lifo ... FAILED
test tests::insert_before_after ... ok
test tests::link_move_within_list ... ok
test tests::purge_growable_zeroes_allocation ... ok
test tests::remove_all_keeps_total_and_reuses_from_zero ... ok
test tests::remove_from_empty_head_panics - should panic ... ok
test tests::remove_head_tail_middle ... ok
test tests::swap_lists ... ok
test tests::traversal_aliases_and_iterator_prev ... ok
test tests::unsigned_and_small_index_types ... ok

failures:

---- tests::free_slot_reuse_lifo stdout ----

thread 'tests::free_slot_reuse_lifo' (463421) panicked at src/lib.rs:339:9:
CUtlLinkedList::Previous: invalid index 1


failures:
    tests::free_slot_reuse_lifo

test result: FAILED. 23 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B216 | PASS | 30 | 0 |
| W3-B217 | PASS | 45 | 0 |
| W3-B218 | FAIL | 0 | 0 |

## W3-B218 log (tail)
```
   Compiling w3_b218 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B218)
error[E0308]: mismatched types
   --> src/lib.rs:828:26
    |
821 |         let mut q = CUtlPriorityQueue::new(0, 0, move |a: &i32, b: &i32| {
    |                                                  ----------------------- the found closure
...
828 |         assert_eq!(drain(&mut q), vec![7, 2, 1]);
    |                    ----- ^^^^^^ expected `&mut CUtlPriorityQueue<i32, ...>`, found `&mut CUtlPriorityQueue<i32, ..., _>`
    |                    |
    |                    arguments to this function are incorrect
    |
    = note: expected mutable reference `&mut CUtlPriorityQueue<_, for<'a, 'b> fn(&'a i32, &'b i32) -> bool, CDefUtlPriorityQueueSetIndexFunc<i32>>`
               found mutable reference `&mut CUtlPriorityQueue<_, {closure@src/lib.rs:821:50: 821:73}, _>`
note: function defined here
   --> src/lib.rs:554:8
    |
554 |     fn drain(q: &mut CUtlPriorityQueue<i32>) -> Vec<i32> {
    |        ^^^^^ ------------------------------

For more information about this error, try `rustc --explain E0308`.
error: could not compile `w3_b218` (lib test) due to 1 previous error
```
| W3-B219 | FAIL | 0 | 0 |

## W3-B219 log (tail)
```
    |     ||
    |     |unconstrained type parameter
    |     help: remove the unused type parameter `T`

error[E0207]: the type parameter `L` is not constrained by the impl trait, self type, or predicates
   --> src/lib.rs:618:9
    |
618 | impl<T, L, E> Default for CUtlRBTree<T, fn(&T, &T) -> bool, CDefRBTreeBalanceListener> {
    |         ^--
    |         |
    |         unconstrained type parameter
    |         help: remove the unused type parameter `L`

error[E0207]: the type parameter `E` is not constrained by the impl trait, self type, or predicates
   --> src/lib.rs:618:12
    |
618 | impl<T, L, E> Default for CUtlRBTree<T, fn(&T, &T) -> bool, CDefRBTreeBalanceListener> {
    |          --^
    |          | |
    |          | unconstrained type parameter
    |          help: remove the unused type parameter `E`

error[E0119]: conflicting implementations of trait `CloneRef<_>` for type `&_`
    --> src/lib.rs:1363:1
     |
1358 |   impl<T: Clone> CloneRef<T> for &T {
     |   --------------------------------- first implementation here
...
1363 | / impl<T> CloneRef<T> for &T
1364 | | where
1365 | |     T: Copy,
     | |____________^ conflicting implementation for `&_`

Some errors have detailed explanations: E0119, E0207, E0255, E0404.
For more information about an error, try `rustc --explain E0119`.
warning: `w3_b219` (lib test) generated 1 warning (1 duplicate)
error: could not compile `w3_b219` (lib test) due to 7 previous errors; 1 warning emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b219` (lib) generated 1 warning
error: could not compile `w3_b219` (lib) due to 7 previous errors; 1 warning emitted
```
| W3-B220 | FAIL | 28 | 2 |

## W3-B220 log (tail)
```
test tests::hash_properties ... ok
test tests::hashing ... FAILED
test tests::index_of_starts_ends ... ok
test tests::preallocated_is_valid_empty ... ok
test tests::remove_and_trim_whitespace ... ok
test tests::replace_caseless_cases ... ok
test tests::replace_char_cases ... ok
test tests::replace_string_cases ... ok
test tests::replace_whole_string_gives_valid_empty ... ok
test tests::secure_zero_and_wipe ... ok
test tests::set_value_null_and_empty_are_invalid ... ok
test tests::set_value_truncates_at_interior_nul ... ok
test tests::swap_and_detach_and_set_ptr ... ok
test tests::truncate_utf8_ascii ... ok
test tests::truncate_utf8_invalid_sequences ... ok
test tests::truncate_utf8_reproduces_original_off_by_one ... FAILED

failures:

---- tests::hashing stdout ----

thread 'tests::hashing' (464040) panicked at src/lib.rs:1440:9:
assertion `left == right` failed
  left: 365368336
 right: 2049678407
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::truncate_utf8_reproduces_original_off_by_one stdout ----

thread 'tests::truncate_utf8_reproduces_original_off_by_one' (464054) panicked at src/lib.rs:1390:9:
assertion failed: !v.truncate_utf8_bytes(usize::MAX)


failures:
    tests::hashing
    tests::truncate_utf8_reproduces_original_off_by_one

test result: FAILED. 28 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
```
| W3-B221 | FAIL | 0 | 0 |

## W3-B221 log (tail)
```
    |
325 |         if self.size + num > self.num_allocated() {
    |                                   ^^^^^^^^^^^^^ method not found in `&mut CUtlVector<T>`

error[E0599]: no method named `num_allocated` found for mutable reference `&mut CUtlVector<T>` in the current scope
   --> src/lib.rs:326:47
    |
326 |             let diff = self.size + num - self.num_allocated();
    |                                               ^^^^^^^^^^^^^ method not found in `&mut CUtlVector<T>`

warning: unused import: `Deref`
  --> src/lib.rs:52:16
   |
52 | use std::ops::{Deref, DerefMut, Index, IndexMut};
   |                ^^^^^

warning: unused import: `DerefMut`
  --> src/lib.rs:52:23
   |
52 | use std::ops::{Deref, DerefMut, Index, IndexMut};
   |                       ^^^^^^^^

warning: unused import: `Index`
  --> src/lib.rs:52:33
   |
52 | use std::ops::{Deref, DerefMut, Index, IndexMut};
   |                                 ^^^^^

warning: unused import: `IndexMut`
  --> src/lib.rs:52:40
   |
52 | use std::ops::{Deref, DerefMut, Index, IndexMut};
   |                                        ^^^^^^^^

For more information about this error, try `rustc --explain E0599`.
warning: `w3_b221` (lib) generated 5 warnings
error: could not compile `w3_b221` (lib) due to 2 previous errors; 5 warnings emitted
warning: build failed, waiting for other jobs to finish...
warning: `w3_b221` (lib test) generated 2 warnings (1 duplicate)
error: could not compile `w3_b221` (lib test) due to 2 previous errors; 2 warnings emitted
```
| W3-B222 | PASS | 5 | 0 |
| W3-B223 | PASS | 4 | 0 |
| W3-B224 | PASS | 9 | 0 |
| W3-B225 | PASS | 6 | 0 |
| W3-B226 | PASS | 6 | 0 |
| W3-B227 | PASS | 6 | 0 |
| W3-B228 | PASS | 17 | 0 |
| W3-B229 | PASS | 22 | 0 |
| W3-B230 | FAIL | 0 | 0 |

## W3-B230 log (tail)
```
   Compiling w3_b230 v0.1.0 (/home/heratxd/dev/xash3drust/batches/W3-B230)
error[E0599]: no method named `clone_from` found for mutable reference `&mut T` in the current scope
   --> src/lib.rs:685:35
    |
685 |             self.element_mut(idx).clone_from(&T::default());
    |                                   ^^^^^^^^^^ method not found in `&mut T`
    |
    = help: items from traits can only be used if the type parameter is bounded by the trait
help: the following trait defines an item `clone_from`, perhaps you need to restrict type parameter `T` with it:
    |
624 |     T: Default + Clone,
    |                +++++++

For more information about this error, try `rustc --explain E0599`.
error: could not compile `w3_b230` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
error[E0308]: mismatched types
    --> src/lib.rs:1153:35
     |
1153 |         assert_eq!(*v.element(1), 2);
     |                                   ^ expected `Box<i32>`, found integer
     |
     = note: expected struct `Box<i32>`
                  found type `{integer}`
     = note: for more on the distinction between the stack and the heap, read https://doc.rust-lang.org/book/ch15-01-box.html, https://doc.rust-lang.org/rust-by-example/std/box.html, and https://doc.rust-lang.org/std/boxed/index.html
help: store this in the heap by calling `Box::new`
     |
1153 |         assert_eq!(*v.element(1), Box::new(2));
     |                                   +++++++++ +

Some errors have detailed explanations: E0308, E0599.
For more information about an error, try `rustc --explain E0308`.
error: could not compile `w3_b230` (lib test) due to 2 previous errors
```
| W3-B231 | PASS | 11 | 0 |
| W3-B232 | PASS | 9 | 0 |
| W3-B233 | PASS | 8 | 0 |
| W3-B234 | PASS | 8 | 0 |
| W3-B235 | PASS | 16 | 0 |
| W3-B236 | PASS | 30 | 0 |

TOTAL: pass=295 fail=89

## W3-B001

FIX PASS (2026-12-12): было 16 passed / 2 failed → стало 18 passed / 0 failed. Только `batches/W3-B001/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/client/cl_mobile.c`): реализация не виновата, чинил тесты. `vibrate_impl` повторяет C `pfnVibrate`: сначала `!vibration_enable->integer` → return, потом `life < 0` → `MsgDev(D_WARN, "Negative vibrate time: %f\n")`. Падали `vibrate_disabled_does_nothing` (dev не пуст) и `vibrate_negative_warns_and_does_not_call_platform` (len 2 вместо 1), потому что `make_client()` зовёт `mobile_init()`, а C `Mobile_Init` без экспорта пишет `MsgDev(D_INFO, "Mobility interface not found\n")` — этот init-лог и был лишним элементом в `host.dev`. Фикс: `c.host.dev.clear()` после `make_client()` в обоих тестах (+ в disabled-тесте проверка «отрицательное время при выключенной вибрации тоже молчит», как в C).

```
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b001
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B204

FIX PASS (2026-12-12): было 9 passed / 1 failed → стало 10 passed / 0 failed. Только `batches/W3-B204/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/menus/Zoo.cpp:120-123`): реализация не виновата, чинил тест. Таблица `PICS` в либе дословно совпадает с оригиналом; в тесте `pics_table_matches_original_order_and_count` ошибочно стоял индекс 32 для `head_touch.tga` (по C++ это индекс 31, а [32] — `head_video.tga`, откуда `left: "gfx/shell/head_video.tga" right: "gfx/shell/head_touch.tga"`). Фикс: только тест — `PICS[31] == head_touch.tga`, плюс закреплены соседние `[29..34]` (`touch_buttons`, `touch_options`, `touch`, `video`, `vidmodes`, `vidoptions`) по `Zoo.cpp:120-125`.

```
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b204
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B156

FIX PASS (2026-12-12): было 20 passed / 2 failed → стало 22 passed / 0 failed. Только `batches/W3-B156/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/controls/ItemsHolder.cpp:508-515`): реализация не виновата, чинил сетап тестов. `AddItem` дословно делает `item.iFlags &= ~(QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT)` — Rust `add_item` повторяет это верно. Падали `draw_skips_hidden_and_border_clip_rect` (айтему с `QMF_HIDDENBYPARENT` до добавления флаг сносило, Draw звался: left 1) и `mouse_move_invisible_item_with_focus_updates_last_focus` (флагу `QMF_HASMOUSEFOCUS`, выставленному до добавления, досталось то же — ветка cpp:214-223 не срабатывала, left 0). Фикс: только тесты — флаги выставляются после `add_item` (состояние «фокус получил / родитель скрыл уже после добавления», как в рантайме C++), прод-код не тронут.

```
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b156
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B137

FIX PASS (2026-12-12): было 2 passed / 1 failed → стало 3 passed / 0 failed. Только `batches/W3-B137/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/mainui/extdll_menu.h:59-65`): виновата реализация, тест на `TRUE == 1` был прав. C `#define TRUE (!FALSE)` — логическое НЕ над 0, т.е. 1; в Rust реализация стояла дословно `!FALSE`, но на `c_int` это побитовое НЕ = -1 (отсюда `left: -1, right: 1` в `false_true_verbatim`). Фикс: прод — `TRUE: c_int = (FALSE == 0) as c_int` (логическое отрицание, с пояснением в комменте); тест — вторая проверка `TRUE == !FALSE` повторявшая ту же ошибку заменена на `TRUE == (FALSE == 0) as c_int` + `TRUE != !FALSE`. Остальное сверено с C (строки 76-81) без изменений: `cmpfunc = Option<unsafe extern "C" fn(*const c_void, *const c_void) -> c_int>`, `BOOL`/`qboolean = c_int`, `byte = u8`, `uint = c_uint`, `uint32 = u32` — совпадают, их тесты проходили и до фикса.

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b137
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B059

FIX PASS (2026-12-12): было 37 passed / 1 failed → стало 38 passed / 0 failed. Только `batches/W2-B059/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/system.c:826-863`, `Sys_Print` ветка `XASH_W32CON`; `IsColorString` — `common.h:86`): реализация не виновата, чинил тест `w32con_transform_rules` (+ док/инлайн-комменты). В C ветки псевдографики (`'\35'..'\37'`) и цвета делают `i++` внутри ветки, а внизу цикла — ещё один `i++`, поэтому скипаются два символа: у цвета — `^` и цифра (`"^3hi^"` → `"hi^"`, в упавшем тесте left `[104,105,94]` right `[51,104,105,94]`), у псевдографики — псевдобайт и следующий символ (сохранённый баг оригинала). Реализация `sys_print_w32con_transform` это уже повторяла дословно; тест ждал «цифра остаётся». Фикс: ожидания приведены к C (`"^3hi^"` → `"hi^"`, псевдокейс `[a,29,x,30,y,b]` → `"ab"`), логика не тронута.

```
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b059
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B165

FIX PASS (2026-12-12): было 16 passed / 1 failed → стало 17 passed / 0 failed. Только `batches/W3-B165/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/controls/Table.cpp:99-105`): реализация не виновата, чинил тест. `downArrow.y = upArrow.y + m_scSize.h - arrow.h + iStrokeWidth*2` считается ДО `if (!bFramedHintText) upArrow.y += headerSize.h` — сдвигается только upArrow. При pos.y=20, stroke=2, h=100, arrow=24: down = 18+100-24+4 = 98 (left: 98). Падал `vid_init_geometry` (left: 98 right: 115), потому что тест ждал `35+100-24+4`, взяв уже сдвинутый upArrow.y=35. Фикс: только тест — ожидание 98 с пояснением; прод-код `vid_init` (lib.rs:798-802) дословно повторяет C++ и не тронут. Последующие ассерты того же теста (box_pos/box_size/autoширина/цвета) теперь тоже доходят и проходят.

```
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b165
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B112

FIX PASS (2026-12-12): было 5 passed / 2 failed → стало 7 passed / 0 failed. Только `batches/W3-B112/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/loader/wine/pe_image.h:20-25`, `winnt.h:1349-1363`): реализация не виновата, чинил тесты. `PE_MODREF` — `repr(C)` с хвостовым паддингом до выравнивания указателя (28 → 32 на 64 бита), тест требовал ровно `3*ptr+4`; фикс — `align_up(...)` ожидание. `section_header_misc_union_aliases`: тест сравнивал `Misc::default()` (0) с `s.Misc` (0x1234_5678) через `assert_eq!` — исправлено на равенство с тем же значением + `assert_ne!` с `default()` (алиасинг `PhysicalAddress`↔`VirtualSize` в `winnt.h:1351-1354` подтверждён).

```
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b112
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B044

FIX PASS (2026-12-12): было 17 passed / 1 failed → стало 18 passed / 0 failed. Только `batches/W3-B044/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/imagelib/img_tga.c:140,146-152,163`): реализация не виновата, чинил тест. Для type 9 (`compressed`) после палитры C читает заголовок RLE-пакета (`0x00` = raw, 1 пиксель), затем индекс палитры (`blue = *buf_p++`). В тесте `load_colormap32_alpha` хвост был `[1,2,3,128, 0]` — палитра BGRA + заголовок пакета, без байта индекса; Rust-порт на обрезанном входе возвращает `None` вместо C-чтения за буфер (задокументированная замена UB), поэтому `unwrap()` падал с `None`. Фикс: только тест — хвост `[1,2,3,128, 0, 0]` (палитра + raw x1 + индекс 0); прод-код не тронут.

```
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b044
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B065

FIX PASS (2026-12-12): было 16 passed / 5 failed → стало 21 passed / 0 failed. Только `batches/W3-B065/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/soundlib/libmpg/reader.c` + `reader.h`): реализация не виновата, чинил тесты; прод-код не тронут. Падали `bc_add_give_across_buffers` (len 1 вместо 3), `bc_forget_shifts_fileoff_and_pools` и `feed_forget_compacts` (fileoff 0 вместо 4), `nonseekable_seekbuffer_switches_to_buffered` (fileoff 0 вместо 50), `seek_frame_with_hooks` (tell 12 вместо 8). По C: `bc_append` аллоцирует `max(size, bufblock)` а из пула берёт buffy как есть (`reader.c:74-91,160-178`) — голый `bc_add(10)` это один buffy; 4+4+2 даёт только предзаполненный пул (`bc_reset`→`bc_fill_pool`). `bc_forget` (`reader.c:302-323`) сносит лишь buffy целиком ниже `pos`, `firstpos=pos` ставит безусловно; `bc_poolsize` пул не ресайзит (в пуле остаются 5×4096 от `feed_init`) — нужны `bc_cleanup`+`bc_fill_pool`. `buffered_fullread` тянет один 4096-чанк одним buffy — при pos=50 forget не сносит ничего. `stream_seek_frame` (`reader.c:566-573`): `num=preframe-1`, `while(num<newframe) read_frame`, а `read_frame` (`parse.c:1008`) делает `num++` — читаются фреймы 0,1,2, `tell()=12`. Фикс: сетапы через reset/cleanup+fill_pool, ожидания forget/seek_frame приведены к C (включая доведение seekbuffer-теста до реального дропа buffy на 4096).

```
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b065
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B152

FIX PASS (2026-12-12): было 20 passed / 2 failed → стало 22 passed / 0 failed. Только `batches/W3-B152/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/controls/CheckBox.cpp`, `xash3d/mainui/BaseMenu.h:176-181`): реализация не виновата, чинил тесты. (1) `draw_text_flags_shadow_only_with_dropshadow`: без `QMF_DROPSHADOW` тест ожидал `fl=6`, но по C++ `ETF_FORCECOL=BIT(0)=1`, `ETF_SHADOW=BIT(1)=2`, `ETF_NOSIZELIMIT=BIT(2)=4`, а `Draw` (`CheckBox.cpp:137`) — `(DROPSHADOW?SHADOW:0)|NOSIZELIMIT|FORCECOL` = `4|1=5`; фикс — ожидание `fl=5`. (2) `draw_focused_variants` (падение на `r.log[1].starts_with("pic:gfx/shell/cb_checked")`): после `key_down` тест звал `key_up` «только сбросить pressed», но при `!bChangeOnPressed` `KeyUp` (`CheckBox.cpp:81-87`) ещё и тогглит `bChecked` true→false, поэтому ветка без highlight-анимации честно рисовала `cb_empty`; фикс — тест фиксирует тоггл (`assert!(!cb.b_checked)`) и сам восстанавливает `b_checked=true` перед проверкой checked-ветки. Прод-код не тронут.

```
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b152
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B050

FIX PASS (2026-12-12): было 18 passed / 4 failed → стало 22 passed / 0 failed. Только `batches/W2-B050/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/library.c`, + вызываемый `FS_FindLibrary` в `filesystem.c:3024-3089`): реализация не виновата, чинил тесты. (1) `relocations_and_protection`: `PerformBaseRelocation` (`library.c:660`) — `*patchAddrHL += delta`, т.е. 100+0x1000=0x1064, а не 0x1100. (2) `cache_unix_dll_loader_branch`: `FS_FindLibrary` (`filesystem.c:3076-3085`) при encrypted ставит `custom_loader=true`, а Unix `Com_LoadLibrary` (`library.c:279-284`) проверяет custom раньше DLL_LOADER-ветки (`library.c:289-294`) — через FS отклоняется как `Custom library loader is not available...client.dll`, encrypted-ветка дополнительно покрыта прямым `DllUser` в обход `make_dll_user`. (3) `cache_win32_encrypted_and_host_crashed`: `hold %s` (`library.c:1329`) по `dllName` = исходное `dllname` (`filesystem.c:3068`) → `hold client`, не `client.dll`. (4) `disk_finder_and_make_user`: encrypted `.dll` с диска по C — `fullPath=dllpath`, `custom_loader=true` (ветка `index>=0 || encrypted`); проверка «корень+dllpath без custom» перенесена на незашифрованный `menu.so`.

```
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b050
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B215

FIX PASS (2026-12-12): было 23 passed / 1 failed → стало 37 passed / 0 failed. Только `batches/W3-B215/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/miniutl/utllinkedlist.h:299-328, 423-432`; `miniutl.h:91`): прод-код не виноват, чинил тесты (точнее — добавил регрессии). Центральный снимок (24 теста, другие имена) падал в `free_slot_reuse_lifo` с `Previous: invalid index 1`; в текущем файле на момент FIX PASS уже было 34 теста и `34 passed` локально. По C++ `Previous`/`Next` ассертят `IsValidIndex(i)` (`DbgAssert` = безусловный `assert`), а освобождённый слот невалиден (`m_Previous == self`, `m_Next == прежняя голова free-list`, `Free` туда же вставляет слот) — паника на `Previous(free)` корректна, а внутренние пути (`LinkBefore`/`LinkAfter`/`Unlink`/`IsInList`) в C++ и здесь ходят в поля сырцом, не через публичный `Previous`, — поэтому ни живой обход, ни reuse слота 1 не должны до `Previous(free)` дотягиваться. Добавлено: `free_slot_reuse_lifo` (точный центральный сценарий: free слота 1 → `!IsValidIndex && !IsInList` без паники, `Previous(1)` panic, LIFO-reuse `3 -> 1`, после reuse `Previous(1)`/`Next` и forward/backward обходы корректны), `previous_on_free_slot_panics` (симметрично `next_on_free_slot_panics`), `free_reuse_against_model` (LCG-oracle, 600 шагов add/insert/remove/RemoveAll/Purge со сверкой по каждому слоту). Прод-код (`src/lib.rs`, кроме тестов) не тронут — построчно сверен с C++.

```
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b215
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B194

FIX PASS (2026-12-12): было 15 passed / 1 failed → стало 16 passed / 0 failed. Только `batches/W3-B194/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/menus/PlayerSetup.cpp:165-170` + `xash3d/mainui/Utils.cpp:212-213`): реализация не виновата, чинил тест. `CModelListModel::Update` дословно `COM_FileBase(filenames[i], name); Q_strncpy(models[m_iCount], name, CS_SIZE)`, а `COM_FileBase` — «base name (no path, no extension)»: от последнего `/` до `.` расширения. Падал `model_list_update_and_cap` (`left: 1, right: 63`): тест клал 80×`a` в каталог (`models/player/<80×a>/x.mdl`) и ждал базу длиной 63, но по C++ база там `x`. Фикс: только тест — длинным сделано имя файла (`models/player/x/<80×a>.mdl` → 63×`a` после `Q_strncpy`), папка-ловушка оставлена отдельным кейсом с ожидаемым `x`; прод-код не тронут.

```
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b194
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B167

FIX PASS (2026-12-12): было 19 passed / 2 failed → стало 21 passed / 0 failed. Только `batches/W3-B167/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/controls/BaseWindow.cpp:31-78`, `WindowSystem.cpp:61-74,229-263`, `BaseItem.h:78-103`): виноват стаб базы, тесты про невидимость свежего бокса были правы. `CMenuBaseWindow::IsVisible` = `CWindowStack::IsVisible(this)` — окно вне стека невидимо даже без `QMF_HIDDEN` (ctor базы `iFlags=0`, `YesNoMessageBox` ctor добавляет только `QMF_DIALOG`); `Show` = `m_pStack->Add(this)`, `Hide` = `Remove(this)`. В Rust-стабе видимость считалась только по биту `QMF_HIDDEN`, который ctor не ставит, поэтому оба бокса `ShowMessageBoxState` были «видимы» с рождения и падали `show_message_box_alert_branch` (`!input_dev_box().is_visible()`, lib.rs:1592) и `show_message_box_input_devices_branch` (`!alert_box().is_visible()`, lib.rs:1631). Фикс прод: `MenuBaseWindow` получил поле `on_stack` (ctor=false, `iFlags` не тронуты); `show()` = `on_stack=true` + снять `QMF_HIDDEN`, `hide()` = `on_stack=false` + поставить `QMF_HIDDEN`, `is_visible()` = `on_stack && !QMF_HIDDEN` (исключение «Current виден даже с HIDDEN», WindowSystem.cpp:63, в стабе без стека не моделируется). Фикс тесты: `make_open_event_toggles_visibility_both_ways` перевёрнут под C++ (свежий бокс невидим, первый toggle показывает); в `ctor_alert_true` добавлен ассерт начальной невидимости; в `show_message_box_alert_branch` ожидание числа item'ов alert-бокса 4 → 3 (`_Init`: background/dlgMessage1/yes, `no` только для не-alert, YesNoMessageBox.cpp:90-96) — этот ассерт раньше маскировался падением выше по тесту.

```
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b167
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B145

FIX PASS (2026-12-12): было 19 passed / 2 failed → стало 21 passed / 0 failed. Только `batches/W3-B145/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/WindowSystem.cpp`): реализация не виновата, чинил только тестовый мок. Прод-`update` дословно повторяет оригинал: сборка draw-list — `transition` раньше `QMF_CLOSING`/`QMF_HIDDEN` (стр. 96-112); отрисовка задом наперёд — `> ANIM_OUT` на своём ходу, `AnimNo` -> `Draw`, окно `ANIM_OUT` анимируется на ходу предыдущего окна draw-list (стр. 158-181). Падали `update_hidden_skipped_transition_drawn` (left 1, right 0 на `count("draw")` у AnimOut-окна) и `update_animation_in_finishes_and_draws_out_animates_once` (left 2, right 1 на `count("draw")` у AnimIn-окна): мок считал записи лога по префиксу, поэтому `"draw"` матчил и `"draw_animation"` — AnimIn давало 1+1=2, AnimOut давало 1 вместо 0. Фикс: `MockWindow::count` теперь считает точное совпадение или префикс с `:` (параметризованные `set_cursor:...` сохранены), прод-код не тронут.

```
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b145
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B003

FIX PASS (2026-12-12): было 16 passed / 3 failed → стало 19 passed / 0 failed. Только `batches/W3-B003/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/client/gl_backend.c`): реализация не виновата во всех трёх, чинил только тесты в `src/lib.rs`, прод-код не тронут. (1) `cleanup_texture_units_descends` (left 0 / right 1): C-цикл `for (i = activeTMU; i > (last - 1); i--)` + `GL_SelectTexture(i - 1)` (`render_api.h`: «pass 0 for clear all the texture units»); при `last=1` чистятся юниты 2 и 1, активным остаётся 0 — тест ждал active=1 и нетронутый юнит 1; теперь active=0, оба юнита `GL_NONE`/`currentTextures=-1`, юнит 0 нетронут. (2) `screenshot_dims_per_type` (left 0 / right 1048576): `IMAGE_RESAMPLE` в C — только локальный аргумент-операция `flags` для `Image_Process(&r_shot, ...)` (`gl_backend.c:505-561`); imagelib `Image_Process` (`img_utils.c:1548`) ресайзит/флипает, но в `r_shot->flags` RESAMPLE/FLIP_Y не пишет — финальные flags остаются `IMAGE_HAS_COLOR|IMAGE_HAS_ALPHA`; тест теперь ассертит их (+ прежний лог `ImageProcess(104, 80, 0.0, IMAGE_FLIP_Y|IMAGE_RESAMPLE)`). (3) `show_textures_paging_and_draw` (left 997 / right 998): C сначала `Cvar_SetFloat("r_showtextures", max(1, v-1))`, потом `if (++numTries < 2) goto rebuild_page` (`gl_backend.c:712-717`) — rewind оба раза: 999→998→997; тест теперь проверяет оба `CvarSetFloat` по порядку и финал 997.

```
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b003
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B172

FIX PASS (2026-12-12): было 16 passed / 2 failed → стало 18 passed / 0 failed. Только `batches/W3-B172/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/font/FreeTypeFont.cpp:26,268-278`): реализация не виновата, чинил только тесты, прод-код не тронут. (1) `pixel_rounds_up_including_negatives` (left -1 / right 0): тест ждал `pixel(-64)==0`, но `PIXEL(x)=(((x)+63)&-64)>>6` даёт `(-1&-64)>>6=-1` (ceil(-64/64)=-1, арифметический сдвиг). Фикс: ожидание -1. (2) `adjust_abc_widths_matches_c_quirks` (left (-3,12,1) / right (-3,12,-1)): по C++ `a=-3-2=-5→+2=-3`, `b=10+2=12`, `c=-1<0→+2=1` при `outline=2` — тест забыл компенсацию `c`. Фикс: ожидание (-3,12,1).

```
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b172
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B055

FIX PASS (2026-12-12): было 18 passed / 1 failed → стало 19 passed / 0 failed. Только `batches/W2-B055/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/net_buffer.c:611-627`, `BF_ExciseBits`, используется в `net_chan.c:1824`): реализация не виновата, чинил тест. C удаляет `[startbit, startbit+bitstoremove)` и сдвигает хвост влево (`nDataBits -= bitstoremove`) — Rust `excise_bits_vec` повторяет это верно. Падал `sizebuf_bit_semantics`: на `AABBCC` с `excise_bits(8, 16)` тест ждал `ACC`, но удаляются только байты 1..2 (второй `A`, первый `B`), остаток — `ABCC`. Фикс: только ожидание в тесте (`b"ABCC"` + `num_bits_written()==32`), прод-код не тронут.

```
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b055
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B037

FIX PASS (2026-12-12): было 22 passed / 4 failed → стало 26 passed / 0 failed. Только `batches/W3-B037/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/client/touch.c`, `engine/common/crtlib.c:236-281`): реализация не виновата, чинил только тесты, прод-код не тронут. (1) `visibility_sp_mp_clientonly`: `Touch_IsVisible` (touch.c:999-1003) проверяет clientonly ДО `state>=state_edit` — edit не воскрешает non-CLIENT кнопку; тест ждал обратного. (2) `wildcard_match_and_hide`: `Touch_IsMatch` (touch.c:433) зовёт `Q_stricmpext` только при `*` в паттерне, иначе `strncmp(...,32)`; `is_match("jum?","jump")` в C — false (сам ext `?` умеет — проверяется отдельно). (3) `client_button_aspect_and_flags` (left 0.3733334): C `Touch_AddClientButton` сначала `IN_TouchCheckCoords` с гридом 50 — y1 снапится в `4/37.5=0.106667`, итог `y2=0.106667+0.2*(800/600)=0.373333`; тест ждал 0.366667 без снапа. (4) `key_event_emulation`: в clientonly `Touch_ButtonPress` скипает невидимые, `Touch_KeyEvent` работает только с CLIENT-кнопками — тесту выставлен `TOUCH_FL_CLIENT`.

```
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b037
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B162

FIX PASS (2026-12-12): было 17 passed / 1 failed → стало 18 passed / 0 failed. Только `batches/W3-B162/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/controls/Slider.cpp:168`, `xash3d/mainui/BaseMenu.cpp:149-156`): реализация не виновата, чинил тесты. Drag-rect: `UI_CursorInRect(m_scPos.x, m_scPos.y - 40, m_scSize.w, m_scSize.h + 80)` — верх 20-40=-20, высота 14+80=94, нижняя граница включительно 74 (снаружи только `cursorY > y+h`). Падал `draw_drag_inside_expanded_rect_updates_before_draw` (left: 0 right: 1 на `keep_slider`): тест ставил `cursor_y=84` с неверным «..114» (20+14+80 без сдвига верха на -40) — по C++ курсор снаружи, keep правомерно сброшен. Фикс только тесты: inside `cursor_y=74` (точная граница), outside `cursor_y=75` вместо 115; прод-код не тронут.

```
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b162
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B073

FIX PASS (2026-12-12): было 21 passed / 2 failed → стало 23 passed / 0 failed. Только `batches/W2-B073/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/server/sv_move.c`, `xash3d/engine/common/mathlib.c:46`): реализация не виновата в обоих местах, чинил тесты, прод-код не тронут. (1) `anglemod_wraps_like_c`: C `anglemod` — `(360.0f/65536) * ((int)(a*(65536/360.0f)) & 65535)`; для 725.3 `(int)(...)=132036`, `&65535=964`, итог `5.29541015625` (725.3−720=5.3, не 5.0) — тест ждал 5.0, исправлено ожидание + `anglemod(725.3)==anglemod(5.3)`. (2) `water_move_drowning_and_breathing`: условие C `sv_move.c:125` — `((FL_SWIM && waterlevel > drownlevel) || waterlevel <= drownlevel)`; сценарий теста (мёртв → drownlevel=1, FL_SWIM, waterlevel=3) попадает в drown-ветку, не else (отсюда left 0.0 вместо 17.0). Фикс: FL_SWIM-кейс закреплён как квирк C (`air_finished` 0, `dmg` 0), а дыхательная else-проверка — на том же сценарии без FL_SWIM (`!FL_SWIM && waterlevel > drownlevel` → `air_finished=17`, `dmg=2`).

```
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b073
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B040

FIX PASS (2026-12-12): было 19 passed / 1 failed → стало 20 passed / 0 failed. Только `batches/W3-B040/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/imagelib/img_bmp.c:196-209`, ветка 1 bpp): виновата реализация (дословный перенос бага C). C после записи пикселя делает `if (++column == columns) break;`, но `column` после `--`/инкрементов равен 0-based индексу только что записанного пикселя — равенство с `columns` наступает лишь после лишнего (columns+1)-го пикселя за строкой (на последней строке — запись за буфер в C, паника OOB в Rust на `load_1bpp_bits` w=10: len 40, index 40). Фикс: break на последнем валидном пикселе `column == columns_i - 1` (внешний `column += 1` доводит до `columns`), прочие глубины и тесты без изменений.

```
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b040
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B046

FIX PASS (2026-12-12): было 30 passed / 2 failed → стало 32 passed / 0 failed. Только `batches/W2-B046/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/host.c:685-728`, `common.h:182-183,399-401`): `Host_FilterTime(float time)`, `host.realtime/frametime/realframetime` — `double`, локальные `fps`/`minframetime` и cvar-значения `host_maxfps`/`host_framerate` — `float`. Падали `filter_time_fps_reject_accumulates_debt` (`realtime == 0.001`, left 0.0010000000474974513) и `filter_time_framerate_local_game_quirks` (`realframetime ≈ 0.016` с допуском 1e-12): виноваты тесты — в C `double += float`, т.е. `0.001f32 as f64` / `0.016f32 as f64`, а не f64-литералы (для f32-входа расхождение ~1e-10 > 1e-12); `realframetime` при этом присваивается до framerate-ветки из double-разности float-приростов. Фикс тестов: ожидания приведены к f32-derived значениям точными `assert_eq!` (включая накопленный долг 0.001f32+0.02f32 и финальный non-local ассерт того же теста, падавший бы следующим). Заодно реализация в `filter_time` делила в f64 (`1.0/fps`, `1.0/f`), а C — `1.0f/fps` в float (fps после bound присваивается обратно в float; framerate-ветка аналогично, затем float в double `frametime`): исправлено на f32-деления, ожидание `1/30` в тесте — `(1.0f32/30.0f32) as f64`.

```
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
   Doc-tests w2_b046
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B027

FIX PASS (2026-12-12): было 13 passed / 1 failed (центр, `--test smoke`) → стало 14 passed / 0 failed. Только `batches/W2-B027/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/client/client.h:212-213`): реализация не виновата, чинил тест, прод-раскладка `client_t` не тронута. `large_structs_sizes_only` требовал `offset_of!(client_t, lostpackets) + 4 == size_of::<client_t>()` (left 3731884, right 3731888). В C `lostpackets` — последнее поле, `int`, но в `client_t` есть `double`/указатели, поэтому align = 8 и `sizeof` кратен 8: после последнего `int` — 4 байта хвостового паддинга (схема `struct { double; int; }` в C: end=12, sizeof=16). В Rust `[repr(C)]` та же семантика: `offset(lostpackets)=3731880`, `size=3731888`. Фикс: только тесты — `tests/smoke.rs` (`align==8`, offset/size/`+4+4` вместо `+4`) и те же проверки в `large_struct_offsets_only` (`src/lib.rs`, только `#[cfg(test)]`).

```
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Running tests/smoke.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b027
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B198

FIX PASS (2026-12-12): было 20 passed / 1 failed → стало 21 passed / 0 failed. Только `batches/W3-B198/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/menus/TouchButtons.cpp:263-289`): реализация не виновата, чинил только тест, прод-код не тронут. `UpdateSP`/`UpdateMP` в Rust (`update_sp`/`update_mp`) повторяют C++ дословно (checked → set свой бит + clear парного + гашение парного чекбокса; unchecked → clear только свой). Падал `sp_mp_mutually_exclusive` на финальном `assert_ne!(curflags & TOUCH_FL_HIDE, 0)` (left 0 / right 0): `menu_with_entry()` пишет запись в модель, но не зовёт `update_fields`, и `curflags` остаётся 0 от `_Init` на пустой модели. В C++ эти колбэки срабатывают как `onChanged` уже после `UpdateFields` (`TouchButtons.cpp:221`: `curflags = buttons[i].iFlags`). Фикс: в тесте перед переключениями SP/MP вызвать `update_fields` (+ precondition-assert на HIDE); остальные ассерты без изменений.

```
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b198
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B043

FIX PASS (2026-12-12): было 14 passed / 1 failed → стало 15 passed / 0 failed. Только `batches/W3-B043/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/common/imagelib/img_quant.c:436`, `common.h:637`, `imagelib.h`): реализация не виновата, чинил тест. `quantize_buffer` — не C-функция, а Rust-обёртка над `Image_Quantize` для сырого буфера (`width/height: u32`); в C размеры — `word` (u16), `image.size = image.width * image.height` пишется в `size_t`, `lengthcount` — `int`, т.е. переполнение там UB, и порт заменяет его на `checked_mul` на `usize` → `DimensionsOverflow`. Падал `quantize_buffer_rejects_bad_inputs` (`left: BufferTooSmall { needed: 25769803770, actual: 48 }`, ожидал `DimensionsOverflow` на `u32::MAX, 2, 3`): на x86_64 `u32::MAX * 2 * 3 = 25769803770` в `usize` укладывается, переполнения нет, `needed` точен — тест считал `usize` 32-битным. Фикс: только тест — исходный вход закреплён как `BufferTooSmall` (под `cfg!(target_pointer_width = "64")`), а `DimensionsOverflow` перенесён на `(u32::MAX, u32::MAX, 3)`: `(2^32-1)^2` влезает в u64, но `*3` переполняет уже на u64, на u32 переполняется само произведение; прод-код не тронут.

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
   Doc-tests w3_b043
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W2-B072

FIX PASS (2026-12-12): было 18 passed / 1 failed → стало 19 passed / 0 failed. Только `batches/W2-B072/` (+ этот лог), `SUMMARY.md` там же.

Суд по C (`xash3d/engine/server/sv_main.c:273-278`, `sv_init.c:339`): реализация не виновата, чинил тест `movevars_clamp_and_delta`, прод-код не тронут. `SV_UpdateMovevars(initialize=true)` после заполнения movevars делает `if( initialize ) return;` — `oldmovevars` не синхронизируется; в `SV_Init` он зануляется (`Q_memset(...oldmovevars, 0...)`), т.е. остаётся 0.0. Падение — `left: 0.0, right: 800.0` на `s.oldmovevars.gravity`: тест ошибочно ждал 800. Копия в oldmovevars происходит только при `MSG_WriteDeltaMovevars(...)==true` (sv_main.c:275-276), а `physinfo->modified=false` (строка 278) — безусловна. Фикс: только тест — ожидание `oldmovevars.gravity == 0.0` после initialize и после delta с `written=false`; добавлена ветка `written=true` → `oldmovevars.gravity == 111.0` и сброс modified.

```
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w2_b072
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B220

FIX PASS (2026-12-12): было 28 passed / 2 failed → стало 31 passed / 0 failed. Только `batches/W3-B220/` (+ этот лог), `SUMMARY.md` там же.

Суд по C++ (`xash3d/mainui/miniutl/utlstring.cpp:448-545`, `utlstring.h`, `generichash.h:74-88`): реализация не виновата в обоих фейлах, прод-код не тронут, чинил только тесты.
- `hashing` (`left: 365368336` = `0x15c71410`, `right: 2049678407` = `0x7a2b9c47`): тест ждал неверный хэш пустой строки. Для `""` канонический MurmurHash3_x86_32 (seed 1047 из `HashString`) равен `fmix32(1047) = 0x15c71410`; константы/шаги подтверждены in-tree `HashInt64` (`generichash.h:74-88`) и независимой питон-реализацией (`""` → `0x15c71410`, `"hello"` → `0xd20033c8`, длины 1/2/3/4/5/11 сверены по границам body/tail, caseless `"Hello"` ≡ `"hello"`). Ожидание исправлено на C++/каноническое значение, векторы расширены.
- `truncate_utf8_reproduces_original_off_by_one` (`assertion failed: !v.truncate_utf8_bytes(usize::MAX)`): тест ошибочно ждал `false` для валидного 2-байтного `é`. В оригинале сдвига на байт в эффекте нет: `BVerifyValidUTF8Continuation(unBytes, n, pbCharacters + 1)` читает `pbCharacters[i + unStart]` от сдвинутой базы — суммарно `orig[1 + unBytes + i]`, ровно continuation-байты. Проверено дословной C++-выжимкой оригинала: `é` → `true` без изменений, `€x`/эмодзи+`!` → `true`, битый второй continuation (`0x28`) → `false` с обрезкой перед символом. Тест переписан под эту семантику + добавлен регрессионный кейс (итого 31 тест).

```
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
   Doc-tests w3_b220
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## W3-B067

FIX PASS. Крейт `w3_b067` (soundlib/libmpg synth.c+synth.h, проверено на диске в `batches/W3-B067`). Ошибка: E0277 `cannot subtract-assign i32 from isize` (+add-assign) в `synth_1to1` — фикс кастами `(...) as isize`, 6 мест, семантика сохранена. Следом вскрылись и исправлены: E0499 (split `write_dct64_outputs` на out0/out1), дефолты хэндла по frame.c (`bo=1`, `lastscale=-1`), odd-ветка `b0=buf[0]`, even-ветка `o1=BUF_STRIDE+bo+1`, `ensure_buffer` в m2s; 3 тест-бага приведены к C-семантике. Детали: `batches/W3-B067/SUMMARY.md`.
```
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
| W3-B067 | PASS | 9 | 0 |
