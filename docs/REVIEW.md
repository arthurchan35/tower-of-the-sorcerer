# Reviewing a pull request

Review the published head against its intended base. Read the [project workflow](../AGENTS.md) and the [Rust guidance](../rust/AGENTS.md) for Rust changes. Judge the scope that was agreed, not the entire unfinished tower.

| When the PR changes… | Check… |
| --- | --- |
| A floor, encounter or reward | Compare the authored trigger, cost, guard identities, payout and one-time effects with the linked reference. Reproduce the critical route without developer powers; challenge one failure, return or alternate path. The [gameplay skill](../.agents/skills/tower-gameplay/SKILL.md) gives a method. |
| Save or developer behavior | Restart from an affected supported slot. Confirm a refused load leaves the run intact; check that development powers cannot write a save or complete a story gate merely by phasing through it. |
| Rendering, animation or input | Check native window evidence for the reviewed revision, not just unit tests. Look for stale tiles after stairs or reloads, animation that advances a turn twice, or a queued move slipping through dialogue. |
| Rust or Bevy architecture | Compare to the pinned engine, not an older tutorial. Check query membership, singleton assumptions and change detection where they affect behavior. Compiled-in JSON, the optimized dev profile and fallback art for untouched content are intentional. |
| Documentation only | Follow the links from the README and relevant instructions. Check file names, commands and skill metadata against the checkout. Skip unrelated game builds. |

Report blocking findings with a location, player-visible or engineering impact, and a way to reproduce or test them. Distinguish verified results from reported evidence. Send fixes to the same implementer, then recheck the new head.

**Merge only when authorized:** confirm the reviewed SHA is still current, required checks pass, and blockers are resolved. Use **rebase and merge**, never a merge commit or squash. Verify the result has linear history, the reviewed tree and the expected commit author. If review is reserved for the maintainer, stop with the PR open.
