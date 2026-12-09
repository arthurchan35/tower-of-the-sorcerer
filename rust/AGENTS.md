# Rust / Bevy port

These rules extend the [project workflow](../AGENTS.md). Run the commands below from `rust/`. [rust-toolchain.toml](rust-toolchain.toml) selects the compiler; [Cargo.toml](Cargo.toml) defines Bevy features and [Cargo.lock](Cargo.lock) fixes resolved versions. Use the pinned APIs. For an upgrade, check stable releases and the [Bevy migration guides](https://bevy.org/learn/migration-guides/); keep it separate from new gameplay.

## Where a change belongs

- **Rules:** [game/action.rs](src/game/action.rs) and [game/combat.rs](src/game/combat.rs) resolve turns from plain inputs. Reuse the same resolver for fights and preflight checks; test it without a Bevy app. Use the [data files](assets/data/) for placements and stat tables. The run's `Tower`, not a sprite, owns each cell; one player persists between floors.
- **Bevy boundary:** `GamePlugin` applies outcomes, `InputPlugin` emits buffered `TurnIntent` messages, and `RenderPlugin` presents the result. Use `AppState` for play/dialogue/game-over and named sets for ordering across plugins. Tile interpolation and atlas timers must not decide whether a fight, pickup or move happened.
- **Content:** Tile coordinates are zero-based from bottom left. [floor_links.json](assets/data/floor_links.json) opts stairs in by source floor and tile; validate each direction and landing. Keep unsupported cells blocked, not silently empty. Map JSON is compiled in; PNGs are loaded by the asset server. Add sheet frames/timing to [the atlas](assets/data/sprite_atlas.json).
- **Persistence:** Stage and validate a checkpoint before changing the live run. Keep supported old slots loadable; refuse invalid slots without mutation. The `dev-tools` feature is opt-in, starts with both toggles off, and cannot write a normal save.

## Check a code change

```sh
cargo fmt --check
cargo clippy --locked --all-targets
cargo test --locked
cargo test --locked --features dev-tools
```

Use a headless Bevy `App` for scheduling, input and scene integration. For player-visible changes, also launch `cargo run --locked` and exercise the changed path with real input; [the gameplay skill](../.agents/skills/tower-gameplay/SKILL.md) describes the evidence to keep. For docs-only changes, check links, paths and commands against the tree instead.
