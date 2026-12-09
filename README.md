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
- Doors: yellow / blue / red consume matching keys; cyan doors are event gates tied to particular guards or story events.
- Items: red gem +atk, blue gem +def, potions +HP, weapons/shields add their full pickup bonus and update the equipped item, specials trigger scripted effects.
- Movement: arrow keys or WASD (one tile per press; turn-based).

### Current playable slice

Floors 1–10 connect in both directions. Defeating the floor-10 captain opens the stairs to floor 11. On your first trip into floor 3, the Demon King's ambush sends you to the prison on floor 2. Bump into the thief and press **Enter** to finish each conversation. His tunnel leads back into the tower. After escaping, you can collect the blue key on floor 3 and use it on the north blue door on floor 2; no key is granted by the script.

Capture resets HP/ATK/DEF to 400/10/10 and unequips any weapon and shield; it keeps your gold and keys. The capture, opened tunnel, NPC movement, and consumed items persist on revisits and are included in a manual save. Floor 4 leads to the Iron Sword on floor 5. The concealed passage to it looks like an ordinary wall. Bump once to open it without spending a key, then move again to pass. Picking up the sword equips it and adds 10 attack; the HUD shows the equipped weapon.

Beyond floor 5 you can reach the Iron Shield on floor 9. It equips alongside the sword and adds 10 defense. Floor 9's concealed passage uses the same bump-to-open rule as floor 5's. The shield is reachable whether you kept the floor-3 blue key or spent it at the prison door: yellow keys and supplies on earlier floors give a second route. Both routes can be played without developer controls or shop upgrades.

After finding the shield, revisit the lower floors for attack gems and supplies. Return to floor 8 and defeat both Apprentice Guards beside the magic door, in either order, to open the room containing the red key. Defeating other enemies or phasing through the door does not open it. The key and its chamber persist within the run.

Use the red key on floor 10 to reach the Skeleton Captain. Enter the center of the room and confirm the encounter. Defeat his summoned guards to open the upper gate, then approach the captain, confirm his challenge, and attack. When he falls, confirm the victory to open the lower gate and reveal the spoils and south stair. Speak to the thief on your way out. The formation, collected rewards, and stair persist when you return. Floor 11 leads to the Silver Shield. Its magic door opens only after both High Mages flanking it fall; the third High Mage elsewhere on this floor does not count. The shield adds 20 defense, on top of any bonus from the Iron Shield, and the HUD shows the new equipment.

If you arrive with no keys, collect the captain’s spoils and the red gem in floor 10’s right wing. The southeast stair on floor 11 leads to floor 12. Beyond one yellow door and an Orc is a blue key for the shield route back on floor 11. The floor-12 merchants remain inactive; the concealed merchant stays behind a solid wall.

The [Fire Jar](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel12Actor3.cs) in the south of floor 12 is open. Bump it and press **Enter** to spend 50 gold, or **Esc** to leave for free. Each purchase grants one random gift: 31% chance of 100–399 HP, 30% of 4–19 attack, 30% of 4–19 defense, or 9% of 40–199 gold. The gold prize is before the fee, so a roll can lose up to 10 gold net. Bump the jar again for another offer; the price stays the same. Your normal save keeps the resulting stats and gold.

Cross the bottom corridor on floor 13 rather than the lava lake: opening the yellow door does not make the lava walkable or grant the Sacred Sword. On floor 14, a concealed passage on the south side leads to the up stair. On floor 15 the Giant Octopus blocks the center. Talk to the [thief](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel15Actor2.cs) in the northeast and press Enter to open the northern stair passage. The octopus, its [magic gate](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/MagicDoorOctopusController.cs) and its pickaxe remain for a later slice.

For the floor-14 red key, open the northwest blue door and defeat the three Orc Warriors to expose the key under their [guarded wall](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/SpecialWallController1.cs). Step onto the key to collect it. The [merchant](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel15Actor1.cs) in the southeast of floor 15 sells one blue key for 200 gold; any spare blue key also works. Press **Enter** to buy or **Esc** to decline. Talk to him again after buying for a hint about the Cross.

