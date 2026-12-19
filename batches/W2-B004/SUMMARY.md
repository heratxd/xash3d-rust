# W2-B004 — `xash3d/engine/keydefs.h` (164 строки)

## API
- 107 констант `pub const K_*: i32`: 92 числовых `#define` + 15 локальных алиасов.
- Типов/структур/функций в заголовке нет — переносить нечего.
- Алиасы (integrator: dedup, локально через базовый `K_AUXn`):
  `K_A_BUTTON=K_AUX1`, `K_B_BUTTON=K_AUX2`, `K_X_BUTTON=K_AUX3`,
  `K_Y_BUTTON=K_AUX4`, `K_L1_BUTTON=K_AUX5`, `K_R1_BUTTON=K_AUX6`,
  `K_BACK_BUTTON=K_AUX7`, `K_MODE_BUTTON=K_AUX8`, `K_START_BUTTON=K_AUX9`,
  `K_LSTICK=K_AUX10`, `K_RSTICK=K_AUX11`, `K_L2_BUTTON=K_AUX12`,
  `K_R2_BUTTON=K_AUX13`, `K_C_BUTTON=K_AUX14`, `K_Z_BUTTON=K_AUX15`.
- Первый `#define` в файле: `K_TAB = 9`; последний: `K_MOUSE5 = 245`;
  числовой максимум: `K_PAUSE = 255`.
- Порядок/значения 1-в-1 с C, включая дыры (152→160, 177→203),
  `K_PAUSE` перед секцией мыши и `K_MOUSE2=243` / `K_MOUSE3=242`.
- ZERO deps, edition 2021, `#![forbid(unsafe_code)]`.

## NEEDS
none

## Проверка
- `cargo test` зелёный: count (107), first/last (`K_TAB`/`K_MOUSE5`, max `K_PAUSE`),
  known codes, все значения в файловом порядке, равенство алиасов.
