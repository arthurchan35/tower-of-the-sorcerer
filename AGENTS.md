# Working on Tower of the Sorcerer

Build the complete playable remake, not just connected maps: floors, encounters, animation and the systems they depend on. `rust/` is the active implementation; future ports may share game data, not engine code. The [README](README.md) is for players. Read [rust/AGENTS.md](rust/AGENTS.md) before changing the Rust port.

## One playable slice, one PR

1. **Design.** Reuse the GPT-6.2 Sol / Ultra designer session where possible. Agree on the player-visible outcome, reference behavior, exclusions and how to prove it. Use the [gameplay skill](.agents/skills/tower-gameplay/SKILL.md) for a floor, encounter or presentation change.
2. **Implement.** Start a fresh GPT-6.2 Astra / Max session per task. Branch from the current default branch; keep commits focused and use the maintainer-specified Git author. Keep that session for fixes until its PR is merged. Do not build the next dependent slice on an unmerged PR.
3. **Review.** After publication, use a fresh independent reviewer per PR. Follow [the review checklist](docs/REVIEW.md); send findings back to the original implementer. When the maintainer reserves a PR for personal review, leave it open: no agent approval, auto-merge or merge.
4. **Reassess.** After each slice, give the designer the actual playtest and review results. Identify what still fits the game and current framework, and what deserves a separate change. A milestone is not a reason to add a parallel framework.

If a requested model or permission is unavailable, report it rather than silently substituting. While work is active, report progress at the agreed cadence; honor the maintainer's pause and usage limits, and don't guess unavailable usage figures.

## Game and reference boundaries

- Use the [reference remake](https://gitee.com/SuYiHanr/mo-ta) to establish each mechanic; a map entry alone does not prove its event, reward or accessibility. Note deliberate deviations and why they are needed.
- Preserve hero-first deterministic combat, matching key costs, authored event gates and one-time rewards. A gate checks its own guards or story condition, not a floor-wide kill count.
- Verify provenance and reuse terms before adding reference artwork. If rights are unclear, create original art; record each asset's origin alongside the [sprite credits](rust/assets/sprites/NOTICE).
