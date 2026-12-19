# W3-B043 fix pass vs PASS1

Батч: `batches/W3-B043/` (`w3_b043`, C: `engine/common/imagelib/img_quant.c`, 478 строк).
PASS1 был на месте (`src/lib.rs`, 1011 строк) — не переписывался, только минимальный фикс теста.

## Ошибка до фикса (центральный прогон 14/1, воспроизведено `cargo test`)

```
tests::quantize_buffer_rejects_bad_inputs FAILED
  left:  Err(BufferTooSmall { needed: 25769803770, actual: 48 })
  right: Err(QuantError::DimensionsOverflow)
```

Тест вызывал `quantize_buffer(&buf[48], u32::MAX, 2, 3)` и ждал `DimensionsOverflow`.

## Суд по C

Реализация не виновата, чинил тест.

- C-функции `quantize_buffer` не существует: это Rust-обёртка над
  `Image_Quantize` (img_quant.c:436) для сырого буфера с `width/height: u32`.
  В C размеры картинки — `word` (u16) в `rgbdata_t`/`imglib_t`
  (`common.h:637`, `imagelib.h`), `image.size = image.width * image.height`
  пишется в `size_t`, а `lengthcount` — это `int`: переполнение там в
  принципе UB/крэш, поэтому порт заменяет его на `checked_mul` на `usize`
  и ошибку `DimensionsOverflow` (шапка модуля, раздел «Ошибки»).
- Условие overflow в порте — фактическое переполнение `width*height*bpp`
  на целевом `usize`. На x86_64: `u32::MAX * 2 * 3 = 25769803770` в
  `usize` (u64) укладывается — переполнения нет, `needed` считается точно
  и корректно ловится как `BufferTooSmall`. Тест ошибочно считал `usize`
  32-битным (на 32-битном та же проверка и дала бы `DimensionsOverflow`).
- Прод-код (`checked_mul(...).ok_or(DimensionsOverflow)?` в
  `quantize_buffer_with_samplefac` и `image_quantize`) соответствует
  контракту «переполнение `width*height*bpp`» и не тронут.

## Фикс (только тест `quantize_buffer_rejects_bad_inputs`)

1. Исходный вход `(u32::MAX, 2, 3)` закреплён как есть, но с правильным
   ожиданием на 64-бит: `BufferTooSmall { needed: 25769803770, actual: 48 }`
   (под `cfg!(target_pointer_width = "64")`, чтобы не ломать 32-бит).
2. Проверка `DimensionsOverflow` перенесена на вход, который переполняет
   `usize` на обеих ширинах: `(u32::MAX, u32::MAX, 3)` — на u64 влезает
   `(2^32-1)^2 = 18446744065119617025`, но `*3` уже переполняет; на u32
   переполняется само произведение.

Изменён только `src/lib.rs` (тест). Нейросеть Dekker (`contest`/
`altersingle`/`alterneigh`/`learn`), `inxbuild`/`inxsearch`,
`image_quantize` — без изменений, сверены с C и проходили до фикса.

## Результат

```
cargo test  (batches/W3-B043)
running 15 tests ... ok
test result: ok. 15 passed; 0 failed; 0 ignored
Doc-tests: 0 passed; 0 failed
```

GREEN: 15 passed / 0 failed (было 14 passed / 1 failed).
