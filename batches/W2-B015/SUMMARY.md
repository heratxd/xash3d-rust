# W2-B015 — cl_demo.c (1249 строк) → Rust standalone

Крейт `w2_b015`, edition 2021, zero deps. Формат байт-в-байт (LE, без выравнивания в потоке):
`demoheader_t`=144B (id/dem_protocol/net_protocol/mapname[64]/gamedir[64]/directory_offset),
`demoentry_t`=20B, каталог = i32 numentries + записи в конце по `directory_offset`,
команды = u8 cmd + f32 dt, sequence = 7×i32.

## Реализовано (чистая логика, настоящая)

- Константы `DEM_*` (0..6), `DEMO_CMD_NAMES`, `DEMO_STARTUP/NORMAL`, `IDEMOHEADER=0x4D454449` (в потоке `IDEM`), `DEMO_PROTOCOL=1`.
- `DemoHeader` / `DemoEntry` / `DemoDirectory`: `to_bytes`/`from_bytes`/`read_from`/`write_to`, Q_strncpy-усечение строк, `validate()` (id → протоколы, порядок оригинала).
- `parse_demo_file` — хедер+каталог по offset с границами numentries 1..=1024 (ядро `CL_PlayDemo_f`/`CL_GetComment`).
- `DemoCmdHeader`, sequence 28B в порядке `CL_Write/ReadDemoSequence`.
- Запись: `write_demo_cmd_header`, `write_demo_jump_time`, `write_demo_message` (dem_read/dem_norewind, start-префикс, framecount), `write_demo_user_message`, фрейминг `dem_usercmd` (i32 seq/cmdnumber + u16 len + data), `write_demo_header` (хедер+спул startup с dem_stop+копией+savepos, секция 1 с dem_jumptime), `stop_record` (dem_stop → length/playback_time/frames → каталог → переписать хедер с directory_offset).
- Воспроизведение: `read_raw_network_data` (msglen<0/>NET_MAX_PAYLOAD/короткое чтение как терминальные), `DemoPlayer::read_message` — тайминг-цикл 1:1 (swallow jumptime/userdata/usercmd, «never skip first message», откат seek при NotYet, paused→starttime+=frametime, stop→next section, framecount==1 хак, применение sequence), `move_to_next_section`, локальная часть `stop_playback`.
- `get_comment` (mapname/<No Title>/сумма playback_time/`"%g sec"`-текст) + `comment_placeholder` (`<corrupted>`/`<invalid protocol>`).
- Имена/цикл: `demo_get_name` (demo%04d, вне 0..=9999 → demo9999), `demo_path`, `resolve_record_name` (скан свободных 0..10000, пути .dem/.bmp), `DemoLoop::next_demo/start_demos/demos_command` с теми же wrap-условиями, `format_demo_recording`.

## Трейты вместо FS/движка

- `DemoStream: Read+Write+Seek` (blanket) — вместо `file_t*`/FS_*.
- `DemoClock` (`record_clock`/`playback_clock`) + `ManualClock` для тестов.
- `DemoEngineHooks` — все методы по умолчанию нейтральные no-op (см. REALIZATION ниже).
- dedup (помечены в коде): `PROTOCOL_VERSION=48` (protocol.h), `NET_MAX_PAYLOAD=80000` (netchan.h), `MAX_DEMOS=32` (client.h), `CS_SIZE=64`/`CS_TIME=16` (common.h), `NetchanSequences` — поля `cls.netchan` из netchan.h.

## Движковые хуки (`DemoEngineHooks`, дефолты — no-op)

`reset_game` (pfnReset), `execute_text` (Cbuf), `on_demo_read_buffer` (pfnDemo_ReadBuffer при dem_userdata), `apply_usercmd` (MSG_ReadDeltaUsercmd+prediction при !discard), `stop_all_sounds`, `stop_background_track`, `demo_completed` (CL_DemoCompleted целиком), `stop_playback_engine`, `set_v_dark`, `draw_recording_string`.

Не портированы как функции (движок/FS целиком): `CL_StartupDemoHeader`/`CL_CloseDemoHeader` (открытие demoheader.tmp), `CL_Record_f`/`CL_PlayDemo_f` (консоль, FS_Delete, demoshot, Disconnect/ShutdownServer, Netchan_Setup), `CL_Stop_f`, кодирование usercmd (`CL_WriteUsercmd`/`BF_*` — здесь сырые байты). Их чистая часть покрыта `resolve_record_name`/`parse_demo_file`.

## Отличия от C (безопасные)

ASSERT(cmd 1..=6) → `Err(InvalidCmd)`; проверка `msglen <= buffer.len()` и usercmd ≤1024 (в C — переполнение); отрицательный directory_offset → ошибка; `%g` заменён на `Display` f32 (на обычных значениях совпадает).

## NEEDS

none.

## Тесты

`tests/tests.rs` — 17 тестов, все зелёные: header/entry/directory roundtrip на ручных буферах (сдвиги 0/76/140, `IDEM`), ошибки валидации, parse+get_comment на hand-made файле, cmd/sequence/userdata/usercmd framing байт-в-байт, полный цикл запись→stop_record→parse, raw network data, playback (jumptime+message, NotYet-seek-back, first-message, paused, no-file, stop→next-section, userdata/usercmd в хук), имена/record-резолв/demoloop.

## REALIZATION (cleanup)

- До: 10 макросов-заглушек в дефолтах `DemoEngineHooks` (`src/lib.rs:110-147`) + текстовые упоминания в доках/комментариях/SUMMARY. Пустых макросов без аргумента не было — греп по пустому литералу находил только упоминания.
- После: 0. Все 10 методов трейта (`reset_game`, `execute_text`, `on_demo_read_buffer`, `apply_usercmd`, `stop_all_sounds`, `stop_background_track`, `demo_completed`, `stop_playback_engine`, `set_v_dark`, `draw_recording_string`) — нейтральные no-op с пустым телом: все возвращают `()`, вызывающая логика (запись/воспроизведение, секвенсирование, откат seek, stop→next-section) уже настоящая и дефолты ее не трогают. Реальный движок по-прежнему может переопределить любой метод; API сохранён.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b015 cargo test` — 17 passed, 0 failed.
