# W3-B122 — winerror.h → Rust (PASS 1)

Источник: `xash3d/loader/wine/winerror.h` (1658 строк).
Крейт: `w3_b122`, edition 2021, ZERO deps, `src/lib.rs` (1784 строки).

## API counts

| Сущность | C | Rust |
|---|---|---|
| Активные value `#define` (числа/алиасы) | 1564 вхождений / 1561 unique | 1561 `pub const` |
| `ERROR_*` | 1191 | 1191 `pub const …: DWORD` |
| Прочие DWORD-коды (`RPC_*` 111, `DNS_*` 77, `FRS_*` 17, `EPT_*` 4, `OR_*` 3, `SCHED_*` 1, `NO_ERROR` 1) | 214 | 214 `pub const …: DWORD` |
| `FACILITY_*` / `SEVERITY_*` | 11 / 2 unique (3 вхождения) | 13 `pub const …: u32` |
| HRESULT-блок с `NOERROR` (стр. 1452–1656) | 143 unique | 143 `pub const …: HRESULT` |
| Макросы-функции | 8 (`MAKE_HRESULT`, `MAKE_SCODE`, `SUCCEEDED`, `FAILED`, `HRESULT_CODE`, `SCODE_CODE`, `HRESULT_FACILITY`, `SCODE_FACILITY`) | 8 `const fn` с теми же именами + 8 snake_case-синонимов = 16 |
| `extern int WIN32_LastError;` | 1 | 1 `extern "C" static mut …: c_int` |
| Дубли `#define` | 3 имени x2 (`SEVERITY_ERROR`, `CLASS_E_NOAGGREGATION`, `CLASS_E_CLASSNOTAVAILABLE`), значения идентичны | по 1 объявлению, помечены `// C: x2 …` |

Проверка полноты (скрипт, PASS 1): распарсены все активные `#define`
C (без `/* */`-блоков, guard и макросов-функций) и все `pub const` Rust —
списки имён совпали 1561=1561, порядок совпал, числовых расхождений 0
(алиасы сверены отдельно: `E_UNSPEC=E_FAIL`, `DATA_E_FORMATETC=DV_E_FORMATETC`,
`CLASS_E_NOTLICENSED=CLASSFACTORY_E_FIRST+2`).

## Маппинг / что сделано

- Все `ERROR_*` и прочие Win32/RPC/DNS-коды — `pub const NAME: DWORD = <значение дословно>`.
- HRESULT-блок — `pub const NAME: HRESULT = <hex>u32 as HRESULT` (биты дословны;
  каст через `u32` — чтобы замена dedup-алиаса не ломала литералы > i32::MAX).
  `S_OK`/`S_FALSE`/`NOERROR` — `0`/`1`/`0` (в C `((HRESULT)0L)` и т.п.).
- Макросы — `const fn`: `MAKE_HRESULT(sev,fac,code)` = `(sev<<31)|(fac<<16)|code`
  (wrapping-сдвиги на `u32`), `SUCCEEDED`/`FAILED` — проверка знака `HRESULT`,
  `HRESULT_CODE`/`SCODE_CODE` — `& 0xFFFF`, `HRESULT_FACILITY`/`SCODE_FACILITY` —
  `(>>16) & 0x1FFF` по битовому паттерну `u32` (результат тот же, что у знакового сдвига в C).
- Не портировано (осознанно):
  - guard `MPLAYER_WINERROR_H`;
  - закомментированные в C блоки: `CO_E_INIT_*` (стр. 1501–1513), старые
    `E_NOTIMPL`…`E_ACCESSDENIED` 0x800000xx (1620–1629), повторные `OLE_E_FIRST` и т.п. (1552–1555).
- Тесты в `src/lib.rs` (`#[cfg(test)]`, 4 теста): выборочные `ERROR_*`/`RPC_*`/`DNS_*`/`FRS_*`,
  `FACILITY_*`/`SEVERITY_*`, макросы (включая `MAKE_HRESULT(1,7,5)=0x80070005`),
  алиасы и дубли. Локально: `cargo test` — 4 passed (PASS 1; центральный прогон — за оркестратором).

## NEEDS

1. **DEDUP-типы (главное решение интегратора):** `DWORD=u32`, `HRESULT=i32`, `SCODE=i32`
   — канонический 32-битный Win32. В Wine (`windef.h`) `DWORD=unsigned long`,
   `LONG=long`, `HRESULT=LONG` — на LP64-Linux это `c_ulong`/`c_long` (8 байт, как в
   соседнем W3-B111: `pub type HRESULT = LONG = c_long`). При дедупликации на `c_long`
   значения `0x8000xxxx… as HRESULT` станут положительными и `FAILED()` поменяется —
   решить, какой алиас канонический для мейн-крейта (Win32-семантика i32 vs Wine-LP64 c_long).
   Литералы при этом переписывать не нужно (каст через `u32`).
2. **`WIN32_LastError`** объявлен `extern`; символ должен предоставить loader
   (`win32.c`) при линковке — в этом крейте определения нет, только декларация как в C.
3. **Дубли в C:** `SEVERITY_ERROR` x2, `CLASS_E_NOAGGREGATION`/`CLASS_E_CLASSNOTAVAILABLE` x2 —
   при дедупликации экспортируется по одному имени (значения в дублях идентичны, проверено скриптом).
4. Имена `ERROR_*_64k` (2 шт.: `ERROR_ITERATED_DATA_EXCEEDS_64k`, `ERROR_AUTODATASEG_EXCEEDS_64k`)
   сохранены дословно с маленькой `k` как в C; из-за них в крейте разрешён `non_upper_case_globals`.
