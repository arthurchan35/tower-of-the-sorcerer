# README.md

## Project: Tower of the Sorcerer / 魔塔 — Rust port

A turn-based, grid-based puzzle/RPG. The hero ascends a tower floor by floor, fighting monsters, collecting keys to open doors, and gathering items that boost stats. Combat is deterministic: `damage = max(0, attacker.attack - defender.defense)`; the hero strikes first each round and the two sides alternate until one dies.

Wikipedia (Chinese): https://zh.wikipedia.org/zh-cn/魔塔

The repository is intended to host implementations in multiple languages/engines, with **Rust as the first target**. Each implementation lives in its own top-level directory so they don't couple.

## Repository layout

- `rust/` — the Rust implementation (the active first version). See **Build / run** and **Rust crate layout** below.
- `Screenshot 2026-05-03 at 11.09.23 PM.png` — floor-1 UI reference (left HUD: HP/Atk/Def/Gold; right: equipped weapon/shield + name+icons; center: 11×11 map).

The repo's earlier C++ commits (`TowerOfTheSorcerer/Character.cpp`, `Hero.cpp`, etc.) are **abandoned**. Commit `5ebdfd8 remove all` deliberately wiped them — do not resurrect or reference.

## Game rules (essential)

- Hero stats: HP, Attack, Defense, Gold (cap 9990 in the original), plus keys in yellow / blue / red.
- Combat: hero strikes first; each side does `max(0, atk - def)` per round; if neither can damage the other the fight is impossible. Some monsters drain, regen, or hit twice.
- Doors: yellow / blue / red consume matching keys; cyan doors are event gates (typically "kill all monsters on this floor").
- Items: red gem +atk, blue gem +def, potions +HP, weapons/shields permanently set higher equipped stats, specials trigger scripted effects.
- Movement: arrow keys or WASD (one tile per press; turn-based).

### Current playable slice

You start on floor 1. Its upper-left stair takes you to floor 2; stepping onto the down stair there returns you beside the floor-1 stair. Opened doors, consumed pickups, defeated enemies, and hero stats persist for the current run (not across restarts). Floor 2 is an early slice, not a completed level: its up stair does not yet lead to floor 3, and its six iron doors and three NPCs are solid placeholders until their events are implemented. The blue door still requires a blue key; none is granted on arrival.

## Build / run

