# Tower of the Sorcerer / 魔塔

A turn-based puzzle RPG in Rust and Bevy. Each move matters: yellow, blue and red keys open matching doors, and the hero strikes first in deterministic combat. Sometimes the better move is to turn back for a potion rather than spend your last key.

The Rust port currently connects floors **0–50** (F0 and F44 need one-use Flyers; F50 is reached from F24). Floor 45’s top row leads to floor 46’s eastern aisle: three yellow doors and a Wizard you can pass without fighting, if you can survive the return. The optional floor-41 supply room can fund the climb. On floor 47, the west passage holds an attack gem and a potion; in the east, a Slime King, a yellow door and a Vampire Bat guard a key beside an Apprentice Wizard. Beyond it, a High Wizard retreats up a narrow passage; a Bomb from floor 37 offers an alternative to a costly fight. If you carry the F15 Pickaxe past both F37 caches, the F48 landing offers a different prize: the Jade Sword (+50 attack). Beyond F47’s northwest doors, F48’s eastern aisle leads past an Apprentice to a blue door and three potions. In the central chamber, one pair of Magic Guards halves your remaining HP on each crossing. Leave potions for the return crossing, or bring a second blue key to open the northwest shortcut and bypass the guard pair. The western Slime King, Vampire Bat and stair-guarding Apprentice still stand in your way. A separate yellow door leads to an Apprentice and a small treasure room; opening the door and stepping into the spell are two different turns. Back on F42, a Black Knight guards a red key for F49. An optional yellow door leads to a Vampire Bat, two loose yellow keys and a large potion. F43’s east rim offers a potion and a choice: keep a loose yellow key or spend it to reach a blue one without entering the Apprentice’s spell. On F49, the two High Wizards guard the lower magic door. Defeat both Black Knights beyond it to reach the Demon King. Break his guard formation to weaken him, then collect his treasures, including the Dragon Dagger. Back on F35, defeating the Magic Dragon opens the northern seal and exposes the Freeze Charm and three potions. Return to F13 with the charm to clear the lava and reach the Sacred Sword (+100 attack). On F25 a red key admits you to an optional Archmage fight; his defeat leaves four red keys to collect. On F26 three red doors and a lava moat guard the Princess. Speak to her, then return to F24: a passage opens beyond its red door. Its one-way portal leads to the final encounter on F50. If you cannot survive the fight, the portal stays closed and you can return to train. The [playthrough and save reference](docs/PLAYTHROUGH.md) covers routes, optional encounters, and what survives a restart. It contains spoilers.

## Run the game

Install [rustup](https://rustup.rs/); on Linux, also install the [native dependencies for this Bevy release](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md). Audio on Linux uses ALSA (Debian/Ubuntu builds need `pkg-config` and `libasound2-dev`). From the repository root:

```sh
cd rust
cargo run --locked
```

For a private **Linux x86-64 (glibc)** playtest, run `python3 rust/tools/package_linux.py /tmp/tower-playtest.tar.gz` from a clean repository root (Python 3.11+ and binutils). Verify the companion `.sha256` in the output directory, extract the archive, then run `tower-of-the-sorcerer/tower_of_the_sorcerer`. Keep its `assets/` alongside the executable. This package uses the host’s native libraries and graphics stack; it is not a portable installer. See the included sprite and audio notices before considering redistribution.

| Control | Action |
| --- | --- |
| Arrows / WASD | Move one tile or bump an enemy, door, item or NPC. |
| Enter / Esc | Advance dialogue or accept / decline an offer. During an ordinary fight, Enter finishes the animation. |
| K | Open the Monster Handbook after the F3 thief gives it to you. Up / Down turn pages; K or Esc closes it. Forecasts cover one melee fight, not spells or formations. |
| P | Spend the Pickaxe once: F37 northwest for the Bomb, F37 northeast for a red key, or the F48 landing for the Jade Sword. Elsewhere you keep it. |
| Page Up / Page Down | With the Pharaoh’s Scepter, revisit F1–F3 beside a stair. After the F41 wall rises, Page Up beside its north stair returns to the visited F42; Page Down beside its south stair returns to F40. |
| Y | Spend the F46 Master Key on this floor’s ordinary yellow doors. Authored payments stay manual; if no door qualifies, keep the key. |
| M | Use the Clock Mirror once to reflect on F39, or cross the raised F41 wall from (5,2) to (5,8). An unsafe reflection keeps the Mirror. |
| J | On F1, spend the F41 Down Flyer to visit F0 once. Take the Lucky Coin before returning; it doubles future combat gold only. |
| U | Use the western F45 Up Flyer on F43. Leaving F44 forfeits the visit; its two Elite Guards protect four potions and the Sacred Shield (+100 defense, immunity to wizard spells and Magic Guard halves). |
| E | Use the F47 Earthquake scroll once on F37. It opens ordinary masonry, not doors, and leaves every treasure to be picked up separately. |
| B | Use the carried Bomb cardinally beside the eastern High Wizard on F47. It grants no gold; elsewhere you keep it. |
| F | Use the reusable Freeze Charm on F13 or F26 to clear the lava directly above, below, left and right of you. |
| H | Drink the carried Holy Water once to restore HP equal to current attack + defense. |
| Tab / Esc | In a very small window, Tab opens the read-only inventory and advances through its pages; Tab on the last page or Esc closes it. |
| F5 / F9 | Save / load one slot between turns or after completing the campaign. During an ordinary fight, F5 saves its final result; F9 immediately restores a valid slot. No autosave. |
| N | Open the F5 Notepad; N or Esc closes it. On the completion screen, N starts a new game without changing the saved slot. |

The upper panes show the hero and the current melee opponent, with their starting HP before the first blow and updated HP after each strike. Stats, keys and held equipment are listed to the right of the board.

For testing, `cargo run --locked --features dev-tools` adds **F6** (invulnerability) and **F7** (no-clip). Both start off. This build can load a normal save but cannot write one; see the [control limits](docs/PLAYTHROUGH.md#developer-control-limits).

## Project references

- [Reference remake](https://gitee.com/SuYiHanr/mo-ta), [sprite credits](rust/assets/sprites/NOTICE), and [original turn sounds](rust/assets/audio/NOTICE).
- Contributing: [project workflow](AGENTS.md), [Rust development and checks](rust/AGENTS.md), and [PR review](docs/REVIEW.md).
