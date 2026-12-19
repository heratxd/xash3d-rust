# W3-B088 — loader/ldt_keeper.c (290) + ldt_keeper.h (15)

Порт: `/home/heratxd/dev/xash3drust/xash3d/loader/ldt_keeper.c` + `ldt_keeper.h` → `w3_b088`, edition 2021, zero deps. Wine/MPlayer LDT keeper: ставит FS-сегмент (TEB) до первого потока.

## REALIZATION (W3-B088)

Было: 9 методов трейта `LdtOs` — `todo!()`-дефолты, Linux-реализации не было.
Стало: конкретный `LinuxLdtOs` (+ алиас `LdtOsLinux`, `LinuxLdtOs::new()`), дефолты трейта — безопасные «не поддерживается» (`-1`/`MAP_FAILED`/`4096`, без паник), `todo!` в `src/` не осталось.

- `get_page_size` — libc FFI `sysconf(_SC_PAGESIZE=30)` (glibc/Linux; при `<=0` fallback 4096).
- `mmap_anon_fs_segment`/`munmap_fs_segment` — libc FFI `mmap(NULL,len,PROT_READ|PROT_WRITE=3,MAP_PRIVATE|MAP_ANONYMOUS=0x22,-1,0)` / `munmap`; ошибка mmap = `MAP_FAILED` как в C.
- `set_thread_area` — extern "C" libc-функция на i386 (`#[cfg(target_arch="x86")]`); на x86_64 glibc символа `set_thread_area` **нет** (проверено `nm -D libc.so.6`: undefined; glibc 2.44) — там `syscall(SYS_set_thread_area=205, desc)` через extern `syscall(long,...)`. Номера по арх. в константах `SYS_SET_THREAD_AREA`/`SYS_MODIFY_LDT`.
- `modify_ldt` — extern `syscall(SYS_modify_ldt, func, desc, byte_count)`: **154 на x86_64, 123 только на i386** (`<asm/unistd_64.h>` vs `<asm/unistd_32.h>`, сверено на диске; хардкод 123 из ТЗ на x86_64 был бы чужим сисколлом). На арх. без LDT — `-1`.
- `i386_set_ldt`/`sysi86_dscr` в `LinuxLdtOs` — документированный `-1` (BSD/Solaris-сисколлов на Linux нет; ветки C проверяют `ret<0`).
- `setup_fs_segment` — на `target_arch="x86_64"` настоящий asm: `movw %ax, %fs` с `in("ax") selector as u16`, `options(att_syntax, nostack)` (в бинаре: `mov %eax,%fs`); на прочих арх. — no-op. Вызов с невалидным селектором роняет поток — как C, вызывать только с установленным дескриптором и до потоков; в тестах asm только линкован (fn-ptr), не вызывается.
- `install_kind` — рантайм-проба `uname()` (FFI `struct utsname`, 6×[65]c_char): sysname Linux→`Linux`, Darwin/FreeBSD/NetBSD/OpenBSD/DragonFly→`BsdApple`, SunOS→`Svr4`; fallback при неудаче — `cfg!(target_os)` (compile-time ветки C). На не-Linux FFI отключён cfg-ом, методы возвращают `-1`/`4096`.
- Тесты: 17 fake-based сохранены + 3 новых `cfg(all(unix,target_os="linux"))` smoke (page_size+mmap/munmap запись-чтение; install_kind==Linux и `-1` от i386/sysi86; asm codegen-link + x86_64 номера 154/205). `CARGO_TARGET_DIR=/tmp/opencode/real-w3b088 cargo test` — **20 passed**.

## API готово (реальная логика)