The thief’s stair leads to floor 16. Gather yellow keys in the northwest and find the blue key on the east side to open the central blue door. The central Orc Warrior can be bypassed via the west aisle. On floor 17, each [magic gate](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/MagicDoorController.cs) opens only when both guards directly below it are defeated. Two pairs of Apprentice Guards protect the [Silver Sword](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Item/EventItemEquipmentWeapon2.cs) on the west; the Orc and Orc Warrior pairs on the east guard an optional cache. The Silver Sword adds the full 20 attack to your current stats. Floor 16's old-man hint and concealed Holy Water event are not implemented yet.

The north stairs on floor 17 lead to floor 18. A blue key and two yellow keys are in the northeast. Use the blue key in the northwest to reach the [Old Man](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel18Actor1.cs) directly, or take the hidden passage and spend it on the central door to reach the southern gem rooms. The western yellow doors give a second route to the Old Man. Bump him, then press Enter: he explains what you need to break a Stone Man’s armor and leaves without changing your stats or keys. His departure persists on reload. The journal is not implemented yet.

Take the stairs in the northwest corner of floor 18 to floor 19. The eastern Orc Warrior route leads past a potion and keys, then around to the stair to floor 20. The F20 outer wings are open: the west wing holds attack and defense gems; bring a yellow key and a blue key to get through both doors. If supplies are short, floor 15 still has a large potion in the east and a blue key in the west. These are one-time authored pickups, not shop purchases. On returning to floor 19, the optional northeast attack gem offers a further use for yellow keys.

A blue key opens the central chamber on floor 19. Bring at least 69 attack and enough HP to get past a Stone Man. Bump the loose walls beyond the guard: the second wall reveals the Cross, and the next step picks it up. The [Cross](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Manager/CombatManager.cs) is always active once collected: it doubles damage **after defense** against Orcs, Orc Warriors and Vampires. It does not raise the displayed attack stat or help against Stone Men. If you have already spent your last blue key, check the western cache on floor 14 and the gem rooms on floors 11 and 12.

On floor 20, bring a red key to the Vampire’s chamber. If you cannot win, the red door refuses your attempt **without spending the key**. If it opens, you can still turn back; stepping farther inside closes the room behind you. The [eight bats](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel20Floor1.cs) become one Vampire, not eight fights. The boss has 444 HP, 199 attack and 66 defense and pays 144 gold. After the [victory dialogue](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Enemies/VampireController.cs), the gates open and three large potions, three attack gems, three defense gems and three yellow keys appear on the floor. Pick them up normally. The northern stairs reach floor 21, where an [old man](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel21Actor1.cs) gives a one-time hint. The stairs behind you return to floor 20.

The southern stairs on floor 21 lead through the narrow corridor on floor 22 to floor 23. Here a bump against apparently empty space can reveal a [solid wall](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/HideWallController.cs). Unlike the secret passages below, a revealed wall stays put. The 43 wall cells form a message; an [old man](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel23Actor1.cs) offers a one-time clue. You can explore the pattern at your own pace or continue up without revealing it. Neither the walls nor the old man grant an item.

Walk around the outside of floors 24–26 to reach floor 27. You do not need to open any red gates, fight the Archmage, or cross lava. All six stair landings between floors 24 and 27 are at the southwest entrance, one tile east of the corner, in both directions ([reference stairs](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Manager/LevelManager.cs)). The floor-24 transport, the [Archmage encounter](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel25Floor1.cs) on 25 and the [Princess encounter](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel26Actor1.cs) on 26 are not active yet. Their red gates never spend a key.

