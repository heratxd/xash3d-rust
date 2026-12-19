# W2-B021 — cl_netgraph.c → Rust

Порт `xash3d/engine/client/cl_netgraph.c` (671 строка) в standalone crate
`w2_b021` (edition 2021, ноль зависимостей): `src/lib.rs` + `tests/netgraph.rs`.
`cargo test` — 18/18 зелёных.

## Реализовано (REAL, в `src/lib.rs`)

Все 13 функций файла портированы; чистая логика — настоящая, отрисовка
идёт через локальный трейт `NetGraphDraw` (`draw_rect`/`draw_string`).

| C | Rust | Что внутри |
|---|---|---|
| `NetGraph_AtEdge` | `NetGraph::at_edge` | edge-detect 3/4px |
| `NetGraph_InitColors` | `NetGraph::init_colors` | градиент lerp-строки (24 цвета из 2 сегментов), строка 29 остаётся нулевой, как static в C |
| `NetGraph_GetFrameData` | `NetGraph::get_frame_data` | ring-буферы 1024 (`packet_latency`/`cmdinfo`/`graph`), сентинелы 9999/9998/9997, choked (`receivedtime==-2`), EMA loss/choke 0.5, затухание `maxmsgbytes` −50/0.05с + clamp 1000, выборка пинга 8 |
| `NetGraph_ColorForHeight` | `color_for_height` | dropped/invalid/skipped/choked/normal → цвет+ping |
| `NetGraph_DrawDataSegment` | `draw_data_segment` (+ `scaled_height`) | стакинг сегментов `bytes/scale`, solid/nonsolid, порог `top>1` |
| `NetGraph_DrawTimes` | `NetGraph::draw_times` | lerp/extrap колонки, send/hold тики, solid и nonsolid ветки |
| `NetGraph_DrawHatches` | `NetGraph::draw_hatches` | шаг `10/scale`, major/minor цвета, порог `maxmsgbytes+50` |
| `NetGraph_DrawDataUsage` | `NetGraph::draw_data_usage` | ping-колонки, green/white edge-тики, 7 стакнутых сегментов + msgbytes (net_graph≥2), `lastvalidh` фолбэк |
| `NetGraph_DrawTextFields` | `NetGraph::draw_text_fields` | fps EMA, `avg ms` (вычитание updaterate, clamp ≥0), in/out k/s, `lastout` фолбэк, loss/choke при `net_graph>2`; вход `host`/`netchan.flow` — `TextFieldInput` |
| `NetGraph_GetScreenPos` | `get_screen_pos` | clamp ширины `NET_TIMINGS`/экран−10, позиции left/right/center, `y=h−29` |
| `NetGraph_DrawRect` | `NetGraphDraw::draw_rect` | один квад `WRect+color` в трейт |
| `SCR_DrawNetGraph` | `NetGraph::draw_net_graph` | гейты developer/net_graph, сброс `net_scale≤0→0.1`, порядок text→quads, порог `net_graph<3` |
| `CL_InitNetgraph` | `NetGraphSettings::defaults` + `NetGraph::init` | дефолты конваров 0/1/5/192/64/1, сброс loss/choke |

Хелперы масштабирования вынесены как свободные функции: `latency_to_height`
(`((min(1,lat)+0.1)/1.1)*(h−26)`, truncate), `percent`, `scaled_height`.

## Стабы / отклонения

- **GL/консоль — только трейт.** `pglColor4ubv/pglVertex2f/pglBegin(pglEnd)`,
  `GL_SetRenderMode(kRenderTransColor)`, тогла `GL_TEXTURE_2D` и сброс цвета
  в `SCR_DrawNetGraph` — дефолтные no-op хуки `begin_quads/end_quads`
  (реального бэкенда нет). `Con_SetFont/Con_DrawString/Con_RestoreFont` →
  `set_font/draw_string/restore_font`.
- **Источники данных — входные структуры**, не глобалы движка:
  `FrameInput`/`CommandInput` (виды `frame_t`/`runcmd_t`, срезы длиной
  `CL_UPDATE_BACKUP`=16/128), `now` вместо `Sys_DoubleTime()`, `developer`
  вместо `host.developer`, константы бэкапа из `netchan.h`.
- **Регистрация конваров не портирована**: `Cvar_Get/Cvar_SetFloat` заменены
  полями `NetGraphSettings`; дефолты совпадают с C-строками.
- **Guard'ы вместо C-UB**: `update_backup≤0` → no-op; `net_scale≤0`/non-finite
  в hatch/segment → фолбэк 0.1 (как сброс в `SCR_DrawNetGraph`), а не деление
  на ноль; выход за таблицу цветов при экстремальном `cmd_lerp` → `[0,0,0,0]`
  вместо OOB-чтения.
- Сохранены квирки оригинала: двойной draw одного rect при `ping=0,bottom>3`
  в `DrawDataUsage`; minor-ветка хатчей недостижима при `hatch.top=4`;
  сегмент `voicebytes` закомментирован в C и не портирован.

## NEEDS (от движка при встраивании)

1. Реализация `NetGraphDraw` поверх GL-контекста (квады, шрифт 0, рендер-режим).
2. Поставщик: `cl.frames/cl.commands` срезы, `incoming/outgoing_sequence`,
   `Sys_DoubleTime()`, `host.{developer,frametime}`, `cl_updaterate/cl_cmdrate`,
   `netchan.flow[].avgkbytespersec`, размеры экрана (`glState`).
3. Реестр конваров: проброс `net_graph*`/`net_scale` в `NetGraphSettings`
   (set на лету, как `Cvar_SetFloat`).

## Тесты (18)

Цвета градиента, at_edge, дефолты конваров, скейлинг-хелперы, все ветки
`color_for_height`, `get_frame_data` (все 4 сентинела/choked, EMA loss/choke,
затухание пика, clamp 1000, копирование команд), screen_pos (left/right/center,
clamp, узкий экран), segment stacking/отсечка, DrawTimes solid+nonsolid,
hatches, DrawDataUsage при net_graph=1 и =2 (сегменты+msgbytes+хэтч),
TextFields (fps/ms/in/out, loss-строка, lastout), гейты и порядок событий
`draw_net_graph`.