- Константы (7): `MODIFY_LDT_CONTENTS_DATA/STACK/CODE` (0/1/2), `LDT_ENTRIES` (8192), `LDT_ENTRY_SIZE` (8), `TEB_SEL_IDX` (17), `LDT_AUTO_ALLOC` (-1).
- `LDT_SEL(idx)` / `ldt_sel(idx)` — `(idx<<3)|(1<<2)|3`, const fn; `map_failed()` — `(void*)-1`.
- Тип `modify_ldt_ldt_s` (+ алиас `ModifyLdtLdtS`, dedup — см. NEEDS): `entry_number/base_addr/limit` полями, C-bitfield одним словом `bitfields`; геттеры/сеттеры `seg_32bit/contents/read_exec_only/limit_in_pages/seg_not_present/useable` (12 шт.) с усечением как C; `new_zeroed()`, `fs_segment_descriptor(base, page_size)` (поля из C:209-217); `svr4_ssd()` — сборка Solaris `ssd`.
- Тип `Ssd` (+ алиас `ssd`, dedup): `sel/bo/ls/acc1/acc2` как присваивания C-ветки `__svr4__`.
- `LDT_EntryToBytes(&desc) -> [c_ulong;2]` / `ldt_entry_to_bytes` — дословно C:169-181 (`seg_not_present`/`useable` игнорируются, `0xf000` всегда).
- Тип `ldt_fs_t` (dedup) из `ldt_keeper.h`: `fs_seg: *mut c_void`, `prev_struct: *mut c_char`; глобалы `fs_seg` (pub static mut), `FS_LDT` (private, = `TEB_SEL_IDX`); геттеры `current_fs_ldt()`, `get_fs_seg()`.
- Enum `LdtInstallKind` {Linux, BsdApple, Svr4, Os2} — runtime-замена compile-time веток C.
- `install_linux(os,&mut desc)->bool` — `set_thread_area`, при `<0` fallback `modify_ldt(0x1, desc, sizeof(desc))`, при `<0` снова — `false` (C: `return NULL`).
- `install_bsd(os,&mut desc,auto_alloc)->c_int` — слова + `i386_set_ldt`; при auto_alloc entry=`LDT_AUTO_ALLOC`, `ret` обратно в `desc.entry_number` и глобал `FS_LDT`.
- `install_svr4(os,&desc)->c_int`, `install_os2(addr)->u32` (`fs_ldt = addr>>16`) — как C.
- `Setup_FS_Segment(os)`/`setup_fs_segment(os)` — селектор `LDT_SEL(FS_LDT)` в трейт (asm — стаб).
- `LDT_Modify(os,func,ptr,_count)`/`ldt_modify` — мёртвый `#if 0` блок C: count захардкожен 16, `res>=0→res` иначе `-1`.
- `Setup_LDT_Keeper(os)->*mut ldt_fs_t`/`setup_ldt_keeper` — оркестрация C:186-280: mmap через трейт, `MAP_FAILED`→NULL, self-указатель по `+0x18`, дескриптор, ветка по `install_kind()` (Linux-провал → NULL без Setup_FS; BSD/Solaris-провал → продолжение, как C), `Setup_FS_Segment`, `prev_struct`=8 байт первым словом сегмента.
- `Restore_LDT_Keeper(os,ptr)`/`restore_ldt_keeper` — C:282-290: NULL/`fs_seg==NULL` → no-op; free prev, munmap, `fs_seg=0`, free keeper.

## Реализация за трейтом `LdtOs` (см. REALIZATION выше)

Дефолты трейта (9 методов) — безопасные заглушки «не поддерживается» без паник; Linux даёт `LinuxLdtOs`. Не стабы как раньше: `bsd_auto_alloc()->false`, `warn_dyld_bind_at_launch()` no-op (на Linux оба унаследованы).

Итого осмысленных публичных функций/методов: ~40 (с алиасами и `LinuxLdtOs`), типов: 5, констант: 10 (`SYS_MODIFY_LDT`/`SYS_SET_THREAD_AREA`/`SC_PAGESIZE_LINUX` арх.-cfg). Тесты: 20 (17 fake `LdtOs` + 3 Linux-smoke), `cargo test` зелёный (target в `/tmp/opencode/real-w3b088`).

## NEEDS

- **Интегратор**: Linux-реализация `LdtOs` готова (`LinuxLdtOs`, см. REALIZATION); остаются только не-Linux ветки — BSD `i386_set_ldt` с конвертацией `[c_ulong;2]`→`union descriptor`, Solaris `sysi86`, OS/2 — и выбор `bsd_auto_alloc()` по `cfg!(target_os)` (C: `USE_LDT_AA` = Apple/FreeBSD + `LDT_AUTO_ALLOC`).
- **dedup**: `modify_ldt_ldt_s` ≡ ядерный `struct user_desc` (`<asm/ldt.h>`) — оставить один при интеграции (layout bitfield-слова здесь эмулирует порядок C, не ABI-настоящий packed); `Ssd` ≡ Solaris `struct ssd` (здесь минимальные поля под присваивания C, не ABI); `LDT_AUTO_ALLOC` ≡ системная константа; `ldt_fs_t` проверить на дубль в wine-обвязке.
- Сигнатуры расходятся с `ldt_keeper.h` вынужденно: везде добавлен `os: &impl LdtOs`; `LDT_EntryToBytes` возвращает массив вместо out-параметра-указателя.
- `perror`/`printf`/`mp_msg` (в т.ч. Apple DYLD-warning C:195-198) в логику порта не вшиты — на реализации трейта (хук `warn_dyld_bind_at_launch`); `errno` в `LDT_Modify` не выставляется.
- Аллокации keeper/`prev_struct` — `Box` (`prev_struct` = `Box<[u8;8]>`): malloc-fail ветка C недостижима, указатели от Setup нельзя освобождать чужим free/malloc-пулом. Linux-fail ветка сохраняет C-утечку (`mem::forget(keeper)`, сегмент не munmap-ится) — если интегратор захочет чинить, это осознанное отступление.
- Глобалы `fs_seg`/`FS_LDT` — `static mut` без синхронизации: по исходному инварианту вызывать до создания первого потока.
