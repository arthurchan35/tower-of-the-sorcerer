use super::captain::{CaptainBeat, CaptainContact};
use super::combat::{CombatOutcome, StrikePlan, resolve_with_strikes};
use super::floor::{Blocker, Direction, DoorColor, ItemKind, LetterWall, Stair, Tile, TilePos};
use super::stats::PlayerStats;
use super::story::StoryBeat;
use super::tower::{
    Location, Tower, f43_high, f43_knights, f43_link, f47_passage, f47_treasury, f48_chamber,
};
use super::wizard::{high, north_room};
use super::{archmage, gauntlet, knight_captain, knight_vault, octopus, shield_trap, vampire};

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

/// The cells that changed when one guard formation released its seal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateOpening {
    One(Location),
    Pair([Location; 2]),
    Retreat([Location; 2]),
    Prison([Location; 6]),
    KeyCache([Location; 5]),
    Archmage,
    Dragon,
}

impl GateOpening {
    pub fn cells(&self) -> &[Location] {
        match self {
            Self::One(site) => std::slice::from_ref(site),
            Self::Pair(sites) | Self::Retreat(sites) => sites,
            Self::Prison(sites) => sites,
            Self::KeyCache(sites) => sites,
            Self::Archmage => &archmage::PRIZES,
            Self::Dragon => &super::dragon::CHANGES,
        }
    }
}

