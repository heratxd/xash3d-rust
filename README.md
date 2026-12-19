# xash3drust

Rust rewrite of [FWGS Xash3D](https://github.com/FWGS/xash3d) (the GoldSrc-compatible engine behind Counter-Strike 1.6 etc.), ported file-by-file from C/C++.

> **Fully vibecoded.** This entire port — all 385 crates, the integration seams, the debugging of the grey screen, the FPS fix — was written by AI agents (OpenCode / Muse) driven from the terminal. No human wrote the Rust by hand; a human did drive, screenshot and say "почини". Expect AI-shaped code: honest about its limits below, tests where it matters.

> **Status: experimental port, not a playable game yet.** The Rust engine renders BSP world geometry with real textures, lightmaps and skybox, player physics (walk/gravity/jump) and studio models. Server-side spawn and the CS game-DLL handshake are not wired yet — see "What works / does not" below.

## Layout

- `xash3d-rs/` — the facade binary (`xash3d`) depending on all batch crates, plus `xtypes` (canonical shared types: `Vec3`, `qboolean`, `Point`, …).
- `batches/` — 385 independent crates, one per C/C++ source file (or small group), mapped in `INVENTORY.md`. Each batch keeps its own `SUMMARY.md`.
- `xash3d/` — **not included** (read-only C reference, clone FWGS/xash3d yourself if needed).

## Build

Pure `std`, no external crates. Links system `libGL` + `libSDL2` for the headed path.

```sh
cd xash3d-rs
cargo build --release
```

## Run

Needs your own copy of Half-Life / Counter-Strike 1.6 assets (maps, models, textures) — **no game assets are in this repo**.

```sh
LD_LIBRARY_PATH=/path/to/cs16 \
XASH_RUST_SDL=1 \
XASH_RUST_ROOTDIR=/path/to/cs16 \
XASH_RUST_MAP=awp_lego_2 \
./target/release/xash3d -game cstrike +fps_max 0
```

Controls: WASD/arrows move, mouse look, Space jump.

Env diagnostics (off by default): `XASH_RUST_PIXELCHECK=1` counter/pixel logs, `XASH_RUST_SHOT=<file.ppm>` frame dump, `XASH_RUST_FRAMES=<n>` frame budget, `XASH_RUST_USE_C_ENGINE=1` legacy path loading the original C `libxash.so`.

## What works

- BSP world rendering: textures (miptex from BSP), lightmaps, skybox, depth/culling.
- Player physics: gravity, ground friction, accelerate, jump, BSP hull collision (hull1).
- Studio model rendering with embedded palette textures (`draw_studio_entity`).
- Console text rendering, cvar/cmd/filesystem glue, SDL window/input.

## What does not

- Server spawn (`SV_SpawnServer`) and CS game DLL handshake (`GiveFnptrsToDll` → `GetEntityAPI` → `pfnGameInit`) — engine funcs table incomplete; `load_progs` honestly returns false. Two wiring tests in `batches/W2-B046` expect the old stub-success and currently fail (≈46 passed / 2 failed there). A test bot is drawn at the player-start spawn as an integration placeholder instead.
- Weapons, sounds, doors/triggers, networking/multiplayer.

## Tests

Per-batch crates have their own tests (5,600+ across the tree). Run selectively, e.g.:

```sh
cd batches/W3-B020 && cargo test
```

Tests that need real game files read paths from `CS16_DIR` / `AWP_LEGO_BSP` env vars and skip gracefully when absent.

## Support

If this vibecoded experiment entertained you or proved useful:

- ⭐ Star the repo — cheapest support there is.
- ☕ [Boosty](https://boosty.to/) / [Ko-fi](https://ko-fi.com/) — ссылки появятся здесь (TODO автора). Пока — просто звезда и форк.
- 🐛 Issues and PRs welcome, especially: server spawn + CS DLL handshake, the 2 failing wiring tests in `batches/W2-B046`, sound, weapons.

## License / attribution

Port of FWGS Xash3D (GPL). Game assets (Half-Life / Counter-Strike) are Valve property and are not included.
