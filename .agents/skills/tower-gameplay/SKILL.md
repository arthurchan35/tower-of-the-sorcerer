---
name: tower-gameplay
description: Design or verify a Tower of the Sorcerer floor, encounter, reward, or animation from reference behavior through a playable route and native playtest.
---

# Prove one playable slice

1. **Read the encounter, not just the map.** In the [reference remake](https://gitee.com/SuYiHanr/mo-ta), pair the placement or prefab with its event/controller. Record the trigger, the cells and resources it changes, and what stays inaccessible. Link the source for any surprising rule or intentional deviation.
2. **Work the route before coding it.** Start from a reachable normal save, not a hand-built hero. Mark the entrance, forced fights, paid doors, optional supplies and safe exit. Track HP, attack/defense, gold and keys at the decisive step. For a refusal or a preflight check, show the player can still retreat with HP and keys intact. Do not invent a gate to make the math work.
3. **Play the candidate.** Keep the original slot untouched; point `TOWER_SAVE_PATH` at a disposable copy. Use normal input in a native window. Try the successful route and a relevant alternative or refusal. Observe the board, HUD and animation; revisit or restart for persistent effects. Developer no-clip and invulnerability can help diagnose a problem, not prove reachability.
4. **Hand off the evidence.** Give the starting floor/state, short input route, expected versus observed result, tested revision, and anything not tested. A second reviewer should be able to repeat the decisive step without the designer's session.

For level-design technique, see [critical paths and gating](https://github.com/gamedev-skills/awesome-gamedev-agent-skills/blob/main/skills/disciplines/level-design/SKILL.md). For ECS trade-offs, see the [Bevy skill](https://github.com/gamedev-skills/awesome-gamedev-agent-skills/blob/main/skills/other-engines/bevy-ecs/SKILL.md); the version in [the project manifest](../../../rust/Cargo.toml) takes precedence.
