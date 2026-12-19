# xash3drust

Rust rewrite of [FWGS Xash3D](https://github.com/FWGS/xash3d) (the GoldSrc-compatible engine behind Counter-Strike 1.6 etc.), ported file-by-file from C/C++.

> **Fully vibecoded.** This entire port — all 385 crates, the integration seams, the debugging of the grey screen, the FPS fix — was written by AI agents (OpenCode / Muse) driven from the terminal. No human wrote the Rust by hand; a human did drive, screenshot and say "почини". Expect AI-shaped code: honest about its limits below, tests where it matters.

> **Status: experimental port, not a playable game yet.** The Rust engine renders BSP world geometry with real textures, lightmaps and skybox, player physics (walk/gravity/jump) and studio models. Server spawn, both live CS DLL handshakes (server + client) and live player movement are now wired — see "What works / does not" below.

> **A note from the human (heratxd):** I, the great supervisor, mostly supervised the agent's slave subagents and ate Burger King while they did the work. Also: do not leave an agent alone on a task like this for too long — given enough time, the agents turn into cats. It starts with "мяу" and never really stops.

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
./target/release/xash3d -game cstrike +map awp_lego_2
```

(`+map` loads the world the same way `XASH_RUST_MAP=<name>` smoke runs do.)

Controls: WASD/arrows move, mouse look, Space jump.

Env diagnostics (off by default): `XASH_RUST_PIXELCHECK=1` counter/pixel logs, `XASH_RUST_SHOT=<file.ppm>` frame dump, `XASH_RUST_FRAMES=<n>` frame budget, `XASH_RUST_USE_C_ENGINE=1` legacy path loading the original C `libxash.so`.

## What works

- BSP world rendering: textures (miptex from BSP), lightmaps, skybox, depth/culling.
- Player physics: gravity, ground friction, accelerate, jump, BSP hull collision (hull1).
- Studio model rendering with embedded palette textures (`draw_studio_entity`).
- Console text rendering, cvar/cmd/filesystem glue, SDL window/input.
- **Live server spawn + CS game DLL handshake**: `GiveFnptrsToDll` → `GetEntityAPI2` → `pfnGameInit`, 313 `pfnSpawn` calls on `awp_lego_2` against the real `cs_amd64.so`, game frame (`StartFrame`/Think/Pre/PostThink), `pfnServerActivate`, delta codec fed from the real `delta.lst`.
- **Live `pfnRunPlayerMove`** (enginefuncs slot 104) on the real server DLL: a fakeclient falls under gravity from the spawn point and lands on the floor (centre z=36.03), then walks.
- **Live client DLL handshake**: probe + `Initialize(&gEngfuncs, 7)` on the real `client*.so` (37/37 exports), live engfuncs bodies (cvars, commands, hooks, COM_LoadFile/ParseFile), `HUD_GetRenderInterface(37)`, and a real `HUD_Init` (113 commands, 79 usermsg hooks, 31 events registered through our slots).
- **Live client player movement**: `CL_CreateMove` + `HUD_PlayerMove` against the real client DLL fall and land on the floor.
- `+map <name>` on the command line loads the world like in C (previously only the `XASH_RUST_MAP` smoke env did).

## What does not

- The shown window can still end up grey even though the framebuffer itself renders the map correctly (console overlay / swap path — known, parked).
- Weapons firing for real, sounds in game, doors/triggers gameplay, networking/multiplayer.
- The 2 stale wiring tests in `batches/W2-B046` that expect the old stub-success (the live handshake replaced it).

## Tests

Per-batch crates have their own tests (5,600+ across the tree). Run selectively, e.g.:

```sh
cd batches/W3-B020 && cargo test
```

Tests that need real game files read paths from `CS16_DIR` / `AWP_LEGO_BSP` env vars and skip gracefully when absent.

## Support

If this vibecoded experiment entertained you or proved useful:

- ⭐ Star the repo — cheapest support there is.
- ☕ Поддержать автора: https://yukino.my/support
- 🐛 Issues and PRs welcome, especially: the grey-window display bug, the 2 stale wiring tests in `batches/W2-B046`, sound, weapons.

## License / attribution

Port of FWGS Xash3D (GPL). Game assets (Half-Life / Counter-Strike) are Valve property and are not included.