The Rust crate lives in `rust/`. Run the commands below from that directory.
[rustup](https://rustup.rs/) selects the pinned Rust 1.100.1 toolchain (with rustfmt and Clippy) automatically. The game uses Bevy 0.20's `2d` and `ui` feature collections; it does not compile the 3D or audio stacks. For native Linux builds, install the [Bevy system dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) for your distribution.

- `cargo run --locked` — build and launch the game window (Bevy 2D, Metal-backed on macOS).
- `cargo build --locked` — compile only.
- `cargo test --locked` — run the tests without opening a window.
- `cargo fmt --check` and `cargo clippy --locked --all-targets` — check formatting and lints.

### Developer controls (opt-in)

Run `cargo run --locked --features dev-tools` for a test build. The bottom badge shows both controls; each starts **off** on every launch. The normal build has no badge or developer key bindings.

- **F6 — Invulnerability:** winning fights cost no HP, even if they would ordinarily be lethal. You still need enough attack to damage the enemy, and a win awards the usual gold once.
- **F7 — No-clip:** walk through walls, colored doors and currently blocking NPCs/iron doors without altering them or spending keys. Step onto open ground before switching it off. Board edges still block movement; monsters, items and stairs still resolve normally.

First Bevy compile takes several minutes; the dev profile is configured to fully optimize dependencies (`opt-level = 3` for deps, `1` for our crate) so incremental rebuilds of our own code stay fast.

## Rust crate layout

The crate is **`lib + bin`** so the library is testable and the binary is a thin wrapper.

```
rust/
├── Cargo.toml              dev profile tuned for fast incremental rebuilds
├── assets/data/
│   ├── map.json            tile placements per floor
│   ├── floor_links.json    enabled floors and directed stair landings
│   ├── enemy_stats.json    combat stats keyed by monster ID
│   └── properties.json     resource catalog (env / item / actor / enemy)
└── src/
    ├── lib.rs              re-exports the modules
    ├── main.rs             builds the App, adds DefaultPlugins + game/input/render plugins
    ├── app_state.rs        AppState States enum (Playing / GameOver)
    ├── data/               serde structs + loaders, no Bevy types
    │   ├── map_info.rs     MapResourceInfo, load_map, filter_floor
    │   └── resource_info.rs ResourceInfo, ResourceKind, load_properties
    ├── game/               pure game logic + GamePlugin
    │   ├── stats.rs        PlayerStats (Component)
    │   ├── combat.rs       resolve_combat with the canonical max(0, atk-def) formula
    │   ├── floor.rs        Floor (one sparse map), Tile, TilePos (Component), DoorColor, ItemKind
    │   ├── tower.rs        run-local floor maps and validated, directed stair links
    │   ├── action.rs       step_player(tower, stats, location, dir, rules) -> ActionResult
    │   └── mod.rs          GamePlugin, GameSetup SystemSet, Player marker, StatusMessage resource
    ├── input.rs            InputPlugin, MoveIntent message, keyboard system
    └── render/             Bevy 2D rendering layer (the only Bevy-coupled code besides input + plugins)
        ├── sprite_catalog.rs SpriteCatalog resource, atlas loader (TextureAtlasLayout + image handles, frame indices, fps)
        ├── animation.rs    SpriteAnimation (looping frame cycle) + TileTransition (player tile-to-tile slide) components and their systems
        ├── tiles.rs        camera, tile sprites via SpriteCatalog (color fallback when key missing), player sprite, despawn-on-floor-change
        ├── hud.rs          UI Node with stats label + status label
        └── mod.rs          RenderPlugin (Startup + Update + OnEnter(state) handlers, RenderSetup SystemSet)
```

### Architectural conventions

- **Three plugins compose the App**: `GamePlugin` (state + logic), `InputPlugin` (keyboard → `MoveIntent`), `RenderPlugin` (sprites + HUD + state transitions). `main.rs` only wires them in.
- **Player is an entity** with a `Player` marker, `PlayerStats`, and `TilePos` components. It survives floor changes; its position snaps to the authored landing. There is exactly one Player entity at a time.
- **The tower is a run-local resource** with one sparse tile map per enabled floor. `CurrentFloor` selects the active one. The renderer replaces the tile layer on a floor change; an ordinary pickup, door or fight removes only its own sprite.
- **`AppState` (a Bevy `States` enum)** drives the game-flow state machine. The turn handler runs only `.run_if(in_state(AppState::Playing))`; stairs keep the game in `Playing` while `OnEnter(GameOver)` announces the end.
- **`StatusMessage`** is a separate `Resource` for the UI banner — UI concerns don't leak into the game state.
- **Pure-Rust action layer**: `game::action::step_player` takes plain `&mut` references and returns an `ActionResult` enum; the Bevy system in `game/mod.rs` is the only place that wires it to ECS. Combat tests call it without spinning up an `App`.
- **Buffered input**: `MoveIntent` is a Bevy `Message`, written by the keyboard system and read by the turn handler. Observer-triggered `Event`s are a separate API.
- **Asset loading**: data files (`map.json`, `floor_links.json`, `enemy_stats.json`, `sprite_atlas.json`) are `include_str!`-ed into the binary at compile time. Sprite PNGs in `assets/sprites/` are loaded at runtime via Bevy's `AssetServer`. Switch the data files to `AssetServer` only when hot-reload becomes worthwhile.
- **Sprite atlas**: 32px source art is rendered at `TILE_PX = 64` (2× integer scale) with `ImagePlugin::default_nearest()` for crisp pixel-art. The `SpriteCatalog` resource is built in a Startup system before the player is outfitted and the active tiles are rendered. Spritesheets are 4×4 grids of 32×32 frames (with `Environment-Stairs-Up.png` as a 1×1 exception); per-sheet grid dimensions live in `sprite_atlas.json`.
- **Animations**: each atlas entry declares `frames: [[col, row], ...]` and `fps`. Monsters get a `SpriteAnimation` component at spawn that cycles their idle bobbing frames forever. The Player has a separate `player_walk` atlas entry; its frames are attached only during movement. `TileTransition` lerps the Player's `Transform` between tiles over `PLAYER_WALK_DURATION`, while `SpriteAnimation` cycles the walk frames. Both components are removed when the slide completes and the Player snaps back to its idle frame. Game logic stays instantaneous (`TilePos` snaps); the visual layer plays catch-up.

### Enabling another stair

`assets/data/floor_links.json` opts floors in explicitly. Each link identifies an exact source stair by floor and tile, and a destination floor. Omitting `landing` uses that floor's player marker; an explicit `[col, row]` overrides it. For the descent from 2 to 1, the chosen landing is the free tile `[1, 10]` beside the stair. The loader rejects links from non-stairs or into occupied/off-board landings, and refuses unknown placements on enabled floors rather than turning them into empty ground. Stairs without a link stay visible but refuse travel.

### Coordinate system

`TilePos { col, row }` with origin at the bottom-left, `0..GRID_SIZE` in both axes. The source map data uses origin-centered floats (e.g. -5.0..=5.0); `TilePos::from_origin_centered` does the conversion at load.

## Working principles

**Always follow current Rust idioms and Bevy idioms, and apply standard turn-based-game design patterns** when adding or modifying code in `rust/`. Don't copy patterns from older Bevy versions or game engines without checking they still match the current Bevy major version. When in doubt between competing approaches, ask before committing — the user wants the codebase to track best practice as the project grows.

Concrete defaults this project commits to:

- **ECS-native where it earns its keep.** Entities + components for things that have many instances or change over time (Player, sprites). Resources for static or singleton state (Floor map, lookup tables, current status). Don't make tile entities just to be "ECS-pure" — random-access data is what HashMaps are for.
- **Plugins as the unit of organization.** Each top-level module exposes a `Plugin`; `main.rs` only composes plugins. Cross-plugin ordering goes through `SystemSet`s, not direct `.after(fn_name)` (the one current exception is the input → turn handler ordering, which is intentionally explicit because it's a single edge).
- **`States` for game flow**, never ad-hoc `bool` flags on resources. Gate Update systems with `.run_if(in_state(...))`; do transition work in `OnEnter(...)` / `OnExit(...)`.
- **Pure-Rust core.** `game::action` / `game::combat` take plain `&mut` and return enums; only the system in `game/mod.rs` translates between Bevy and the core. Tests run without a Bevy `App`.
- **Data-driven.** Numeric tuning (enemy stats, item amounts, drop tables) lives in `assets/data/*.json`, loaded once via serde. Don't bake numbers into Rust unless they're truly invariants of the rules (e.g. the combat formula).
- **Buffered messages.** Use `Message`, `MessageReader`, `MessageWriter` and `add_message` for queued communication between systems.
- **No backwards-compatibility shims.** This is a fresh codebase; if something has a better shape, change it everywhere.

## TODO / future work

- **Add artwork for tiles not yet in the atlas.** Floor 1 entities have real sprites (`rust/assets/sprites/`, mapped via `assets/data/sprite_atlas.json`). `render::tiles::tile_atlas_key` returns `None` for tiles we don't have keys for yet (blue/red doors/keys, NPCs). Those fall back to colored squares via `fallback_color_sprite`. When new floors need them, add the catalog entry + atlas key.
- **Polish the HUD to match the screenshot reference.** Current HUD is a top-anchored row; the reference has left/right side panels (Tower / HP / ATK / DEF / GOLD on the left; weapon / shield / character portrait on the right).
- **Further floor progression.** Implement floor 2's NPC and iron-door events, then validate floor 3's content and add its connections. Map placements for later floors alone do not make those floors playable.
- **Implement the unhandled item kinds.** `ItemKind::Unimplemented` covers items whose effect we haven't wired up (e.g. the teleport scepter). When floor coverage demands them, expand `ItemKind` and `apply_item`.
- **Asset hot-reload.** Floor and property JSON are baked in via `include_str!`. Migrate to `AssetServer` once edit-and-see-the-change becomes worthwhile (no rebuild needed; Bevy can watch the file and re-trigger the load system).
- **Cyan / magic doors.** Floor 1 only uses yellow doors, but `properties.json` defines magic doors that open after defeating specific enemies. Needs a per-floor "guard list → door entity" wiring once we get to floors that have them.