On floor 27, follow the narrow middle corridor north and bump the [old man](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel27Actor1.cs). He describes a well-prepared traveler: 1500 HP, 80 attack, 98 defense, one blue key and five yellow keys. This is advice, not an entry requirement. Press **Enter** and he leaves; no stats, items or keys change. The eastern up stair lands next to the eastern down stair on floor 28. Take the southwest stair to floor 29. Floor 28’s optional stat trader is not active yet.

On floor 29, bump the [thief](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel29Actor1.cs) in the north. If any of floor 23’s 43 wall cells are still hidden, he waits while you go back. Once you’ve revealed them all, press **Enter** in his conversation. He leaves and opens the wall immediately south of him. Walk through it and take the stairs to floor 30. No item, key or teleport is awarded.

On floor 30, the [magic door](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/MagicDoorSlimeController.cs) opens only when all six slimes directly below it have been defeated. Each pays its ordinary combat reward; the seal adds no bonus. The stair beyond the seal leads to floor 31.

On floor 31 the western wing holds a blue key, and the southeast holds four yellow keys and a large potion. Those are optional supplies: the center staircase is guarded by just two Orc Warriors. The Knight in the southwest guards a defense gem; you need more than 105 attack to damage him. The old man in the northeast warns you about Two-Handed Swordsmen and then leaves. The [southwest merchant](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel31Actor2.cs) sells four yellow keys and one blue key together for 1000 gold. Bump him and press **Enter** to buy, or **Esc** to leave the offer for later. He stays after the sale: speak to him again to hear his hint about the tower’s 50 floors, then he leaves.

On floor 32, step north from the landing to meet the [Knight Captain](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel32Floor1.cs). If the fight would be impossible or lethal, you stay beside the down stair and can return to prepare. Otherwise press **Enter**: the Captain charges you, and a victory pays his usual 100 gold. Confirm his challenge to meet again on floor 40 and he departs. This first duel never repeats. The two Veteran Guards protect a separate treasury in the west; neither is part of the Captain’s challenge. The Water Jar is inactive. The northeast stair connects to floor 33; its return stair brings you back beside it.

On floor 33, go through the yellow door just west of the landing; there’s a large potion at the east end of that hallway. Enter the southern vault from the north and [two magic doors close](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel33Floor2.cs). If you cannot survive **all** the remaining guards, you stay outside and can go back for supplies. Inside, defeat the two Ghost Warriors and two Warriors in any order. The [paired doors](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/MagicDoorSwardmanController.cs) reopen together, with no extra payout. The [Knight Sword](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Item/EventItemEquipmentWeapon3.cs) in the room beyond adds **40 attack** once, on top of the hero’s existing attack. The western side entrance and the old man’s advice are not active in this slice. The northwest stair leads to floor 34; the stair beside its landing goes straight back.

On floor 34, the long middle corridor has eight guard booths. Each has its own yellow door. Defeat those eight guards, in any order, to make the [western wall](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/SpecialWallController2.cs) reveal one red key, with a yellow key at each of the four corners around it. The keys appear on the board, not in your inventory: pick up as many as you want and leave the rest for later. Neither the cache nor the Knight Sword is required to visit this floor. If you're short on keys, earlier reserves include the veteran treasury on floor 32 and the northwest room on floor 31. The southern stair now leads to floor 35; its down stair returns beside the same entrance.

On your first visit to floor 35, a [sealed wall](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/SpecialWallController3.cs) marks another thief encounter. Return to floor 2. The northern blue door only costs a key if you haven't opened it before. Defeat both [Veteran Guards](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/IronDoorController.cs) to open all six iron doors; you can do this before the thief is captured. The old tunnel from your own escape is a separate event. Speak to the [thief in the southeast cell](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel2Actor2.cs) and press **Enter**. He goes to floor 35; you stay in the prison. The three western potions are ordinary pickups, not rescue rewards.

