# W2-B036 — `xash3d/engine/common/base_cmd.c` (190) + `base_cmd.h` (57) → Rust

Crate `w2_b036`, edition 2021, zero deps. Только `batches/W2-B036/`: `Cargo.toml`, `src/lib.rs`, этот файл.

## API done (REAL, не stub)

Вся логика `base_cmd.c` — против трейта хоста, цепочки узлов `Box`-списком как в C:

- Типы: `HASH_SIZE=256`, `XASH_HASHED_VARS=true`, `base_command_type_e` (repr(C): DONTCARE=0/CVAR=1/CMD=2/CMDALIAS=3 + `from_i32`/`to_i32`), `base_command_t` (алиас `usize`, непрозрачный payload), `base_command_hashmap_t<T>`/`_s` (поля C: basecmd/name/type/next), `BaseCmdMap<T>` (аналог `hashed_cmds[256]`).
- Функции → методы: `init` (BaseCmd_Init), `get_bucket`/`get_bucket_mut` (GetBucket), `find_in_bucket` (FindInBucket), `find`/`find_mut` (Find), `find_all` → `(cmd, alias, cvar)` (FindAll), `insert` (Insert, head-insertion), `replace` → `qboolean` (Replace), `remove` (Remove, unlink голова/середина/хвост), `bucket_index` (хелпер).
- Квирки оригинала сохранены и запинены тестами: `Find`/`Replace`/`FindAll` — `Q_stricmp`, а `Remove` — регистрозависимый `Q_strcmp`; `FindAll` не останавливается ⇒ при дублях побеждает старейший узел, `Find` — новейший; `Replace` меняет и payload, и имя; `HM_DONTCARE` находится через `Find`, но игнорируется в `FindAll`; точные тексты ошибок `BaseCmd_Replace: couldn't find %s\n` / `Couldn't find %s in buckets\n`.
- Трейт `BaseCmdHost` (engine deps): `hash_key` (дефолт = `Com_HashKey`), `q_stricmp`/`q_strcmp` (дефолты = crtlib), `msg_dev_error` (= `MsgDev(D_ERROR, …)`, обязателен). Свободные копии алгоритмов: `com_hash_key`, `q_tolower`, `q_stricmp`, `q_strcmp` (ASCII, wrapping как C `uint`). Плюс готовая `DefaultConsoleHost` (ошибки в stderr).
- Отличия от C (безопасные): `void*` payload → generic `T`; `const char*` имя → владение `String`; `Z_Malloc/Z_Free` → `Box` (`init` освобождает, в C утечка); `hash_size==0` → 0 вместо C UB.

## Stub

Нет. Ни одной заглушки; `msg_dev_error` у конкретного хоста — единственная точка, которую интегратор обязан реализовать.

## Тесты

`cargo test`: **16 passed, 0 failed** (+0 doc). Фейковая консоль `FakeConsole` (запись ошибок, константный хеш для коллизий, счётчик `q_stricmp` — доказательство работы через трейт). Покрыто: хеш/строки по C-алгоритму, insert/find/find_mut, find_all по трём типам, дубли (find vs find_all), DONTCARE, replace успех/промахи/точный текст ошибки, remove регистрозависимость/промахи, unlink всех позиций цепочки при коллизиях, find_in_bucket, init, значения enum, smoke дефолтного хоста.

## NEEDS (интегратору)

- Dedup: `qboolean`, `com_hash_key`/`q_tolower`/`q_stricmp`/`q_strcmp` (crclib.c/crtlib) и `MsgDev(D_ERROR)` — слить с принятыми в главном крейте; реальный `BaseCmdHost` делегирует в движковые хеш/сравнения/консоль.
- Payload `T`: привязать к реальным типам cvar/command/alias (владение здесь; в C — голые указатели; решить Rc/индексы/owned).
- Глобалка: в C `hashed_cmds` — static; здесь инстанс `BaseCmdMap` — интегратор владеет синглтоном (thread_local/static+mutex) и вызывает `init` в точке `BaseCmd_Init`.
- Аудит квирков у вызывающих (`cvar.c`/`cmd.c`): регистрозависимость `Remove` и «старейший побеждает» в `FindAll` — если вызывающие полагались на иное, это баг оригинала, не порта (TODO из заголовка сохранён в доке).