#[derive(Clone, Debug)]
pub enum ActionResult {
    Moved {
        to: TilePos,
    },
    Dialogue(StoryBeat),
    Scene {
        beat: StoryBeat,
        changes: Vec<Location>,
    },
    VaultEntered {
        sealed: bool,
        changes: [Location; 3],
    },
    VaultSideEntered,
    VaultExitKey,
    VaultUnsafeFight,
    GuardPulse {
        hp_lost: i32,
    },
    WizardPulse {
        hp_lost: i32,
    },
    WizardRetreated {
        hp_lost: i32,
        changes: [Location; 2],
    },
    WardedDoor {
        at: TilePos,
        hp_lost: i32,
        shift: Option<[Location; 2]>,
    },
    WardedFlyer {
        at: TilePos,
        hp_lost: i32,
    },
    FlyerReturnNeeded,
    WizardRefused {
        hp_needed: i32,
    },
    ShieldTrapSprung,
    ShieldTrapNeedsKeys(u32),
    ShieldTrapUnsafeFight,
    ShieldTrapNeedsShield,
    VaultRefused {
        hp_needed: Option<i64>,
    },
    GauntletRefused {
        hp_needed: Option<i64>,
    },
    KnightApproach,
    AmbushMotion,
    KnightRefused {
        hp_needed: Option<i32>,
    },
    DemonFormation,
    FinaleRefused {
        hp_needed: Option<i32>,
    },
    FinaleRewardLimit,
    CombatRewardLimit,
    DemonRefused {
        hp_needed: Option<i64>,
    },
    VampireFormation,
    VampireRefused {
        hp_needed: Option<i32>,
    },
    ClockSolved,
    Bumped,
    Lava,
    CaptainProtected,
    CaptainRefused {
        hp_needed: Option<i64>,
    },
    DragonRewardLimit,
    ArchmageRewardLimit,
    SacredSwordLimit,
    SacredRoomLimit,
    KeyLimit,
    AwaitingThief,
    ThiefTravel,
    Fought {
        at: TilePos,
        outcome: CombatOutcome,
        opened_gate: Option<GateOpening>,
        dialogue: Option<StoryBeat>,
    },
    WardedPickup {
        at: TilePos,
        item: ItemKind,
        hp_lost: i32,
        shift: Option<[Location; 2]>,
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
    RevealedGiver {
        at: TilePos,
    },
    RevealedPassage {
        at: TilePos,
    },
    RevealedWall {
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
    step_with_melee(tower, stats, player, dir, rules, |_, _| {})
}

/// Only admitted, unmixed physical wins emit a transcript. A scripted aftermath
/// must be explicitly recognized after the rules commit the victory.
pub(super) fn step_with_melee(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    player: &mut Location,
    dir: Direction,
    rules: TurnRules,
    on_melee: impl FnOnce(StrikePlan, super::melee::Ending),
) -> ActionResult {
    if let Some(scene) = tower.tunnel {
        return scene
            .modal()
            .map_or(ActionResult::Bumped, ActionResult::Dialogue);
    }
    if let Some(phase) = tower.ambush {
        return phase
            .modal()
            .map_or(ActionResult::Bumped, ActionResult::Dialogue);
    }
    if let Some(cue) = tower.handbook_cue {
        return ActionResult::Dialogue(StoryBeat::Handbook(cue));
    }
    if let Some(cue) = tower.finale.modal() {
        return ActionResult::Dialogue(StoryBeat::Finale(cue));
    }
    if tower.finale.revealing() || tower.finale.complete() {
        return ActionResult::Bumped;
    }
    if *player == archmage::WARNING
        && tower.floor(25).get(player.at) == Some(&Tile::Story(StoryBeat::ArchmageWarning))
    {
        return ActionResult::Dialogue(StoryBeat::ArchmageWarning);
    }
    if let Some(cue) = tower.puppet_cue {
        return ActionResult::Dialogue(StoryBeat::Puppet(cue));
    }
    if let Some(beat) = tower.demon.modal() {
        return ActionResult::Dialogue(beat);
    }
    // Core turns cannot run ahead of the live Vampire modal, including queued inputs.
    match tower.vampire {
        vampire::Phase::Forming(_) => return ActionResult::VampireFormation,
        vampire::Phase::Intro => return ActionResult::Dialogue(StoryBeat::VampireIntro),
        vampire::Phase::Victory(cue) => {
            return ActionResult::Dialogue(StoryBeat::VampireVictory(cue));
        }
        _ => {}
    }
    if tower.knight_captain.active() {
        return tower
            .knight_captain
            .modal()
            .map_or(ActionResult::Bumped, ActionResult::Dialogue);
    }
    if let Some(phase) = tower.farewell {
        return phase
            .dialogue()
            .map_or(ActionResult::Bumped, ActionResult::Dialogue);
    }
    if let Some(active) = tower.gauntlet {
        return active
            .modal()
            .map_or(ActionResult::Bumped, ActionResult::Dialogue);
    }
    if let Some(scene) = tower.letter_thief {
        return scene
            .beat()
            .map_or(ActionResult::ThiefTravel, ActionResult::Dialogue);
    }
    if let Some(scene) = tower.upper_thief {
        return scene
            .beat()
            .map_or(ActionResult::ThiefTravel, ActionResult::Dialogue);
    }
    if let Some(scene) = tower.captain.thief_scene() {
        return scene.cue().map_or(ActionResult::ThiefTravel, |cue| {
            ActionResult::Dialogue(cue.beat())
        });
    }
    let to = player.at.step(dir);
    let site = Location {
        floor: player.floor,
        at: to,
    };
    if !to.in_bounds() {
        return ActionResult::Bumped;
    }

    if !f47_passage::permitted(tower, *player, site, rules)
        || (super::tower::master_key::inside(site)
            && !super::tower::master_key::contact(tower, *player, site, rules))
        || (north_room::protects(tower, site)
            && !north_room::may_step(tower, *player, stats, rules))
        || (f47_treasury::inside(site) && !f47_treasury::may_enter(tower, *player, site, rules))
        || (f48_chamber::inside(site)
            && !f48_chamber::may_touch(tower, *player, site, stats, rules))
    {
        return ActionResult::Bumped;
    }
    // Phasing treats a solid tile as open ground for this step only.
    let can_phase = rules.no_clip
        && !vampire::blocks_phasing(tower.vampire, *player, site)
        && !tower.blocks_story_phasing(*player, site);
    // F7 may put the hero on an adjacent wall. An unpaid booth is still
    // closed from *every* direction; phasing never earns a guard victory.
    if super::guard_cache::guard_behind_door(tower, site)
        || super::pickaxe_cache::sealed_prize(tower, site)
    {
        return ActionResult::Bumped;
    }
    // Both oversized enemies resolve through the same ordinary turn. The Dragon
    // cannot be contacted by phasing into its sealed northern room or side walls.
    let (target, tile) = if site != super::dragon::SEAL
        && super::dragon::owns(site)
        && let Some(enemy) = super::dragon::live(tower)
    {
        if !super::dragon::south_contact(*player, site) {
            return ActionResult::BlockedBy {
                blocker: Blocker::DragonBody,
            };
        }
        (super::dragon::CENTER, Some(Tile::Enemy(enemy)))
    } else if let Some(enemy) = octopus::contact(tower, site) {
        (octopus::CENTER, Some(Tile::Enemy(enemy)))
    } else {
        (
            site,
            tower
                .floor(site.floor)
                .get(to)
                .copied()
                .filter(|tile| !(can_phase && tile.can_phase_through())),
        )
    };
    use super::{
        down_flyer::{inner_east, northwest, southeast},
        wizard::{east_seal, west_attack, west_seal},
    };
    if (rules.no_clip || rules.invulnerable)
        && super::down_flyer::wing::affected(tower, site)
        && ((tile.is_some() && super::down_flyer::history::owns(site))
            || stats.shield != Some(super::Shield::SacredShield)
                && super::down_flyer::wing::would_shift(tower, site.at))
    {
        return ActionResult::Bumped;
    }
    if west_seal::staged_cell(site)
        && matches!(tile, Some(Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_)))
        && !west_seal::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if west_attack::target(site)
        && matches!(tile, Some(Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_)))
        && !west_attack::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if inner_east::target(site)
        && matches!(tile, Some(Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_)))
        && !inner_east::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if southeast::inside(site)
        && matches!(tile, Some(Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_)))
        && !southeast::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if northwest::inside(site)
        && matches!(tile, Some(Tile::Door(_) | Tile::Item(_)))
        && !northwest::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if (site == east_seal::YELLOW || east_seal::GUARDS.contains(&site))
        && matches!(tile, Some(Tile::Door(_) | Tile::Enemy(_)))
        && !east_seal::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    if super::east_wing::inside(site)
        && matches!(tile, Some(Tile::Door(_) | Tile::Enemy(_) | Tile::Item(_)))
        && !super::east_wing::may_touch(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    // The side wall, sword and guards cannot grant a real side-route receipt
    // from an assisted turn or an adjacent phased wall. Keep the old north rules.
    if site.floor == 33
        && knight_vault::side_used(tower)
        && (site == knight_vault::REAR
            || site == knight_vault::SWORD
            || site == knight_vault::TRIGGER
            || site == knight_vault::EXIT
            || knight_vault::GUARDS.iter().any(|(g, _)| *g == site))
        && (rules.no_clip || rules.invulnerable || tower.floor(33).get(player.at).is_some())
    {
        return ActionResult::Bumped;
    }
    if (site == f43_high::GATE && matches!(tile, Some(Tile::Door(_)))
        || f43_high::rail(site) && matches!(tile,Some(Tile::Enemy(e)) if e.id == high::ID))
        && !f43_high::backed(tower, *player, site, rules)
    {
        return ActionResult::Bumped;
    }
    // Ordinary ground remains walkable with dev controls; a dev turn cannot
    // produce a real High displacement, payment or victory.
    if (rules.no_clip || rules.invulnerable)
        && tile.is_none()
        && stats.shield != Some(super::Shield::SacredShield)
        && f43_high::shift(tower, site).is_some()
    {
        return ActionResult::Bumped;
    }
    let mut physical_win = None;
    let previous = *player;
    let result = match tile {
        None => {
            let pulse = match super::wizard::admit(tower, site, stats, 0, None) {
                Ok(pulse) => pulse,
                Err(refusal) => return refusal,
            };
            player.at = to;
            stats.health -= pulse;
            if pulse > 0
                && let Some(changes) = f43_high::flee(tower, site)
                    .or_else(|| north_room::flee(tower, site))
                    .or_else(|| f47_passage::flee(tower, site))
                    .or_else(|| f48_chamber::flee(tower, site))
                    .or_else(|| super::down_flyer::flee(tower, site))
            {
                ActionResult::WizardRetreated {
                    hp_lost: pulse,
                    changes,
                }
            } else if pulse > 0 {
                ActionResult::WizardPulse { hp_lost: pulse }
            } else {
                ActionResult::Moved { to }
            }
        }
        Some(Tile::Story(super::upper_thief::GREETING)) => {
            super::upper_thief::start(tower, *player, site)
        }
        Some(super::captain::thief::MARKER) => {
            if tower.captain.start_thief(site) {
                *player = site;
                ActionResult::ThiefTravel
            } else {
                ActionResult::Bumped
            }
        }
        Some(Tile::Story(StoryBeat::Captain(CaptainBeat::Muster))) => {
            tower
                .captain
                .enter_muster(site, tower.floor(site.floor), stats, player)
        }
        Some(Tile::Story(StoryBeat::Gauntlet(_))) if site == gauntlet::PLATE => {
            gauntlet::enter(tower, stats, player)
        }
        Some(Tile::Story(StoryBeat::Execution(_))) => super::farewell::enter(tower, player),
        Some(Tile::ShieldPlate) => shield_trap::enter(tower, stats, player),
        Some(Tile::KnightVaultTrigger) if site == knight_vault::SIDE => {
            knight_vault::enter_side(tower, stats, player, rules)
        }
        Some(Tile::KnightVaultTrigger) => knight_vault::enter(tower, stats, player),
        Some(Tile::Story(StoryBeat::KnightCharge)) if site == knight_captain::TRIGGER => {
            knight_captain::enter(tower, stats, player)
        }
        Some(Tile::Story(StoryBeat::VampireIntro)) => {
            if site != vampire::TRIGGER || tower.vampire != vampire::Phase::Unlocked {
                return ActionResult::LockedDoor {
                    color: DoorColor::Red,
                };
            }
            // A paid door stays open. A hero may have gone back and lost HP since paying.
            if let Some(refusal) = vampire_refusal(tower, stats) {
                return refusal;
            }
            player.at = to;
            tower.vampire = vampire::Phase::Forming(std::time::Duration::ZERO);
            ActionResult::VampireFormation
        }
        Some(Tile::Blocker(Blocker::DormantPortal)) if site == super::finale::PORTAL => {
            super::finale::enter(tower, stats, player)
        }
        Some(Tile::Story(StoryBeat::Finale(_))) if site == super::finale::ACTOR => {
            super::finale::speak(tower, *player)
        }
        Some(Tile::Story(StoryBeat::Puppet(_))) => super::puppet::enter(tower, *player, stats),
        Some(Tile::Story(StoryBeat::ArchmageWarning))
            if *player != archmage::DOOR || !archmage::ready(tower, archmage::Phase::Paid) =>
        {
            return ActionResult::Bumped;
        }
        Some(Tile::Story(StoryBeat::MysteriousTrade))
            if !super::mysterious_merchant::can_touch(tower, *player, site, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::ClayJarOffer))
            if !super::jar::CLAY.can_touch(tower, *player, site, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::WaterJarOffer))
            if !super::jar::WATER.can_touch(tower, *player, site, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::GoldenJarOffer))
            if !super::jar::GOLDEN.can_touch(tower, *player, site, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::NotepadClue(elder)))
            if site != elder.site() || !elder.can_speak(tower, *player, stats, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::Handbook(_))) => super::handbook::speak(tower, *player, rules),
        Some(Tile::Story(super::letter_thief::GREETING)) => {
            super::letter_thief::start(tower, *player, site)
        }
        Some(Tile::Story(beat @ (StoryBeat::CaptiveGold | StoryBeat::CaptiveBoon)))
            if !super::captives::can_speak(tower, *player, site) =>
        {
            ActionResult::BlockedBy {
                blocker: if beat == StoryBeat::CaptiveGold {
                    Blocker::OldMan
                } else {
                    Blocker::Merchant
                },
            }
        }
        Some(Tile::Story(StoryBeat::HolyWaterGift))
            if site != super::holy_water::SITE || !super::holy_water::at_berth(tower, *player) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(
            StoryBeat::EarlyBlueKeyOffer
            | StoryBeat::EarlyBlueKeyTip
            | StoryBeat::EarlyYellowKeyOffer
            | StoryBeat::EarlyYellowKeyTip,
        )) if !tower.can_shop_early(site, *player, rules) => ActionResult::Bumped,
        Some(Tile::Story(StoryBeat::EarthquakeOffer | StoryBeat::EarthquakeTip))
            if !super::earthquake::can_shop(tower, *player, rules) =>
        {
            ActionResult::Bumped
        }
        Some(Tile::Story(
            StoryBeat::YellowKeyOffer
            | StoryBeat::YellowKeyTip
            | StoryBeat::HealingOffer
            | StoryBeat::HealingTip,
        )) if tower.floor(player.floor).get(player.at).is_some() => {
            // Phasing into the masonry below the counter is not a shopping stance.
            ActionResult::Bumped
        }
        Some(Tile::Story(StoryBeat::Ambush)) if site == tower.prison.ambush => {
            *player = site;
            tower.ambush = Some(super::ambush::Phase::Devil(std::time::Duration::ZERO));
            ActionResult::AmbushMotion
        }
        Some(Tile::Story(StoryBeat::Tunnel | StoryBeat::Farewell)) => {
            super::tunnel::start(tower, *player, site)
        }
        Some(Tile::Story(beat)) => {
            if beat.enters_tile() {
                player.at = to;
            }
            ActionResult::Dialogue(beat)
        }
        Some(Tile::Wall | Tile::LetterWall(LetterWall::Revealed)) => ActionResult::Bumped,
        Some(Tile::LetterWall(LetterWall::Hidden)) => {
            tower.set(site, Tile::LetterWall(LetterWall::Revealed));
            ActionResult::RevealedWall { at: to }
        }
        Some(Tile::Lava) => ActionResult::Lava,
        Some(Tile::ConcealedEnemy(_) | Tile::SecretDoor) if site == super::down_flyer::EAST => {
            if super::down_flyer::reveal(tower, *player, rules) {
                ActionResult::RevealedPassage { at: to }
            } else {
                ActionResult::Bumped
            }
        }
        Some(Tile::ConcealedEnemy(_)) => ActionResult::Bumped,
        Some(Tile::SecretDoor) => {
            tower.clear(site);
            ActionResult::RevealedPassage { at: to }
        }
        Some(Tile::ConcealedItem(item)) => {
            tower.set(site, Tile::Item(item));
            ActionResult::RevealedPassage { at: to }
        }
        Some(Tile::Door(color)) => {
            if (site == f43_link::LINK && !f43_link::may_pay(tower, *player, rules))
                || !super::tower::f46_passage::permits_payment(tower, *player, site, rules)
            {
                return ActionResult::Bumped;
            }
            if (site == super::clock::BLUE || super::clock::owns(site))
                && !super::clock::may_touch(tower, *player, site, rules)
            {
                return ActionResult::Bumped;
            }
            if site == super::wizard::SYMMETRY_GATE
                && !super::notepad::can_touch(tower, *player, site, rules)
            {
                return ActionResult::Bumped;
            }
            let flyer_door = super::down_flyer::door(site)
                || super::down_flyer::wing::CONNECTORS.contains(&site)
                || site == northwest::GATE && super::down_flyer::wing::active(tower);
            let rooted_f41_door = flyer_door || super::magic_guard::outer_cache(site);
            if rooted_f41_door && !super::down_flyer::may_touch(tower, *player, rules) {
                return ActionResult::Bumped;
            }
            if !super::puppet::may_pay(tower, *player, site) {
                return ActionResult::Bumped;
            }
            if site == archmage::DOOR && (player.at != [5, 0].into() || tower.archmage.is_some()) {
                return ActionResult::Bumped;
            }
            if site == gauntlet::DOOR
                && stats.red_keys > 0
                && let Some(r) = gauntlet::refusal(tower, stats)
            {
                return r;
            }
            if site == vampire::DOOR
                && stats.red_keys > 0
                && let Some(refusal) = vampire_refusal(tower, stats)
            {
                return refusal;
            }
            let payment = plan_door_payment(tower, *player, site, stats, rooted_f41_door);
            let key = match color {
                DoorColor::Yellow => &mut stats.yellow_keys,
                DoorColor::Blue => &mut stats.blue_keys,
                DoorColor::Red => &mut stats.red_keys,
            };
            if *key > 0 {
                let (landing, pulse) = match payment {
                    Ok(plan) => plan,
                    Err(refusal) => return refusal,
                };
                *key -= 1;
                if site == archmage::DOOR {
                    archmage::pay(tower);
                }
                if site == vampire::DOOR {
                    vampire::unlock(tower);
                } else {
                    tower.clear(site);
                }
                player.at = landing;
                if matches!(site.floor, 41 | 47) && pulse > 0 {
                    stats.health -= pulse;
                    let shift = f47_passage::flee(tower, site)
                        .or_else(|| super::down_flyer::flee(tower, site));
                    ActionResult::WardedDoor {
                        at: to,
                        hp_lost: pulse,
                        shift,
                    }
                } else if super::clock::record_payment(tower, site) {
                    ActionResult::ClockSolved
                } else {
                    ActionResult::OpenedDoor { at: to, color }
                }
            } else {
                ActionResult::LockedDoor { color }
            }
        }
        Some(Tile::Stairs(_)) if tower.captain.awaiting_outro(site) => ActionResult::AwaitingThief,
        Some(Tile::Stairs(stair)) => match tower.landing(site) {
            Some(to) => {
                if site == f47_passage::FOOT
                    && (f47_passage::return_pad(tower).is_none()
                        || (f47_passage::return_pad(tower) == Some(f47_passage::ALT)
                            && *player != f47_passage::ALT))
                {
                    return ActionResult::Bumped;
                }
                if to.floor == 47 && site.floor == 48 {
                    if let Err(reason) = f47_passage::admit(tower, to, stats, 0, None, false) {
                        return reason;
                    }
                } else if site.floor == super::wizard::EAST_ENTRY
                    || to.floor == super::wizard::EAST_ENTRY
                    || super::tower::f46_passage::affected_return(tower, to, None).is_some()
                {
                    // These landings have no incoming spell. Check the real
                    // destination against the whole walk home before moving.
                    match super::wizard::admit(tower, to, stats, 0, None) {
                        Ok(pulse) => stats.health -= pulse,
                        Err(refusal) => return refusal,
                    }
                }
                super::scepter::record_stair(tower, *player, to, rules);
                super::late_thief::arrive(tower, to);
                *player = to;
                super::portal_corridor::arrive(tower, player);
                ActionResult::ChangedFloor { to: *player }
            }
            None => ActionResult::UnlinkedStair { stair },
        },
        Some(Tile::Blocker(Blocker::ConcealedHolyWater))
            if site == super::holy_water::SITE && super::holy_water::at_berth(tower, *player) =>
        {
            tower.set(site, Tile::Story(StoryBeat::HolyWaterGift));
            ActionResult::RevealedGiver { at: to }
        }
        Some(Tile::Blocker(Blocker::SorcererTrigger)) if site == super::demon::TRIGGER => {
            super::demon::enter(tower, stats, player)
        }
        Some(Tile::Blocker(blocker)) => ActionResult::BlockedBy { blocker },
        Some(Tile::Item(kind)) => {
            if site == knight_vault::SWORD
                && knight_vault::side_used(tower)
                && let ItemKind::Weapon {
                    kind: weapon,
                    attack_bonus,
                } = kind
                && stats.weapon != Some(weapon)
                && stats.attack > super::stats::MAX_SAVED_STAT - attack_bonus
            {
                return ActionResult::SacredSwordLimit;
            }
            if site == super::freeze::SWORD {
                if !super::freeze::can_use(tower, stats, *player) {
                    return ActionResult::Bumped;
                }
                if stats.attack > super::stats::MAX_SAVED_STAT - super::freeze::BONUS {
                    return ActionResult::SacredSwordLimit;
                }
            }
            // A potion can make its own arrival survivable; a gem cannot.
            // Check the prospective result, then take the pickup exactly once.
            if site.floor == 25
                && kind == ItemKind::RedKey
                && stats.red_keys >= super::stats::MAX_SAVED_STAT as u32
            {
                return ActionResult::ArchmageRewardLimit;
            }
            let outer_potion = site == super::magic_guard::OUTER_POTION;
            let northeast_potion = site == super::down_flyer::NORTHEAST_POTION;
            if northeast_potion && !super::down_flyer::may_take_potion(tower, *player, rules) {
                return ActionResult::Bumped;
            }
            if outer_potion && !super::down_flyer::may_touch(tower, *player, rules) {
                return ActionResult::Bumped;
            }
            let wing_key = kind == ItemKind::BlueKey && super::down_flyer::KEYS.contains(&site);
            if wing_key && !super::down_flyer::may_take_key(tower, *player, site, rules) {
                return ActionResult::Bumped;
            }
            if wing_key
                || [f47_treasury::BLUE_KEY, f47_treasury::YELLOW_KEY].contains(&site)
                || inner_east::KEYS.contains(&site)
                || super::east_wing::inside(site)
                || f43_link::open(tower, site)
            {
                let held = match kind {
                    ItemKind::YellowKey => stats.yellow_keys,
                    ItemKind::BlueKey => stats.blue_keys,
                    _ => 0,
                };
                if held >= super::stats::MAX_SAVED_STAT as u32 {
                    return ActionResult::KeyLimit;
                }
            }
            let mut after = *stats;
            apply_item(&mut after, kind);
            // This isolated cache must be escapable without borrowing its own potion.
            let retreat_stats = if site == f48_chamber::POTION
                || outer_potion
                || northeast_potion
                || [
                    northwest::POTION,
                    southeast::POTION,
                    inner_east::POTION,
                    north_room::POTION,
                ]
                .contains(&site)
            {
                &*stats
            } else {
                &after
            };
            let hit = match super::wizard::admit(tower, site, retreat_stats, 0, Some(to)) {
                Ok(hit) => hit,
                Err(refusal) => return refusal,
            };
            after.health -= hit;
            if (site == f48_chamber::POTION
                || f43_link::open(tower, site)
                || [
                    super::wizard::SOUTHEAST_POTION,
                    super::wizard::WARD_POTION,
                    super::wizard::LOWER_WEST_POTION,
                    super::magic_guard::OUTER_POTION,
                    super::down_flyer::NORTHEAST_POTION,
                    northwest::POTION,
                    southeast::POTION,
                    inner_east::POTION,
                    north_room::POTION,
                ]
                .contains(&site))
                && after.health > super::stats::MAX_SAVED_STAT
            {
                return ActionResult::SacredRoomLimit;
            }
            if ([north_room::GEM, f47_treasury::ATTACK].contains(&site)
                || west_attack::GEMS.contains(&site))
                && after.attack > super::stats::MAX_SAVED_STAT
            {
                return ActionResult::SacredRoomLimit;
            }
            if (f43_link::open(tower, site)
                || site == inner_east::GEM
                || site == f47_treasury::DEFENSE
                || super::wizard::west_defense_gem(site)
                || site == super::wizard::LOWER_WEST_GEM)
                && after.defense > super::stats::MAX_SAVED_STAT
            {
                return ActionResult::SacredRoomLimit;
            }
            if super::dragon::owns(site) && after.health > super::stats::MAX_SAVED_STAT {
                return ActionResult::DragonRewardLimit;
            }
            if site.floor == 25
                && let Some(i) = archmage::PRIZES.iter().position(|s| *s == site)
                && (kind != ItemKind::RedKey || !archmage::collect(tower, i))
            {
                return ActionResult::Bumped;
            }
            if site.floor == super::flyer::FLOOR
                && (after.health > super::stats::MAX_SAVED_STAT
                    || after.defense > super::stats::MAX_SAVED_STAT)
            {
                return ActionResult::SacredRoomLimit;
            }
            if kind == ItemKind::LuckyCoin
                && (site != super::lucky_coin::ITEM
                    || stats.has_lucky_coin
                    || !super::lucky_coin::may_collect(tower, *player, rules))
            {
                return ActionResult::Bumped;
            }
            if kind == ItemKind::Notepad
                && (site != super::notepad::ITEM
                    || !super::notepad::can_touch(tower, *player, site, rules))
            {
                return ActionResult::Bumped;
            }
            if kind == ItemKind::PharaohScepter
                && (site != super::scepter::ITEM
                    || !super::scepter::may_collect(tower, *player, rules))
            {
                return ActionResult::Bumped;
            }
            if kind == ItemKind::Mirror && !super::clock::collect(tower, *player, site, rules) {
                return ActionResult::Bumped;
            }
            if kind == ItemKind::DownFlyer {
                if after.health < super::down_flyer::pickup_min(tower, &after) {
                    return ActionResult::WizardRefused { hp_needed: 1 };
                }
                if site != super::down_flyer::DROP
                    || !super::down_flyer::collect(tower, *player, rules)
                {
                    return ActionResult::Bumped;
                }
            }
            if kind == ItemKind::UpFlyer {
                if site != super::flyer::ITEM || tower.flyer.is_some() {
                    return ActionResult::Bumped;
                }
                tower.flyer = Some(super::flyer::Flyer::Held);
            }
            super::earthquake::record_pickup(tower, site);
            *stats = after;
            tower.clear(site);
            player.at = to;
            if hit > 0
                && (site.floor == 47
                    || site == f48_chamber::POTION
                    || super::down_flyer::wing::affected(tower, site))
            {
                ActionResult::WardedPickup {
                    at: to,
                    item: kind,
                    hp_lost: hit,
                    shift: f47_passage::flee(tower, site)
                        .or_else(|| f48_chamber::flee(tower, site))
                        .or_else(|| super::down_flyer::flee(tower, site)),
                }
            } else {
                ActionResult::PickedUp { at: to, item: kind }
            }
        }
        Some(Tile::Enemy(enemy)) => {
            if f43_knights::KNIGHTS.contains(&site)
                && !f43_knights::may_fight(tower, *player, site, rules)
            {
                return ActionResult::Bumped;
            }
            let flyer_high = enemy.id == 27 && super::down_flyer::fights(tower, target);
            if (flyer_high || site.floor == 41 && site.at == [8, 6].into())
                && !super::down_flyer::may_touch(tower, *player, rules)
            {
                return ActionResult::Bumped;
            }
            if target == super::finale::ACTOR
                && (enemy != tower.finale.boss || !super::finale::may_fight(tower, *player))
            {
                return ActionResult::Bumped;
            }
            if target == archmage::BOSS
                && (enemy.id != archmage::ID
                    || !archmage::ready(tower, archmage::Phase::Warned)
                    || tower.floor(25).get(archmage::WARNING.at).is_some()
                    || tower.floor(25).get(player.at).is_some())
            {
                return ActionResult::Bumped;
            }
            if let Some(stop) = super::demon::refusal(tower, stats, site) {
                return stop;
            }
            if gauntlet::ROSTER.contains(&(site, enemy.id)) {
                return ActionResult::Bumped;
            }
            match tower.captain.contact(site, enemy.id) {
                Some(CaptainContact::Protected) => return ActionResult::CaptainProtected,
                Some(CaptainContact::Challenge) => {
                    return ActionResult::Dialogue(StoryBeat::Captain(CaptainBeat::Challenge));
                }
                Some(CaptainContact::Fight) | None => {}
            }
            // Developer invulnerability must not earn these bosses' real prizes.
            let combat_rules = if super::flyer::GUARDS.contains(&target)
                || target == super::dragon::CENTER
                || target == archmage::BOSS
                || target == super::finale::ACTOR
            {
                TurnRules::STANDARD
            } else {
                rules
            };
            let (mut outcome, strikes) = resolve_with_strikes(stats, &enemy, combat_rules);
            let (opened_gate, dialogue) = if let CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } = outcome
            {
                if stats.gold > super::stats::MAX_SAVED_STAT - gold_gained {
                    if flyer_high
                        || super::flyer::GUARDS.contains(&target)
                        || site.floor == 41 && site.at == [8, 6].into()
                    {
                        return ActionResult::SacredRoomLimit;
                    }
                    if target == super::finale::ACTOR {
                        return ActionResult::FinaleRewardLimit;
                    }
                    if target == archmage::BOSS {
                        return ActionResult::ArchmageRewardLimit;
                    }
                    if target == super::dragon::CENTER {
                        return ActionResult::DragonRewardLimit;
                    }
                    if stats.has_lucky_coin
                        || (f43_high::rail(target) && enemy.id == high::ID)
                        || f43_knights::KNIGHTS.contains(&target)
                        || super::tower::master_key::inside(target)
                        || target.floor == 47
                        || f48_chamber::inside(target)
                        || west_attack::KNIGHTS.contains(&target)
                        || west_seal::GUARDS.contains(&target)
                        || (flyer_high || super::down_flyer::wing::affected(tower, target))
                        || target == inner_east::SLIME
                        || southeast::BATS.contains(&target)
                        || f43_link::open(tower, target)
                        || super::east_wing::inside(target)
                        || north_room::protects(tower, target)
                        || target == super::wizard::WARD_HIGH
                        || east_seal::GUARDS.contains(&target)
                        || target == super::wizard::LOWER_WEST_KNIGHT
                    {
                        return ActionResult::CombatRewardLimit;
                    }
                }
                if knight_vault::GUARDS.contains(&(target, enemy.id))
                    && knight_vault::side_used(tower)
                {
                    if stats.gold > super::stats::MAX_SAVED_STAT - gold_gained {
                        return ActionResult::CombatRewardLimit;
                    }
                    let after = PlayerStats {
                        health: stats.health - hp_lost,
                        gold: stats.gold + gold_gained,
                        ..*stats
                    };
                    if let Err(reason) = knight_vault::side_escape(tower, &after, Some(target)) {
                        return match reason {
                            ActionResult::VaultRefused { .. } => ActionResult::VaultUnsafeFight,
                            other => other,
                        };
                    }
                }
                if shield_trap::needs_shield_first(tower, *player, site, stats, hp_lost) {
                    return ActionResult::ShieldTrapNeedsShield;
                }
                if flyer_high && tower.down_flyer.is_some() && !super::down_flyer::crossing(tower) {
                    return ActionResult::FlyerReturnNeeded;
                }
                let pulse = match super::wizard::admit(tower, site, stats, hp_lost, Some(to)) {
                    Ok(pulse) => pulse,
                    Err(refusal) => return refusal,
                };
                let hp_lost = hp_lost + pulse;
                if flyer_high
                    && tower.down_flyer.is_some()
                    && !super::down_flyer::can_split(tower, *player, stats, hp_lost, target)
                {
                    return ActionResult::FlyerReturnNeeded;
                }
                outcome = CombatOutcome::PlayerWins {
                    gold_gained,
                    hp_lost,
                };
                // The ward belongs to the landing, not another melee strike.
                if (pulse == 0 || target.floor == 47)
                    && !rules.invulnerable
                    && !rules.no_clip
                    && (target != octopus::CENTER || enemy.id == octopus::ID)
                    && (target != super::dragon::CENTER || enemy.id == super::dragon::ID)
                    && !super::flyer::GUARDS.contains(&target)
                {
                    // Capture the active court role before defeat can change its phase.
                    physical_win = strikes
                        .map(|plan| (plan, super::demon::is_ring_guard(tower, target, enemy.id)));
                }
                stats.health -= hp_lost;
                stats.gold += gold_gained;
                player.at = to;
                let (gate, dialogue) = tower.defeat_enemy(target, enemy.id);
                let motion = if pulse > 0 && target.floor == 47 {
                    f47_passage::flee(tower, target).map(GateOpening::Retreat)
                } else if pulse > 0
                    && !flyer_high
                    && super::down_flyer::wing::affected(tower, target)
                {
                    super::down_flyer::flee(tower, target).map(GateOpening::Retreat)
                } else {
                    None
                };
                (gate.or(motion), dialogue)
            } else {
                (None, None)
            };
            ActionResult::Fought {
                // Oversized enemies own one center sprite; their perimeter never pays extra.
                at: target.at,
                outcome,
                opened_gate,
                dialogue,
            }
        }
    };
    if *player != previous
        && let Some(hp_lost) = super::magic_guard::on_arrival(tower, *player, stats)
    {
        if let ActionResult::PickedUp {
            at,
            item: ItemKind::DownFlyer,
        } = result
        {
            return ActionResult::WardedFlyer { at, hp_lost };
        }
        return ActionResult::GuardPulse { hp_lost };
    }
    if let (Some((plan, ring_guard)), ActionResult::Fought { dialogue, .. }) =
        (physical_win, &result)
    {
        use super::melee::Ending;
        match (target, dialogue) {
            (super::finale::ACTOR, Some(StoryBeat::Finale(super::finale::CREDITS))) => {
                on_melee(plan, Ending::FinalCredits);
            }
            (_, Some(StoryBeat::Captain(CaptainBeat::Victory))) => {
                on_melee(plan, Ending::CaptainVictory);
            }
            // Only victory over the court's actual King (ID 33) returns this cue.
            (super::demon::BOSS, Some(StoryBeat::Demon(super::DemonCue::Laugh))) => {
                on_melee(plan, Ending::DemonLaugh);
            }
            (_, Some(StoryBeat::Demon(super::DemonCue::Weakness))) if ring_guard => {
                on_melee(plan, Ending::DemonWeakness);
            }
            // Only the true, active ID16 Vampire can return its first victory cue.
            (vampire::BOSS, Some(StoryBeat::VampireVictory(vampire::VictoryCue::Disbelief))) => {
                on_melee(plan, Ending::VampireDisbelief);
            }
            (site, None)
                if site != vampire::BOSS
                    && site != super::finale::ACTOR
                    && (ring_guard || !super::demon::owns(site)) =>
            {
                on_melee(plan, Ending::Field);
            }
            _ => {}
        }
    }
    result
}