On returning to floor 35, the west passage is already dug. You can follow the loose stones along the outer edge before or after saying [goodbye](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel35Actor1.cs). Each loose stone takes one bump to uncover and another step to enter. The [Magic Dragon](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Resources/Enemies/Enemy-Dragon-1-1.prefab) covers a 3×3 area and has 250 defense. Its three potions, Freeze artifact and northern seal are not available in this slice. You do not have to fight it to reach the northeast stair. It leads to floor 36. On the way back, you land immediately west of that stair: the [reference return coordinate](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Manager/LevelManager.cs) points inside a solid wall on floor 35, so the port uses its only open neighbor.

On floor 36 the east edge reaches the southern stair without spending a key, but a Two-Handed Swordsman and a Knight block the way. The middle corridor spends two yellow keys and avoids the swordsman. At 130 attack and 141 defense with the Cross, the east edge costs 1,073 HP. Crossing the middle to the southern hall costs 612 HP; turning west there leads toward the supplies, while turning east puts another Two-Handed Swordsman between you and the stair. A large potion and a yellow key lie in the southwest. The [old man](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel36Actor1.cs) in the northwest explains how four movement artifacts can help you avoid stronger enemies. Press **Enter** and he leaves; he does not grant the artifacts. The stairs back to floor 35 remain open. Floor 37 is not connected yet.

The floor-6 elder and merchants on floors 6 and 7 remain noninteractive. Earlier unfinished encounters include the floor-4 shop and elder, floor-5 notepad, floor-3 handbook, and rewards offered by the other two floor-2 prisoners.

The sequence and coordinates were checked against the reference remake's [ambush](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel3Floor.cs), [thief encounter](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel2Actor1.cs), and [stair data](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Manager/LevelManager.cs). The sword and hidden passage were checked against the [weapon pickup](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Item/EventItemEquipmentWeapon1.cs) and [keyless wall-door prefab](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Resources/Environments/Environment-Door-Wall.prefab) in the same reference project. The [shield pickup](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Item/EventItemEquipmentArmor1.cs) confirms the defense bonus. The [reference magic door](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Environment/MagicDoorController.cs) uses its assigned guards. The [High Mage prefab](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Resources/Enemies/Enemy-Master-2-1.prefab) and [Silver Shield pickup](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Item/EventItemEquipmentArmor2.cs) supply the guard stats and defense bonus. The floor-10 [formation](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel10Floor1.cs), [victory rewards](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Controller/Enemies/BoneCaptainController.cs), and [thief encounter](https://gitee.com/SuYiHanr/mo-ta/blob/master/Assets/Scripts/Event/Level/EventLevel10Floor2.cs) were checked against the reference. This port uses its existing map and sprite sheets (including generic crossed-swords and round-emblem icons), new Rust logic, original dialogue, and original two-frame pixel art for the floor-31 merchant, Magic Dragon, late thief, floor-36 old man and Orc Warrior; no new external assets are bundled.

## Build / run

