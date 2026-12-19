# W3-B236 — vgui_surf.cpp → Rust (PASS 1)

Источник: `xash3d/vgui_support/vgui_surf.cpp` (339 строк, `CEngineSurface`).
Крейт: `batches/W3-B236/` (`w3_b236`, edition 2021, zero deps, `src/lib.rs`).

## Статус: done, PASS 1

- Все методы `CEngineSurface` из `vgui_surf.cpp` портированы, без `todo!()`.
- Проверка: `cargo test` — **30 passed, 0 failed**, doc-tests 0
  (повторно прогнано при приёмке, `CARGO_TARGET_DIR` вне крейта).

## Что реально портировано (faithful vertex math)

- Ctor: цвета `[255;4]`, `_surfaceExtents=[0,0,panel_w,panel_h]`, textPos/translate = 0, нет шрифта/курсора; `Drop` → `DrawShutdown`.
- `InitVertex`: `point=(x+translateX, y+translateY)`, `coord=(u,v)` (+ чистая `make_vertex`).
- `drawFilledRect`: early-out при alpha `>=255` (да, `>=` — как в C), uv `(0,0)-(0,0)`, `SetupDrawingRect` → `EnableTexture(false)` → `DrawQuad` → `EnableTexture(true)`.
- `drawOutlinedRect`: те же 4 под-прямоугольника 1px (top/bottom/left/right, координаты 1-в-1).
- `drawTexturedRect`: uv `(0,0)-(1,1)`, alpha early-out **нет** (как в C), `SetupDrawingImage` → `DrawQuad`.
- `ClipRect`/`InterpTCoord` подтянуты из `vgui_clip.cpp` (без них каждая отрисовка бессмысленна): left/top — `>`, right/bottom — `<=`, полностью вне = `UL>LR` по любой оси (`==` — касание, остаётся), дегенератный extent (`mins==maxs`) = 0.5, при выключенном scissor — copy-through.
- `drawPrintText`: guard `!font || alpha>=255`; цвет резолвится **до** обработки `^N` (`numColor!=7` → `GetColor(numColor,j)`, иначе `_drawTextColor`, alpha всегда копируется из text color); эскейп только при `textLen==1` (`^` взводит флаг, цифра — `ColorIndex=((c-'0')&7)`, сброс флага в остальных случаях); ширина: `abcA` добавляется до лукапа текстуры, хвостовой `iWide+abcC` — только если квад реально нарисован (cache miss / clip-out / `ProcessUtfChar==0` делают `continue` мимо него, как в C); `_drawTextPos[0]+=total`.
- `pushMakeCurrent`: `translate = insets(только если useInsets) + absExtents - surfaceExtents[0..2]`, scissor = `clipRect - surfaceExtents[0..2]`; `popMakeCurrent`: при `top==0` paint state специально не переустанавливается (как в C, `top>0`).
- `setCursor` → `CursorSelect((VGUI_DefaultCursor)...)` значения 0..14 как в `vgui_api.h`; `createNewTextureID` → `GenerateTexture`; `drawSetTextureRGBA` → `UploadTexture`; `drawSetTexture` → `BindTexture`; `hasFocus()==true`; `setFullscreenMode==false`, `setWindowedMode` noop.
- Inline-стабы из `vgui_main.h`: `setTitle/createPopup/isWithin(true)/GetMousePos(через GetCursorPos)/createPlat(false)/recreateContext(false)/enableMouseCapture/invalidate/setAsTopMost/applyChanges/swapBuffers`.

## Замены движка (трейты, все помечены `dedup:`)

- `VguiApi` (подмножество `vguiapi_t` из `engine/vgui_api.h`, реально вызываемое из этого файла + `GetCursorPos`), `PanelLike`, `FontLike`, `CursorLike`, `FontCacheLike`.
- Типы: `VPoint` (= `vpoint_t`, `vec2_t` = `[f32;2]`), `VguiDefaultCursor`, `ScissorRect` (глобалы `vgui_clip.cpp` → поле на экземпляр), `PaintState` (= вложенный `paintState_t`, панель сведена к `panel_id`).
- Интегратору: смержить эти типы/трейты с портами `vgui_api.h`, `vgui_clip.cpp`, `Panel`/`Font`/`Cursor`/`FontCache`.

## Отклонения (вынужденные, задокументированы в lib.rs)

- `Assert(x)` в C — пустой макрос (`#define Assert(x)`), ассерты выброшены, не превращены в паники. Пустой стек / несовпадение панели в `popMakeCurrent`: C читал бы `stack[-1]` (UB), тут no-op / всё равно pop + возврат `bool matched` (в C `void`).
- `static hasColor/numColor` в `drawPrintText` → поля экземпляра (init `false`/`7`). Для одной поверхности поведение идентично, для нескольких — тестируемо.
- `textLen` клампится к длине среза (C читал бы за буфер); `drawPrintText` возвращает total width (в C `void`).
- Усечение `char ch = ProcessUtfChar(...)` не моделируется: `i32` уходит в шрифт/кэш как есть.
- `SetScissorRect` сам по себе scissor не включает (как в C) — включение отдельным `enable_scissor`.

## Проверка

```
cargo test   # в batches/W3-B236
# 30 passed; 0 failed
```