fn apply_item(stats: &mut PlayerStats, kind: ItemKind) {
    match kind {
        ItemKind::LuckyCoin => stats.has_lucky_coin = true,
        ItemKind::FreezeCharm => stats.has_freeze_charm = true,
        ItemKind::DragonDagger => stats.has_dragon_dagger = true,
        ItemKind::Cross => stats.has_cross = true,
        ItemKind::Pickaxe => stats.has_pickaxe = true,
        ItemKind::Bomb => stats.has_bomb = true,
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
        ItemKind::Notepad
        | ItemKind::MasterKey
        | ItemKind::Mirror
        | ItemKind::UpFlyer
        | ItemKind::DownFlyer
        | ItemKind::PharaohScepter => {}
    }
}

/// Validate the prospective paid board before debiting a key. The landing
/// can differ from the door itself; only Down Flyer doors apply a pulse on payment.
fn plan_door_payment(
    tower: &Tower,
    from: Location,
    site: Location,
    stats: &PlayerStats,
    rooted_f41_door: bool,
) -> Result<(TilePos, i32), ActionResult> {
    use super::{
        down_flyer::{inner_east, northwest, southeast},
        wizard::{east_seal, west_attack},
    };
    if site.floor == 47 {
        let (landing, arrival) = f47_treasury::payment_berth(from, site).unwrap_or((site, true));
        return f47_passage::admit(tower, landing, stats, 0, Some(site.at), arrival)
            .map(|hit| (landing.at, hit));
    }
    if let Some(plan) = f48_chamber::plan_door_payment(tower, from, site, stats) {
        return plan.map(|landing| (landing.at, 0));
    }

    let guarded = f43_high::guarded(tower, site)
        || site == f43_link::LINK
        || f43_link::open(tower, site)
        || rooted_f41_door
        || super::down_flyer::wing::affected(tower, site)
        || site == inner_east::GATE
        || southeast::GATES.contains(&site)
        || site == northwest::GATE
        || north_room::mouth(site)
        || super::tower::f46_passage::affects(tower, site, Some(site.at))
        || site == super::tower::master_key::BLUE
        || [
            super::flyer::YELLOW,
            super::flyer::RED,
            high::GATE,
            super::wizard::SOUTHEAST_GATE,
            east_seal::YELLOW,
            super::wizard::WEST_DEFENSE_GATE,
            west_attack::GATE,
            super::wizard::SYMMETRY_GATE,
            super::wizard::NW_YELLOW,
            super::wizard::NW_BLUE,
            super::wizard::POTION_GATE,
            super::wizard::NORTH_SHORTCUT,
            super::wizard::WEST_YELLOW,
            super::wizard::LOWER_WEST_GATE,
            super::wizard::RED_GATE,
        ]
        .contains(&site)
        || (site.floor == super::wizard::ANTECHAMBER && super::wizard::health_gate(site.at));
    let pulse = if !guarded {
        0
    } else if site == f43_high::GATE {
        // Project release from the current berth, without casting or shifting.
        let immune = stats.shield == Some(super::Shield::SacredShield);
        let cost = f43_link::return_cost(tower, from.at, Some(site.at), None, immune)
            .ok_or(ActionResult::Bumped)?;
        if stats.health <= cost {
            return Err(ActionResult::WizardRefused {
                hp_needed: 1 + cost - stats.health,
            });
        }
        0
    } else {
        super::wizard::admit(tower, site, stats, 0, Some(site.at))?
    };
    let landing = if north_room::mouth(site)
        || [super::wizard::WEST_YELLOW, f43_high::GATE].contains(&site)
    {
        from.at
    } else {
        site.at
    };
    Ok((landing, pulse))
}

fn vampire_refusal(tower: &Tower, stats: &PlayerStats) -> Option<ActionResult> {
    let hp_needed = match vampire::preview(tower, stats) {
        CombatOutcome::PlayerWins { .. } => return None,
        CombatOutcome::Impossible => None,
        CombatOutcome::PlayerDies { hp_needed } => Some(hp_needed),
    };
    Some(ActionResult::VampireRefused { hp_needed })
}
