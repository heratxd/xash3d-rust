# W2-B014 — cl_cmds.c

Порт `xash3d/engine/client/cl_cmds.c` (522 строки) в standalone Rust crate `w2_b014` (edition 2021, zero deps).

## API done (16/16 функций файла, все реальные, без todo!())

Обработчики (`*_f` в C → snake_case здесь):

- `cl_play_video_f` — `movie`: argc≠2,3 → usage; `ca_active` → отказ; argc=2 → `media/<argv1>.avi`, argc=3 → путь как есть (`SCR_PlayCinematic`).
- `cl_play_cd_track_f` — `cd`: play/loop (bound 1..32, `cdtracks[track-1]`), pause/resume/stop/on/off/info/unknown; disabled-гейт (кроме `on`); статика C вынесена в [`CdTrackState`] (track/paused/looped/enabled).
- `cl_mp3_command_f` — `mp3`: play/playfile/loop/loopfile/stop; неизвестная подкоманда — молча.
- `cl_screenshot_get_name(lastnum, mapname, &mut filename)` — `scrshots/<map>_shot%04d.bmp`, вне 0..9999 → `scrshots/<map>/!error.bmp`.
- `cl_snapshot_get_name(e, lastnum, mapname, &mut filename) -> bool` — `<map>_%04d.bmp`; при ошибке MsgDev(D_ERROR) + `FS_AllowDirectPaths(false)`, filename не тронут.
- `cl_screen_shot_f` / `cl_snap_shot_f` — `gl_overview==1` → `overviews/<map>.bmp`+MapShot; иначе скан 0..9999 первого свободного имени; snapshot дополнительно true→false вокруг скана (overview-ветка direct paths не трогает); сброс envshot_vieworg/viewsize.
- `cl_env_shot_f` / `cl_sky_shot_f` — `gfx/env/<argv1>`+EnvShot/SkyShot (+сброс envshot-полей).
- `cl_level_shot_f` — только при `scrshot_request==Plaque` (сбрасывает в Inactive); демка (`demoplayback && demonum!=-1`) / worldmodel / ничего; `levelshots/<name>_<16x9|4x3>.bmp`; Plaque если шот отсутствует (FILETIME_NOT_FOUND) или старше источника.
- `cl_save_shot_f` / `cl_demo_shot_f` — `save/<argv1>.bmp`+SaveGame, `demos/<argv1>.bmp`+DemoShot.
- `cl_delete_demo_f` — `killdemo`: argc≠2 → usage; запись текущей демки (stricmp) → отказ; иначе удаление `.dem` и `.bmp`.
- `cl_set_sky_f` — `skyname` → `R_SetupSky(argv1)`.
- `scr_time_refresh_f` — только `ca_active`; argc==2: Begin(false)+128×Render+End, иначе Begin/Render/End×128; угол `i/128*360`; итог `"%f seconds (%f fps)\n"`.
- `scr_viewpos_f` — org/ang строки `(%g %g %g)`.

Плюс дословно из мест регистрации (cl_main.c/cl_scrn.c): таблица [`COMMANDS`] (14 шт.) и `register_all(e)` → `e.register(name, desc)`.

Хелперы: `q_atoi` (atoi-семантика), `bound_i32` — dedup crtlib.c.

## Трейты

Один объект движка реализует оба (`E: CmdEngine + ClientHost`), состояние — отдельным параметром:

- `CmdEngine` — `argc`, `argv` (вне диапазона → `""`), `msg`, `msg_dev_error`, `cvar_int` (gl_overview), `cvar_float` (MP3Volume), `register`.
- `ClientHost` — `conn_state`, `mapname`, `cdtracks`, `play_cinematic`, `start_background_track(track, Option<loop>)` (delay=0 из C опущен), `stream_set_pause`, `stop_background_track`, `file_exists`, `file_time` (нет файла → u64::MAX), `delete_file`, `allow_direct_paths`, `setup_sky`, `double_time`, `begin_frame`/`render_frame(viewangles, hud)`/`end_frame`, `wide_screen`, `worldmodel_name: Option<&str>`.
- [`ClientCmdState`] — подмножество `cls`/`cl.refdef`. [`CdTrackState`] — function-static состояние CD.

Dedup-типы (помечены в коде): `ConnState` (connstate_t), `ScrShotAction` (scrshot_t), `ClientCmdState` (cls/cl.refdef), `MAX_CDTRACKS=32`, `FILETIME_NOT_FOUND`, `q_atoi`/`bound_i32`.

## Stub / todo

Нет: все 16 функций реализованы реально поверх трейтов, `todo!()` не требуется.

## NEEDS

- Реальный адаптер движка: `Cmd_AddCommand`-привязка fn→handler (здесь `register` получает только name+description; диспетч по имени — на стороне хоста, т.к. Rust-хендлеры берут `&mut state`).
- Реализации `ClientHost` (FS/Audio/Render/Time/Sky/Cinematic) и `CmdEngine` (консоль/cvar) в настоящем движке; `cdtracks` хоста должен иметь ровно `MAX_CDTRACKS` элементов.
- C-обрезка по фикс-буферам (`string`/`cls.shotname`) не повторяется — `String` без лимита.
- `%g` в viewpos приближён Rust `Display` для f32 (не бит-в-бит C printf %g); `%f` повторён как `{:.6}`.

## Проверка

`cargo test` — 13 тестов в `tests/port.rs` с fake-движком (оба трейта на одном `Fake`, часы через `Cell`-счётчик): q_atoi/имена, snapshot error-путь, movie-ветки, cd play/loop(bound)/pause/stop/off-gate/info/unknown, mp3 все подкоманды, screenshot/snapshot скан+overview, env/sky/save/demo shots, levelshot матрица (plaque-request, demo/worldmodel/пусто, 4x3/16x9, свежесть), killdemo (recording-refusal, порядок удаления), skyname, timerefresh (inactive/noflip/flip-цикл, fps), viewpos, register_all (14 команд). Все зелёные.
