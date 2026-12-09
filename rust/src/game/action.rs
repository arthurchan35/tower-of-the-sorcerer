use super::captain::{CaptainBeat, CaptainContact};
use super::combat::{CombatOutcome, resolve_combat};
use super::floor::{Blocker, Direction, DoorColor, ItemKind, Stair, Tile, TilePos};
use super::stats::PlayerStats;
use super::story::StoryBeat;
use super::tower::{Location, Tower};

/// The normal rules are the only public configuration in the standard build.
#[derive(Clone, Copy, Debug, Default)]
pub struct TurnRules {
    pub(crate) invulnerable: bool,
    pub(crate) no_clip: bool,
}

impl TurnRules {
    pub const STANDARD: Self = Self {
        invulnerable: false,
        no_clip: false,
    };
}

#[derive(Clone, Debug)]
pub enum ActionResult {
    Moved {
        to: TilePos,
    },
    Dialogue(StoryBeat),
    Bumped,
    Lava,
    CaptainProtected,
    AwaitingThief,
    Fought {
        at: TilePos,
        outcome: CombatOutcome,
        opened_gate: Option<Location>,
        dialogue: Option<StoryBeat>,
    },
    PickedUp {
        at: TilePos,
        item: ItemKind,
    },
    OpenedDoor {
        at: TilePos,
        color: DoorColor,
    },
    LockedDoor {
        color: DoorColor,
    },
    RevealedPassage {
        at: TilePos,
    },
    ChangedFloor {
        to: Location,
    },
    UnlinkedStair {
        stair: Stair,
    },
    BlockedBy {
        blocker: Blocker,
    },
}

/// Resolve one player input into a single discrete game step. Mutates the
/// floor and player state in place; returns a description of what happened
/// for the UI / status layer to consume.
pub fn step_player(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    player: &mut Location,
    dir: Direction,
    rules: TurnRules,
) -> ActionResult {
    let to = player.at.step(dir);
    let site = Location {
        floor: player.floor,
        at: to,
    };
    if !to.in_bounds() {
        return ActionResult::Bumped;
    }

    // Phasing treats a solid tile as open ground for this step only.
    let tile = tower
        .floor(player.floor)
        .get(to)
        .filter(|tile| !(rules.no_clip && tile.can_phase_through()));
    match tile.copied() {
        None => {
            player.at = to;
            ActionResult::Moved { to }
        }
        Some(Tile::Story(beat)) => {
            if beat.enters_tile() {
                player.at = to;
            }
            ActionResult::Dialogue(beat)
        }
        Some(Tile::Wall) => ActionResult::Bumped,
        Some(Tile::Lava) => ActionResult::Lava,
        Some(Tile::SecretDoor) => {
            tower.clear(site);
            ActionResult::RevealedPassage { at: to }
        }
        Some(Tile::ConcealedItem(item)) => {
            tower.set(site, Tile::Item(item));
            ActionResult::RevealedPassage { at: to }
        }
        Some(Tile::Door(color)) => {
            let key = match color {
                DoorColor::Yellow => &mut stats.yellow_keys,
                DoorColor::Blue => &mut stats.blue_keys,
                DoorColor::Red => &mut stats.red_keys,
            };
            if *key > 0 {
                *key -= 1;
                tower.clear(site);
                player.at = to;
                ActionResult::OpenedDoor { at: to, color }
            } else {
                ActionResult::LockedDoor { color }
            }
        }
        Some(Tile::Stairs(_)) if tower.captain.awaiting_outro(site) => ActionResult::AwaitingThief,
        Some(Tile::Stairs(stair)) => match tower.landing(site) {
            Some(to) => {
                *player = to;
                ActionResult::ChangedFloor { to }
            }
            None => ActionResult::UnlinkedStair { stair },
        },
        Some(Tile::Blocker(blocker)) => ActionResult::BlockedBy { blocker },
        Some(Tile::Item(kind)) => {
            apply_item(stats, kind);
            tower.clear(site);
            player.at = to;
            ActionResult::PickedUp { at: to, item: kind }
        }
        Some(Tile::Enemy(enemy)) => {
            match tower.captain.contact(site, enemy.id) {
                Some(CaptainContact::Protected) => return ActionResult::CaptainProtected,
                Some(CaptainContact::Challenge) => {
                    return ActionResult::Dialogue(StoryBeat::Captain(CaptainBeat::Challenge));
                }
                Some(CaptainContact::Fight) | None => {}
            }
            let outcome = resolve_combat(stats, &enemy, rules);
            let (opened_gate, dialogue) = if let CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } = outcome
            {
                stats.health -= hp_lost;
                stats.gold += gold_gained;
                player.at = to;
                tower.defeat_enemy(site, enemy.id)
            } else {
                (None, None)
            };
            ActionResult::Fought {
                at: to,
                outcome,
                opened_gate,
                dialogue,
            }
        }
    }
}

fn apply_item(stats: &mut PlayerStats, kind: ItemKind) {
    match kind {
        ItemKind::Cross => stats.has_cross = true,
        ItemKind::YellowKey => stats.yellow_keys += 1,
        ItemKind::BlueKey => stats.blue_keys += 1,
        ItemKind::RedKey => stats.red_keys += 1,
        ItemKind::Potion(amount) => stats.health += amount,
        ItemKind::AttackGem(amount) => stats.attack += amount,
        ItemKind::DefenseGem(amount) => stats.defense += amount,
        ItemKind::Weapon { kind, attack_bonus } => {
            if stats.weapon != Some(kind) {
                stats.attack += attack_bonus;
                stats.weapon = Some(kind);
            }
        }
        ItemKind::Shield {
            kind,
            defense_bonus,
        } => {
            if stats.shield != Some(kind) {
                stats.defense += defense_bonus;
                stats.shield = Some(kind);
            }
        }
        ItemKind::Unimplemented => {}
    }
}
