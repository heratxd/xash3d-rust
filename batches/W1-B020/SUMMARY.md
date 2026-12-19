# W1-B020 — net_api.h → Rust standalone

Источник: `xash3d/common/net_api.h` (98 строк) + зависимость `xash3d/common/netadr.h`.
Крейт: `batches/W1-B020/`, пакет `w1_b020`, edition 2021, ZERO deps.
Проверка: `cargo test` — зелёный (7 unit + 2 integration). Лейаут сверен с C (`cc -std=gnu17`, x86_64): `netadr_t` 20Б, `net_adrlist_t` 32Б, `net_response_t` 48Б, `net_status_t` 72Б, `net_api_t` 88Б; все offsets совпали.

## API (портировано точно)

- Константы (10): `NETAPI_REQUEST_SERVERLIST/PING/RULES/PLAYERS/DETAILS` (0..4), `FNETAPI_MULTIPLE_RESPONSE` (1<<0), `NET_SUCCESS` (0), `NET_ERROR_TIMEOUT/PROTO_UNSUPPORTED/UNDEFINED` (1/2/4).
- Типы (6 + алиасы `_s`): `net_adrlist_t`, `net_response_t`, `net_status_t`, `net_api_t`, алиас колбэка `net_api_response_func_t = unsafe extern "C" fn(*mut net_response_t)`.
- `net_api_t`: все 11 C function-pointer полей как `Option<unsafe extern "C" fn(..)>` с точными сигнатурами C (`InitNetworking`, `Status`, `SendRequest`, `CancelRequest`, `CancelAllRequests`, `AdrToString`, `CompareAdr`, `StringToAdr`, `ValueForKey`, `RemoveKey`, `SetValueForKey`). Аргумент-колбэк `SendRequest` — `Option<net_api_response_func_t>` (nullable, как в C).
- SAFETY-договоры из C сохранены в доккомментариях: `net_response_t::response` копировать внутри колбэка (движок освобождает после вызова); для SERVERLIST — список `net_adrlist_t`; `remote_address == NULL` допустим для SERVERLIST.
- Зависимость локально минимально: `netadrtype_t` (repr(C) enum, NA_* 0..5) и `netadr_t`/`netadr_s` из netadr.h — помечены `integrator: dedup`.

## Placeholders

- Непрозрачных заглушек нет: все сигнатуры переносимы, opaque-алиасов не понадобилось.
- Реализаций функций нет и не должно быть: заголовок — только интерфейс движка (`net_api_t` заполняет движок).
- Имена полей `type` (ключевое слово Rust) портированы как `type_` в `netadr_t` и `net_response_t`.

## NEEDS (интегратору)

- Dedup локального `netadr.h` с настоящим типом `netadr_t` в скелете (переименовать `type_` при необходимости).
- FFI-подключение реализации `net_api_t` движка вне этого крейта; владение возвращаемыми указателями `AdrToString`/`ValueForKey` в C не специфицировано — считать engine-owned, не освобождать.