The Rust crate lives in `rust/`. Run the commands below from that directory.
[rustup](https://rustup.rs/) selects the pinned Rust 1.100.1 toolchain (with rustfmt and Clippy) automatically. The game uses Bevy 0.20's `2d` and `ui` feature collections; it does not compile the 3D or audio stacks. For native Linux builds, install the [Bevy system dependencies](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md) for your distribution.

- `cargo run --locked` — build and launch the game window (Bevy 2D, Metal-backed on macOS).
- `cargo build --locked` — compile only.
- `cargo test --locked` — run the tests without opening a window.
- `cargo fmt --check` and `cargo clippy --locked --all-targets` — check formatting and lints.

### Manual save

**F5** saves the current run to one slot; **F9** restores it, even after closing and restarting the game. Use them between turns, outside dialogue. There is no autosave. If a slot is missing, damaged, or from an incompatible content revision, the HUD explains why it was not loaded and your current game is untouched. The developer build can load the normal slot, resetting both test controls to off, but **never writes it**.

The slot is `tower-of-the-sorcerer/slot.json` under the OS data folder: `$XDG_DATA_HOME` (default `~/.local/share`) on Linux, `~/Library/Application Support` on macOS, and `%LOCALAPPDATA%` on Windows. Set `TOWER_SAVE_PATH` to a separate file path for testing. Schema 1 slots from the floor-11, floor-12, floor-15, floor-17, floor-18, floor-20, floor-21, floor-24, floor-27, floor-30, floor-32, floor-33, floor-34, floor-35 and first floor-36 releases still load. In floor-11 slots, if both shield guards were already defeated, the previously inert door now opens; if one remains, defeating it opens the door normally. Loading never rewrites the file. On older saves where the three floor-14 guards were already defeated, loading reveals their previously inaccessible key without adding it to the inventory. Floor-21 slots preserve the Vampire’s paid entrance, active fight, victory and individually collected treasures. Floor-24 slots keep each floor-23 wall you revealed and whether its old man has left. Floor-27 slots preserve the old man’s departure. Floor-30 slots keep the thief’s passage and exactly which of the six slimes remain. Floor-32 slots keep the floor-31 supplies, the old man’s departure and whether the Knight Captain has left. New slots remember which of the four floor-33 vault guards remain, the state of both doors and the Knight Sword. Saving in the vault between fights is safe. Finish both lines of the Captain’s dialogue before saving. Older floor-20 slots must still describe the dormant chamber; loading one never spends a key or starts the fight. A revealed but uncollected Cross stays on the map after a restart. Floor-34 slots keep their claimed and unclaimed cache keys. If both floor-2 guards were already defeated in an older release, the six previously inert cell doors now open. Floor-35 saves keep the thief, tunnel and loose stones exactly as you left them, even if you haven’t said goodbye. New saves also remember the floor-36 guide, opened doors, fights and pickups. An earlier floor-36 save starts with the floor-31 offer still available. New slots distinguish the unsold bundle, the paid merchant waiting to give his hint and his departure. Unknown revisions are rejected.

### Developer controls (opt-in)

Run `cargo run --locked --features dev-tools` for a test build. The bottom badge shows both controls; each starts **off** on every launch. The normal build has no badge or developer key bindings.

- **F6 — Invulnerability:** winning fights cost no HP, even if they would ordinarily be lethal. You still need enough attack to damage the enemy, and a win awards the usual gold once. The floor-32 Knight Captain requires a normally survivable fight before he appears. The floor-33 vault checks the combined damage of all surviving guards before it seals either door. The Vampire still checks whether you could survive without invulnerability before accepting the key and again before sealing the room. After entry, F6 can still prevent damage in the fight. Invulnerability does not bypass the scripted capture.
- **F7 — No-clip:** walk through ordinary walls, concealed passages, doors, and noninteractive NPCs without altering them or spending keys. The Vampire’s red entrance still requires a real key, and an active Vampire chamber stays sealed even with no-clip. Phasing through a floor-23 letter does not reveal it; the sealed gates on floors 24–26, the transport, the Archmage and the Princess remain inactive. The floor-29 passage, the floor-30 guard seal, the floor-32 Captain trigger and veteran treasury, and the uncleared floor-33 vault cannot be bypassed through their surrounding walls. The six floor-2 cells and the closed floor-35 bypass cannot be phased open; the Dragon and its seal remain solid. Step onto open ground before switching no-clip off. Board edges and lava still block movement; monsters, items, stairs, and active story encounters still resolve normally.

First Bevy compile takes several minutes; the dev profile is configured to fully optimize dependencies (`opt-level = 3` for deps, `1` for our crate) so incremental rebuilds of our own code stay fast.

## Rust crate layout

The crate is **`lib + bin`** so the library is testable and the binary is a thin wrapper.

```
rust/
├── Cargo.toml              dev profile tuned for fast incremental rebuilds
├── assets/data/
│   ├── map.json            tile placements per floor
│   ├── floor_links.json    enabled floors and directed stair landings
│   ├── prison_break.json   capture landing, tunnel, and weakened stats
│   ├── thief_passage.json  upper-floor thief and the wall he opens
│   ├── guard_gates.json    exact guard IDs and positions for seals on floors 8, 11, 14, 17, 30 and 32
│   ├── captain_chapter.json floor-10 formation, spoils, and stage exit
│   ├── enemy_stats.json    combat stats keyed by monster ID
│   └── properties.json     resource catalog and numeric equipment bonuses
└── src/
    ├── lib.rs              re-exports the modules
    ├── main.rs             builds the App, adds DefaultPlugins + game/input/render plugins
    ├── app_state.rs        AppState States enum (Playing / Dialogue / GameOver)
    ├── data/               serde structs + loaders, no Bevy types
    │   ├── map_info.rs     MapResourceInfo, load_map, filter_floor
    │   └── resource_info.rs ResourceInfo, ResourceKind, load_properties
    ├── game/               pure game logic + GamePlugin
    │   ├── stats.rs        PlayerStats (Component)
    │   ├── combat.rs       resolve_combat with the canonical max(0, atk-def) formula
    │   ├── floor.rs        Floor (one sparse map), Tile, TilePos (Component), DoorColor, ItemKind
    │   ├── tower.rs        run-local floor maps and validated, directed stair links
    │   ├── story.rs        one-shot capture, escape, and thief departure
    │   ├── captain.rs      floor-10 encounter phases and atomic board updates
    │   ├── knight_captain.rs  floor-32 challenge, charge and retreat
    │   ├── knight_vault.rs    floor-33 shared guard roster, admission and paired doors
    │   ├── action.rs       step_player(tower, stats, location, dir, rules) -> ActionResult
    │   └── mod.rs          GamePlugin, GameSetup SystemSet, Player marker, StatusMessage resource
    ├── input.rs            InputPlugin, TurnIntent (move/confirm), keyboard system
    └── render/             Bevy 2D rendering layer (the only Bevy-coupled code besides input + plugins)
        ├── sprite_catalog.rs SpriteCatalog resource, atlas loader (TextureAtlasLayout + image handles, frame indices, fps)
        ├── animation.rs    SpriteAnimation (looping frame cycle) + TileTransition (player tile-to-tile slide) components and their systems
        ├── tiles.rs        camera, tile sprites via SpriteCatalog (color fallback when key missing), player sprite, despawn-on-floor-change
        ├── hud.rs          UI Node with stats label + status label
        └── mod.rs          RenderPlugin (Startup + Update + OnEnter(state) handlers, RenderSetup SystemSet)
```

### Architectural conventions

- **Three plugins compose the App**: `GamePlugin` (state + logic), `InputPlugin` (keyboard → `TurnIntent`), `RenderPlugin` (sprites + HUD + state transitions). `main.rs` only wires them in.
- **Player is an entity** with a `Player` marker, `PlayerStats`, and `TilePos` components. It survives floor changes; its position snaps to the authored landing. There is exactly one Player entity at a time.
- **The tower is a run-local resource** with one sparse tile map per enabled floor. `CurrentFloor` selects the active one. The renderer replaces the tile layer on a floor change; the renderer refreshes only the cells that changed for a pickup, door, or fight, including a door opened by the last guard.
- **`AppState` (a Bevy `States` enum)** drives the game-flow state machine. Movement is accepted only in `Playing`; each `Dialogue` waits for fresh input and discards movement. An offer labels its Enter-to-buy and Esc-to-decline controls; other dialogue advances on Enter. A confirmation changes the board once. Stairs and scripted floor changes share the same presentation cut.
- **`StatusMessage`** is a separate `Resource` for the UI banner — UI concerns don't leak into the game state.
- **Pure-Rust action layer**: `game::action::step_player` takes plain `&mut` references and returns an `ActionResult` enum; the Bevy system in `game/mod.rs` is the only place that wires it to ECS. Combat tests call it without spinning up an `App`.
- **Buffered input**: `TurnIntent` is a Bevy `Message`, written by the keyboard system and read by the turn handler. Observer-triggered `Event`s are a separate API.
- **Asset loading**: data files (`map.json`, `floor_links.json`, `prison_break.json`, `enemy_stats.json`, `sprite_atlas.json`) are `include_str!`-ed into the binary at compile time. Sprite PNGs in `assets/sprites/` are loaded at runtime via Bevy's `AssetServer`. Switch the data files to `AssetServer` only when hot-reload becomes worthwhile.
- **Sprite atlas**: 32px source art is rendered at `TILE_PX = 64` (2× integer scale) with `ImagePlugin::default_nearest()` for crisp pixel-art. The `SpriteCatalog` resource is built in a Startup system before the player is outfitted and the active tiles are rendered. Spritesheets are 4×4 grids of 32×32 frames (with `Environment-Stairs-Up.png` as a 1×1 exception); per-sheet grid dimensions live in `sprite_atlas.json`.
- **Animations**: each atlas entry declares `frames: [[col, row], ...]` and `fps`. Monsters get a `SpriteAnimation` component at spawn that cycles their idle bobbing frames forever. The Player has a separate `player_walk` atlas entry; its frames are attached only during movement. `TileTransition` lerps the Player's `Transform` between tiles over `PLAYER_WALK_DURATION`, while `SpriteAnimation` cycles the walk frames. Both components are removed when the slide completes and the Player snaps back to its idle frame. Game logic stays instantaneous (`TilePos` snaps); the visual layer plays catch-up.

### Enabling another stair

`assets/data/floor_links.json` opts floors in explicitly. Each link identifies an exact source stair by floor and tile, and a destination floor. Omitting `landing` uses that floor's player marker; an explicit `[col, row]` overrides it. For the descent from 2 to 1, the chosen landing is the free tile `[1, 10]` beside the stair. The loader rejects same-floor links, links from non-stairs, and occupied/off-board landings, and refuses unknown placements on enabled floors rather than turning them into empty ground. Stairs without a link stay visible but refuse travel.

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

- **Add artwork for tiles not yet in the atlas.** Floor 1 entities have real sprites (`rust/assets/sprites/`, mapped via `assets/data/sprite_atlas.json`). `render::tiles::tile_atlas_key` returns `None` for tiles we don't have keys for yet (e.g. NPCs). Unmapped tiles fall back to colored squares via `fallback_color_sprite`. When new floors need them, add the catalog entry + atlas key.
- **Polish the HUD to match the screenshot reference.** Current HUD is a top-anchored row; the reference has left/right side panels (Tower / HP / ATK / DEF / GOLD on the left; weapon / shield / character portrait on the right).
- **Further floor progression.** Fill in the floor-2 captive rewards, floor-3 handbook, floor-4 shop and elder, floor-5 notepad, and floor-6/7 NPCs as later routes need them. Extend the stairs only with verified landings and a playable route. Map placements for later floors alone do not make those floors playable.
- **Implement the unhandled item kinds.** `ItemKind::Unimplemented` covers items whose effect we haven't wired up (e.g. the teleport scepter). When floor coverage demands them, expand `ItemKind` and `apply_item`.
- **Asset hot-reload.** Floor and property JSON are baked in via `include_str!`. Migrate to `AssetServer` once edit-and-see-the-change becomes worthwhile (no rebuild needed; Bevy can watch the file and re-trigger the load system).
- **Other guarded rooms.** The floor-8 and floor-11 doors, floor-14 key cache, four floor-17 gates, floor-30 slime seal and floor-32 veteran treasury use the same validated position-and-enemy-ID rule. The floor-2 cell bank instead opens all six doors for one guard pair; only the late thief is currently interactive.
