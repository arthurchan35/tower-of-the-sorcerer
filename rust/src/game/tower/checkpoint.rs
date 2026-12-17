//! A checkpoint describes changes to the bundled game, not a second map format.
//! Static links, scenery, enemy stats, and chapter layout always come from the
//! matching content revision. Nothing touched by staging belongs to the live run.
use std::collections::BTreeMap;

mod prison;

use anyhow::Context;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::*;
use crate::game::stats::MAX_SAVED_STAT;
use crate::game::story::{
    EARLY_YELLOWS, HEALING_MERCHANT, LATE_BLUE_KEYS, LATE_BLUE_MERCHANT, YELLOW_KEY_MERCHANT,
    YELLOW_KEYS,
};
use crate::game::{
    Direction, GRID_SIZE, LetterWall, PlayerStats, Shield, Weapon, captain::StablePhase,
};
use crate::game::{
    archmage, captives, clock, demon, down_flyer, dragon, earthquake, flyer, freeze, holy_water,
    late_thief, lucky_coin, portal_corridor, puppet, scepter,
    wizard::{high, north_room},
};

const SCHEMA: u32 = 1;
// Same wire schema; the previous board had an inert F11 guard door and shield.
const PRE_SHIELD: &str = "tower-f01-f11-v1";
const SHIELD: &str = "tower-f01-f12-v1";
const THIEF: &str = "tower-f01-f15-v1";
const SWORD: &str = "tower-f01-f17-v1";
const SUPPLIES: &str = "tower-f01-f18-v1";
const FOOTHOLD: &str = "tower-f01-f20-v1";
const CROSS: &str = "tower-f01-f20-v2";
const MARKET: &str = "tower-f01-f20-v3";
const VAMPIRE: &str = "tower-f01-f21-v1";
const LETTERS: &str = "tower-f01-f24-v1";
const ORACLE: &str = "tower-f01-f27-v1";
const SLIMES: &str = "tower-f01-f30-v1";
const KNIGHT_CAPTAIN: &str = "tower-f01-f32-v1";
const KNIGHT_VAULT: &str = "tower-f01-f33-v1";
const GUARD_CACHE: &str = "tower-f01-f34-v1";
const LATE_RESCUE: &str = "tower-f01-f35-v1";
const MOVEMENT_ROUTES: &str = "tower-f01-f36-v1";
const KEY_BUNDLE: &str = "tower-f01-f36-v2";
const QUAKE_TREASURY: &str = "tower-f01-f37-v1";
const SHIELD_TRAP: &str = "tower-f01-f38-v1";
const CLOCK_CORRIDORS: &str = "tower-f01-f39-v1";
const RED_MERCHANT: &str = "tower-f01-f39-v2";
const GAUNTLET: &str = "tower-f01-f40-v1";
const MAGIC_GUARD: &str = "tower-f01-f41-v1";
const FAREWELL: &str = "tower-f01-f42-v1";
const WEST_AISLE: &str = "tower-f01-f43-v1";
const WIZARD_CHAMBER: &str = "tower-f01-f45-v1";
const LATE_BLUE_TRADE: &str = "tower-f01-f45-v2";
const EAST_AISLE: &str = "tower-f01-f46-v1";
const WEST_SUPPLIES: &str = "tower-f01-f46-v2";
const SOUTH_PASSAGE: &str = "tower-f01-f47-v1";
const OCTOPUS: &str = "tower-f01-f47-v2";
const PICKAXE_CACHE: &str = "tower-f01-f47-v3";
const EAST_APPROACH: &str = "tower-f01-f47-v4";
const HIGH_WIZARD: &str = "tower-f01-f47-v5";
const NORTHWEST: &str = "tower-f01-f47-v6";
const EAST_ENTRY: &str = "tower-f01-f48-v1";
const CENTRAL_GUARDS: &str = "tower-f01-f48-v2";
const WEST_POCKET: &str = "tower-f01-f48-v3";
const STAIR_APPROACH: &str = "tower-f01-f48-v4";
const NORTH_SHORTCUT: &str = "tower-f01-f48-v5";
const NORTHEAST_CACHE: &str = "tower-f01-f48-v6";
const RED_ENTRY: &str = "tower-f01-f49-v1";
const LOWER_GATE: &str = "tower-f01-f49-v2";
const JADE: &str = "tower-f01-f49-v3";
const NORTH_RED: &str = "tower-f01-f49-v4";
const WEST_BAT: &str = "tower-f01-f49-v5";
const HOLY_WATER: &str = "tower-f01-f49-v6";
const YELLOW_TRADE: &str = "tower-f01-f49-v7";
const HEALING_TRADE: &str = "tower-f01-f49-v8";
const JADE_SHIELD: &str = "tower-f01-f49-v9";
const BOTTOM_CACHE: &str = "tower-f01-f49-v10";
const UPPER_GATE: &str = "tower-f01-f49-v11";
const EAST_RIM: &str = "tower-f01-f49-v12";
const SOUTH_CACHE: &str = "tower-f01-f49-v13";
const CENTER_CACHE: &str = "tower-f01-f49-v14";
const DEMON: &str = "tower-f01-f49-v15";
const CAPTIVES: &str = "tower-f01-f49-v16";
const DRAGON: &str = "tower-f01-f49-v17";
const SACRED: &str = "tower-f01-f49-v18";
const ARCHMAGE: &str = "tower-f01-f49-v19";
const PUPPET: &str = "tower-f01-f49-v20";
const CORRIDOR: &str = "tower-f01-f49-v21";
const FINALE: &str = "tower-f01-f50-v1";
const EARTHQUAKE: &str = "tower-f01-f50-v2";
const UP_FLYER: &str = "tower-f01-f50-v3";
const CLOCK: &str = "tower-f01-f50-v4";
const SCEPTER: &str = "tower-f01-f50-v5";
const DOWN_FLYER: &str = "tower-f01-f50-v6";
const LUCKY_COIN: &str = "tower-f01-f50-v7";
const EARLY_YELLOW_SHOP: &str = "tower-f01-f50-v8";
const EARLY_BLUE_SHOP: &str = "tower-f01-f50-v9";
const HANDBOOK: &str = "tower-f01-f50-v10";
const F5_NOTEPAD: &str = "tower-f01-f50-v11";
const F4_ELDER: &str = "tower-f01-f50-v12";
const F6_MERCHANT_NOTE: &str = "tower-f01-f50-v13";
const F7_MERCHANT_NOTE: &str = "tower-f01-f50-v14";
const F16_WEST_ELDER: &str = "tower-f01-f50-v15";
const F42_EAST: &str = "tower-f01-f50-v16";
const F33_SIDE_VAULT: &str = "tower-f01-f50-v17";
const F46_GOLDEN_JAR: &str = "tower-f01-f50-v18";
const F33_ELDER: &str = "tower-f01-f50-v19";
const F45_ELDER: &str = "tower-f01-f50-v20";
const F46_SYMMETRY_ELDER: &str = "tower-f01-f50-v21";
const F41_WEST_BLUE: &str = "tower-f01-f50-v22";
const F41_EAST_BLUE: &str = "tower-f01-f50-v23";
const F43_SOUTH_BLUE: &str = "tower-f01-f50-v24";
const F45_SOUTHEAST_POTION: &str = "tower-f01-f50-v25";
const F46_WARD_ALCOVE: &str = "tower-f01-f50-v26";
const F45_WEST_DEFENSE: &str = "tower-f01-f50-v27";
const F48_LOWER_WEST: &str = "tower-f01-f50-v28";
const F41_OUTER_CACHE: &str = "tower-f01-f50-v29";
const F45_EAST_SEAL: &str = "tower-f01-f50-v30";
const F43_CENTER_LINK: &str = "tower-f01-f50-v31";
const F41_NORTHEAST_POTION: &str = "tower-f01-f50-v32";
const F41_NORTHWEST_CACHE: &str = "tower-f01-f50-v33";
const F46_NORTHWEST_ROOM: &str = "tower-f01-f50-v34";
const F41_LOWER_BAT: &str = "tower-f01-f50-v35";
const F41_UPPER_BAT: &str = "tower-f01-f50-v36";
const F41_INNER_EAST: &str = "tower-f01-f50-v37";
const F45_UPPER_BLUE: &str = "tower-f01-f50-v38";
const F45_KNIGHT_CROSSOVER: &str = "tower-f01-f50-v39";
const F45_WEST_SEAL: &str = "tower-f01-f50-v40";
const F43_NORTH_KNIGHTS: &str = "tower-f01-f50-v41";
const F43_WEST_HIGH: &str = "tower-f01-f50-v42";
const F47_TREASURY: &str = "tower-f01-f50-v43";
const WEST_SHELVES: &str = "tower-f01-f50-v44";
const F47_CROSSOVER: &str = "tower-f01-f50-v45";
const F48_CHAMBER: &str = "tower-f01-f50-v46";
const CORRIDOR_BATS: &str = "tower-f01-f50-v47";
const MASTER_KEY: &str = "tower-f01-f50-v48";
const WARD_PASSAGE: &str = "tower-f01-f50-v49";
const NORTHWEST_ENTRY: &str = "tower-f01-f50-v50";
const WINGS: &str = "tower-f01-f50-v51";
pub(super) const CONTENT: &str = "tower-f01-f50-v52";

/// Version 12 added the guard elder's order relative to the existing F6 elder.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum GuardNote {
    First,
    AfterF6,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Checkpoint {
    schema: u32,
    content: String,
    hero: Location,
    stats: PlayerStats,
    captain: StablePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vampire: Option<vampire::Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    red_key_purchase: Option<RedKeyPurchase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bomb_use: Option<high::BombUse>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    master_key: Option<master_key::Use>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    f46_northwest_high: Option<north_room::High>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    demon: Option<demon::Stable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prison_blessing: Option<captives::Blessing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dragon: Option<dragon::Victory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    archmage: Option<archmage::Receipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plot18: Option<puppet::Plot18>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finale: Option<crate::game::finale::Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earthquake: Option<earthquake::Scroll>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flyer: Option<flyer::Flyer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clock: Option<clock::Face>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stair_visits: Option<scepter::Visits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    down_flyer: Option<down_flyer::Phase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wing_body: Option<TilePos>,
    #[serde(default, skip_serializing_if = "f47_passage::Poses::empty")]
    f47_highs: f47_passage::Poses,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    visited_f42: bool,
    #[serde(default, skip_serializing)]
    f6_merchant_note: Option<bool>,
    #[serde(default, skip_serializing)]
    f4_guard_note: Option<GuardNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    journal: Option<crate::game::notepad::Journal>,
    cells: Vec<Delta>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delta {
    site: Location,
    value: Cell,
}

/// Only tiles that gameplay can introduce need a wire representation.
/// An enemy carries an ID, never editable combat stats.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Cell {
    Empty,
    Enemy(u32),
    MagicDoor,
    UpStair,
    Tunnel,
    Farewell,
    CaptainOutro,
    LargePotion,
    RedGem,
    BlueGem,
    YellowKey,
    RedKey,
    RedKeyTip,
    MerchantTip,
    KeyBundleTip,
    EarlyBlueKeyTip,
    EarlyYellowKeyTip,
    YellowKeyTip,
    LateBlueKeyTip,
    HealingTip,
    EarthquakeTip,
    HolyWaterGift,
    JailedAgain,
    DragonFarewell,
    Cross,
    Pickaxe,
    HiddenWall,
    RevealedWall,
    Wall,
}

impl Cell {
    fn from_tile(tile: Option<&Tile>) -> Option<Self> {
        Some(match tile {
            None => Self::Empty,
            Some(Tile::Wall) => Self::Wall,
            Some(Tile::Enemy(e)) => Self::Enemy(e.id),
            Some(Tile::Blocker(Blocker::MagicDoor)) => Self::MagicDoor,
            Some(Tile::Stairs(Stair::Up)) => Self::UpStair,
            Some(Tile::Story(StoryBeat::Tunnel)) => Self::Tunnel,
            Some(Tile::Story(StoryBeat::Farewell)) => Self::Farewell,
            Some(&crate::game::captain::thief::MARKER) => Self::CaptainOutro,
            Some(Tile::Item(ItemKind::LARGE_POTION)) => Self::LargePotion,
            Some(Tile::Item(ItemKind::RED_GEM)) => Self::RedGem,
            Some(Tile::Item(ItemKind::BLUE_GEM)) => Self::BlueGem,
            Some(Tile::Item(ItemKind::YellowKey)) => Self::YellowKey,
            Some(Tile::Item(ItemKind::RedKey)) => Self::RedKey,
            Some(Tile::Story(StoryBeat::JailedAgain)) => Self::JailedAgain,
            Some(Tile::Story(StoryBeat::DragonFarewell)) => Self::DragonFarewell,
            Some(Tile::Story(StoryBeat::RedKeyTip)) => Self::RedKeyTip,
            Some(Tile::Story(StoryBeat::BlueKeyTip)) => Self::MerchantTip,
            Some(Tile::Story(StoryBeat::KeyBundleTip)) => Self::KeyBundleTip,
            Some(Tile::Story(StoryBeat::EarlyBlueKeyTip)) => Self::EarlyBlueKeyTip,
            Some(Tile::Story(StoryBeat::EarlyYellowKeyTip)) => Self::EarlyYellowKeyTip,
            Some(Tile::Story(StoryBeat::YellowKeyTip)) => Self::YellowKeyTip,
            Some(Tile::Story(StoryBeat::EarthquakeTip)) => Self::EarthquakeTip,
            Some(Tile::Story(StoryBeat::HealingTip)) => Self::HealingTip,
            Some(Tile::Story(StoryBeat::LateBlueKeyTip)) => Self::LateBlueKeyTip,
            Some(Tile::Story(StoryBeat::HolyWaterGift)) => Self::HolyWaterGift,
            Some(Tile::Item(ItemKind::Cross)) => Self::Cross,
            Some(Tile::Item(ItemKind::Pickaxe)) => Self::Pickaxe,
            Some(Tile::LetterWall(LetterWall::Hidden)) => Self::HiddenWall,
            Some(Tile::LetterWall(LetterWall::Revealed)) => Self::RevealedWall,
            _ => return None,
        })
    }
}

fn board_cells(tower: &Tower) -> impl Iterator<Item = Location> {
    let mut ids: Vec<_> = tower.floors.keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter().flat_map(|floor| {
        (0..GRID_SIZE).flat_map(move |x| {
            (0..GRID_SIZE).map(move |y| Location {
                floor,
                at: TilePos::new(x, y),
            })
        })
    })
}

// Evaluate this on the projected board *before* and *after* applying pickups.
// This includes all one-time generated yellow-key caches (F10/F20/F34/F40)
// without mistaking a claimed spawn on originally empty ground for a free key.
fn yellow_on_board(tower: &Tower) -> (i64, i64) {
    tower
        .floors
        .values()
        .flat_map(Floor::iter)
        .fold((0, 0), |(keys, doors), (_, t)| match t {
            Tile::Item(ItemKind::YellowKey) => (keys + 1, doors),
            Tile::Door(DoorColor::Yellow) => (keys, doors + 1),
            _ => (keys, doors),
        })
}

/// Source-specific free openings. Neither type is a loose key.
#[derive(Default)]
pub(super) struct FreeYellows {
    clock: Option<clock::Face>,
    artifact: i64,
}
impl From<Option<clock::Face>> for FreeYellows {
    fn from(clock: Option<clock::Face>) -> Self {
        Self { clock, artifact: 0 }
    }
}
/// Returned only after the final wallet balances. The F47 route witness may
/// count the F41 inner pickups only if their own earlier route was affordable.
pub(super) struct YellowFunding {
    pub(super) independent: i64,
    pub(super) f41_inner: i64,
}

impl YellowFunding {
    pub(super) fn from_projection(
        (initial_keys, initial_doors): (i64, i64),
        (remaining_keys, remaining_doors): (i64, i64),
        sales: i64,
        free: impl Into<FreeYellows>,
        inner_refunds: Option<i64>,
        late_refund: bool,
        wallet: u32,
    ) -> Result<Self> {
        let earned = initial_keys - remaining_keys + sales;
        // A solved F39 face opens seven doors without paying. It never issues keys.
        let free = free.into();
        let paid = initial_doors
            - remaining_doors
            - free.clock.map_or(0, clock::Face::released)
            - free.artifact;
        ensure!(
            earned - paid == i64::from(wallet),
            "yellow-key pickups and paid doors do not balance"
        );
        let f41_inner = inner_refunds.unwrap_or(0);
        let independent = earned - f41_inner - i64::from(late_refund);
        // The gate may precede other payments but cannot be bought solely with
        // its own or the later treasury's refunds.
        ensure!(
            inner_refunds.is_none() || independent > 0,
            "F41 inner Yellow cannot fund itself"
        );
        Ok(Self {
            independent,
            f41_inner,
        })
    }
}

/// Only independently bought wing entrances can issue their one loose Blue.
/// Before the connector the East route also required the historical West
/// reveal. No aggregate pair of refunds can bootstrap the very first Blue.
fn wing_blue_order(outside: i64, prison: bool, taken: [bool; 2], east_alone: bool) -> bool {
    let first = outside - i64::from(prison);
    (!taken[0] || first >= 1)
        && (!taken[1] || first >= 1 && (east_alone || first + i64::from(taken[0]) >= 2))
}

fn validate_blue_balance(
    baseline: &Tower,
    staged: &Tower,
    stats: &PlayerStats,
    [west_key_taken, east_key_taken]: [bool; 2],
    dragon_won: bool,
) -> Result<i64> {
    // Count each authored sale once, whether its merchant stays for a tip or has left.
    let mut external_blue = 0;
    let mut blue_balance: i64 = 0;
    for site in board_cells(baseline) {
        let before = baseline.floor(site.floor).get(site.at);
        let after = staged.floor(site.floor).get(site.at);
        let change = match before {
            Some(Tile::Item(ItemKind::BlueKey)) if after.is_none() => 1,
            Some(Tile::Door(DoorColor::Blue)) if f47_passage::underlay_empty(staged, site) => -1,
            Some(Tile::Story(
                StoryBeat::EarlyBlueKeyOffer | StoryBeat::BlueKeyOffer | StoryBeat::KeyBundleOffer,
            )) if before != after => 1,
            Some(Tile::Story(StoryBeat::LateBlueKeyOffer)) if before != after => {
                i64::from(LATE_BLUE_KEYS)
            }
            _ => 0,
        };
        blue_balance += change;
        if !down_flyer::KEYS.contains(&site) && site != f47_treasury::BLUE_KEY && change > 0 {
            external_blue += change;
        }
    }
    // Both F41 Blue refunds are behind their own costs; neither can contribute
    // independent credit for two more F47 Blues. The F2 payment can be bypassed by the Dragon.
    if !f47_passage::extended(staged)
        && staged.floor(47).get(f47_treasury::BLUE.at).is_none()
        && matches!(
            staged.floor(47).get(f47_treasury::UPPER.at),
            Some(Tile::Door(_))
        )
    {
        ensure!(
            external_blue >= 2 + i64::from(!dragon_won),
            "F47 Blue cannot fund its own access"
        );
    }
    // Pay the F41 Blue before picking up its refund. Without the Dragon victory,
    // reaching F41 also required the earlier F2 prison Blue. Other optional
    // Blue doors (even on earlier floors) can be paid *after* this pickup.
    let east_alone = east_key_taken
        && down_flyer::wing::active(staged)
        && !down_flyer::history::evidence(
            staged,
            baseline,
            stats.attack,
            staged.floor(flyer::FLOOR).get(flyer::SHIELD.at).is_none(),
        )
        .east_alone
        .is_empty();
    ensure!(
        !west_key_taken || wing_blue_order(external_blue, !dragon_won, [true, false], false),
        "F41 west key cannot fund its own access"
    );
    ensure!(
        wing_blue_order(
            external_blue,
            !dragon_won,
            [west_key_taken, east_key_taken],
            east_alone
        ),
        "F41 east key cannot fund its own access"
    );
    ensure!(
        blue_balance == i64::from(stats.blue_keys),
        "blue-key pickups, sales and paid doors do not balance"
    );
    Ok(external_blue)
}

pub(super) fn optional_red_tolls(t: &Tower) -> i64 {
    puppet::DOORS
        .iter()
        .chain([&portal_corridor::DOOR, &flyer::RED])
        .filter(|s| t.floor(s.floor).get(s.at).is_none())
        .count() as i64
}

/// A key acquired later can balance today's wallet without having been
/// available to buy an earlier door. The F12 sale has two possible dates;
/// F34/F37 cannot fund F10/F20, nor can the F42 key fund F38 or F40.
fn validate_red_balance(baseline: &Tower, staged: &Tower, wallet: u32, win_red: i32) -> Result<()> {
    let mut through_captain = 0_i64;
    let mut through_vampire =
        i64::from(staged.red_key_purchase == Some(RedKeyPurchase::BeforeVampireDoor));
    let sale = i64::from(staged.red_key_purchase.is_some());
    let (mut through_shield, mut through_gauntlet, mut whole_tower) = (sale, sale, sale);
    let late = staged.earthquake.and_then(earthquake::Scroll::red);
    if let Some(claim) = late {
        ensure!(
            claim.epoch >= archmage::Epoch::BeforeF49
                && claim.epoch <= archmage::Epoch::now(staged)
                && match staged.archmage {
                    None => !claim.after_f25,
                    Some(f25) if claim.after_f25 => f25.paid <= claim.epoch,
                    Some(f25) => claim.epoch <= f25.paid,
                },
            "impossible Earthquake Red claim date"
        );
    }
    for s in board_cells(baseline) {
        // F25's optional door and four generated keys have explicit dates below.
        // F24, F26 and the F45 Flyer are terminal tolls with no Red behind them.
        // They can be paid after every historical gate; debit only today's wallet.
        if (s == earthquake::RED && late.is_some())
            || archmage::owns(s)
            || puppet::DOORS.contains(&s)
            || s == portal_corridor::DOOR
            || s == flyer::RED
        {
            continue;
        }
        let before = baseline.floor(s.floor).get(s.at);
        let after = staged.floor(s.floor).get(s.at);
        let delta = match before {
            Some(Tile::Item(ItemKind::RedKey) | Tile::Blocker(Blocker::ConcealedRedKey))
                if after.is_none() =>
            {
                1
            }
            Some(Tile::Door(DoorColor::Red)) if before != after => -1,
            _ => 0,
        };
        if s.floor <= 10 {
            through_captain += delta;
        }
        if s.floor <= vampire::DOOR.floor {
            through_vampire += delta;
        }
        if s.floor <= 38 {
            through_shield += delta;
        }
        if s.floor <= gauntlet::DOOR.floor {
            through_gauntlet += delta;
        }
        whole_tower += delta;
    }
    use archmage::Epoch::*;
    let optional_tolls = optional_red_tolls(staged);
    let f25 = staged.archmage;
    let net = |date| f25.map_or(0, |r| r.net_until(date));
    if let Some(r) = f25 {
        // Add back a gate's debit only if it happened *after* this admission.
        // Independently earned static sources may precede F25; its own drops never do.
        let opened = |s: Location| i64::from(staged.floor(s.floor).get(s.at).is_none());
        let at_payment = match r.paid {
            BeforeF38 => through_shield + opened(archmage::F38_RED),
            BeforeF40 => through_gauntlet + opened(gauntlet::DOOR),
            BeforeF49 => whole_tower + opened(crate::game::wizard::RED_GATE),
            AfterF49Gate => whole_tower,
            AfterF49Prize => whole_tower + i64::from(win_red),
        };
        let at_payment = at_payment + i64::from(late.is_some_and(|claim| !claim.after_f25));
        ensure!(at_payment > 0, "unfunded red key for F25 admission");
    }
    ensure!(
        through_captain >= 0
            && through_vampire >= 0
            && through_shield + net(BeforeF38) >= 0
            && through_gauntlet + net(BeforeF40) >= 0
            // The reward in F49 cannot retroactively pay the original F49 red gate.
            && whole_tower + net(BeforeF49) + i64::from(late.is_some_and(|claim| claim.epoch <= BeforeF49)) >= 0
            && i64::from(wallet) == whole_tower + i64::from(late.is_some()) + i64::from(win_red) + net(AfterF49Prize) - optional_tolls,
        "unfunded red key or earlier chapter"
    );
    Ok(())
}

impl Checkpoint {
    pub(crate) fn capture(tower: &Tower, hero: Location, stats: PlayerStats) -> Result<Self> {
        ensure!(
            !tower.knight_captain.active() && tower.gauntlet.is_none() && tower.farewell.is_none(),
            "finish the Knight Captain dialogue first"
        );
        ensure!(
            tower.puppet_cue.is_none(),
            "finish the Princess dialogue first"
        );
        ensure!(tower.ambush.is_none(), "finish the prison ambush first");
        ensure!(tower.tunnel.is_none(), "finish the prison tunnel first");
        ensure!(!tower.finale.active(), "finish the final scene first");
        ensure!(
            tower.upper_thief.is_none() && tower.letter_thief.is_none(),
            "finish the thief passage scene first"
        );
        ensure!(
            !tower.vampire.is_transient(),
            "finish the Vampire scene first"
        );
        let demon = demon::capture(tower)?;
        ensure!(
            tower.handbook_cue.is_none(),
            "finish the Handbook dialogue first"
        );
        let baseline = Tower::bundled()?;
        let mut cells = Vec::new();
        let f47_highs = f47_passage::Poses::read(tower);
        for site in board_cells(&baseline) {
            // Project all Quake walls from their source. The only ordinary
            // F37 wall delta still journaled is a real, independent Pickaxe use.
            if tower.earthquake.is_some_and(earthquake::Scroll::spent)
                && site.floor == earthquake::F37
                && tower.earthquake_masonry.contains(&site.at)
                && !tower.pickaxe_breach.is_some_and(|cut| cut.wall == site)
            {
                continue;
            }
            if site.floor == crate::game::finale::FLOOR
                || demon::owns(site)
                || dragon::owns(site)
                || archmage::owns(site)
                || clock::owns(site)
                || down_flyer::owns(site)
                || [north_room::ANCHOR, north_room::PIN].contains(&site)
                || portal_corridor::owns(site)
            {
                continue;
            }
            // The temporary summoned door overlays a permanently earned static opening.
            let actual = if (site == crate::game::guard_gate::F49_UPPER && demon.is_some())
                || f47_highs.overlays(site)
                || north_room::east_body(tower, site)
                || (site.floor == 41 && tower.wing_body == Some(site.at))
            {
                None
            } else {
                tower.floor(site.floor).get(site.at)
            };
            if actual != baseline.floor(site.floor).get(site.at) {
                cells.push(Delta {
                    site,
                    value: Cell::from_tile(actual).context("unsupported tile change")?,
                });
            }
        }
        let checkpoint = Self {
            schema: SCHEMA,
            content: CONTENT.into(),
            hero,
            stats,
            captain: tower
                .captain
                .stable_phase()
                .context("finish the captain dialogue first")?,
            vampire: (!tower.vampire.dormant()).then_some(tower.vampire),
            red_key_purchase: tower.red_key_purchase,
            earthquake: tower.earthquake,
            flyer: tower.flyer,
            clock: tower.clock,
            stair_visits: tower.stair_visits,
            down_flyer: tower.down_flyer,
            wing_body: tower.wing_body,
            f47_highs,
            visited_f42: tower.visited_f42,
            f6_merchant_note: None,
            f4_guard_note: None,
            journal: (tower.journal.entries().len() > 0).then(|| tower.journal.clone()),
            bomb_use: tower.bomb_use,
            master_key: tower.master_key.clone(),
            f46_northwest_high: north_room::capture(tower.floor(north_room::GATE.floor))?,
            demon,
            prison_blessing: tower.prison_blessing,
            dragon: dragon::capture(tower),
            archmage: tower.archmage,
            plot18: tower.plot18,
            finale: tower.finale.phase,
            cells,
        };
        checkpoint.validate_stats()?;
        checkpoint.validate_hero(tower)?;
        Ok(checkpoint)
    }
}

impl Checkpoint {
    fn validate_hero(&self, tower: &Tower) -> Result<()> {
        ensure!(
            self.hero.at.in_bounds()
                && octopus::contact(tower, self.hero).is_none()
                && tower
                    .floors
                    .get(&self.hero.floor)
                    .is_some_and(|f| f.get(self.hero.at).is_none()),
            "hero is not on open ground"
        );
        ensure!(
            crate::game::wizard::can_retreat(tower, self.hero, &self.stats),
            "hero cannot survive a retreat past the wizards"
        );
        Ok(())
    }

    fn validate_stats(&self) -> Result<()> {
        // Reject corrupted counters before combat or pickups use them.
        let s = self.stats;
        ensure!(
            (1..=MAX_SAVED_STAT).contains(&s.health)
                && (1..=MAX_SAVED_STAT).contains(&s.attack)
                && (0..=MAX_SAVED_STAT).contains(&s.defense)
                && (0..=MAX_SAVED_STAT).contains(&s.gold)
                && [s.yellow_keys, s.blue_keys, s.red_keys]
                    .into_iter()
                    .all(|k| k <= MAX_SAVED_STAT as u32),
            "invalid hero stats"
        );
        Ok(())
    }

    pub(crate) fn stage(mut self) -> Result<(Tower, Location, PlayerStats)> {
        ensure!(self.schema == SCHEMA, "incompatible save format");
        // Newer F49 saves inherit the earlier playable pockets and prizes.
        use crate::game::finale;
        let transfer_era = self.content == CONTENT;
        let wing_era = transfer_era || self.content == WINGS;
        let second_entrance = wing_era || self.content == NORTHWEST_ENTRY;
        let passage_era = second_entrance || self.content == WARD_PASSAGE;
        let key_era = passage_era || self.content == MASTER_KEY;
        let corridor_bats = key_era || self.content == CORRIDOR_BATS;
        let f48_room_era = corridor_bats || self.content == F48_CHAMBER;
        let crossover = f48_room_era || self.content == F47_CROSSOVER;
        let two_shelf_era = crossover || self.content == WEST_SHELVES;
        let treasury_era = two_shelf_era || self.content == F47_TREASURY;
        let west_high_era = treasury_era || self.content == F43_WEST_HIGH;
        let northern_knights_era = west_high_era || self.content == F43_NORTH_KNIGHTS;
        let west_seal_era = northern_knights_era || self.content == F45_WEST_SEAL;
        let knight_crossover_era = west_seal_era || self.content == F45_KNIGHT_CROSSOVER;
        let attack_cache_era = knight_crossover_era || self.content == F45_UPPER_BLUE;
        let inner_era = attack_cache_era || self.content == F41_INNER_EAST;
        let upper_bat_era = inner_era || self.content == F41_UPPER_BAT;
        let bat_cache_era = upper_bat_era || self.content == F41_LOWER_BAT;
        let wizard_room_era = bat_cache_era || self.content == F46_NORTHWEST_ROOM;
        let northwest_era = wizard_room_era || self.content == F41_NORTHWEST_CACHE;
        let northeast_potion_era = northwest_era || self.content == F41_NORTHEAST_POTION;
        let link_era = northeast_potion_era || self.content == F43_CENTER_LINK;
        let east_seal_era = link_era || self.content == F45_EAST_SEAL;
        let outer_era = east_seal_era || self.content == F41_OUTER_CACHE;
        let lower_west_era = outer_era || self.content == F48_LOWER_WEST;
        let west_defense_era = lower_west_era || self.content == F45_WEST_DEFENSE;
        let ward_alcove_era = west_defense_era || self.content == F46_WARD_ALCOVE;
        let southeast_potion_era = ward_alcove_era || self.content == F45_SOUTHEAST_POTION;
        let south_blue_era = southeast_potion_era || self.content == F43_SOUTH_BLUE;
        let east_key_era = south_blue_era || self.content == F41_EAST_BLUE;
        let west_key_era = east_key_era || self.content == F41_WEST_BLUE;
        let f46_elder_era = west_key_era || self.content == F46_SYMMETRY_ELDER;
        let f45_elder_era = f46_elder_era || self.content == F45_ELDER;
        let f33_elder_era = f45_elder_era || self.content == F33_ELDER;
        let golden_era = f33_elder_era || self.content == F46_GOLDEN_JAR;
        let side_era = golden_era || self.content == F33_SIDE_VAULT;
        let east_era = side_era || self.content == F42_EAST;
        let f16_west_elder = east_era || self.content == F16_WEST_ELDER;
        let f7_merchant_note = f16_west_elder || self.content == F7_MERCHANT_NOTE;
        let ordered_journal = f7_merchant_note || self.content == F6_MERCHANT_NOTE;
        let guard_elder_era = ordered_journal || self.content == F4_ELDER;
        let journal_era = guard_elder_era || self.content == F5_NOTEPAD;
        let handbook_era = journal_era || self.content == HANDBOOK;
        let early_blue_era = handbook_era || self.content == EARLY_BLUE_SHOP;
        let early_yellow_era = early_blue_era || self.content == EARLY_YELLOW_SHOP;
        let coin_era = early_yellow_era || self.content == LUCKY_COIN;
        let spent_down = self.down_flyer == Some(down_flyer::Phase::Spent);
        let down_era = coin_era || self.content == DOWN_FLYER;
        let scepter_era = down_era || self.content == SCEPTER;
        let reflected_here = self
            .clock
            .is_some_and(|f| f.mirror == Some(clock::Mirror::SpentF41));
        ensure!(
            down_era || self.down_flyer.is_none() && !self.visited_f42 && !reflected_here,
            "F41 wall or stair receipt before its revision"
        );
        ensure!(
            !reflected_here || self.down_flyer.is_some_and(down_flyer::Phase::split),
            "F41 Mirror spent before the wall"
        );
        ensure!(
            scepter_era || self.stair_visits.is_none(),
            "stair visits before their revision"
        );
        let clock_era = scepter_era || self.content == CLOCK;
        let flyer_era = clock_era || self.content == UP_FLYER;
        let quake_era = flyer_era || self.content == EARTHQUAKE;
        ensure!(
            quake_era || self.earthquake.is_none(),
            "Earthquake before its revision"
        );
        let finale_era = quake_era || self.content == FINALE;
        ensure!(
            self.finale.is_some() == (self.hero.floor == finale::FLOOR)
                && (self.finale.is_none() || finale_era),
            "invalid F50 phase or era"
        );
        let corridor_era = finale_era || self.content == CORRIDOR;
        let puppet_era = corridor_era || self.content == PUPPET;
        use puppet::Plot18::{CorridorReady, PuppetRevealed};
        ensure!(
            self.plot18 != Some(CorridorReady) || corridor_era,
            "F24 corridor before its revision"
        );
        ensure!(
            !(corridor_era
                && self.plot18 == Some(PuppetRevealed)
                && self.hero.floor == portal_corridor::FLOOR),
            "F24 arrival must resolve the pending reveal"
        );
        let archmage_era = puppet_era || self.content == ARCHMAGE;
        ensure!(
            archmage_era || self.archmage.is_none(),
            "F25 chamber was sealed in this revision"
        );
        let freeze_era = archmage_era || self.content == SACRED;
        let dragon_era = freeze_era || self.content == DRAGON;
        let captives_era = dragon_era || self.content == CAPTIVES;
        ensure!(
            self.dragon.is_none_or(|v| dragon_era && v.valid())
                && self.stats.has_freeze_charm == self.dragon.is_some_and(|v| v.has(0)),
            "invalid Dragon era, prizes or Freeze Charm"
        );
        let demon_era = captives_era || self.content == DEMON;
        let court = self.demon;
        ensure!(
            court.is_none_or(|s| demon_era && s.valid())
                && self.stats.has_dragon_dagger == court.is_some_and(demon::Stable::dagger),
            "invalid Demon King era, roster, prizes or Dagger"
        );
        let center_cache = demon_era || self.content == CENTER_CACHE;
        let south_cache = center_cache || self.content == SOUTH_CACHE;
        let east_rim = south_cache || self.content == EAST_RIM;
        let upper_gate = east_rim || self.content == UPPER_GATE;
        let bottom_cache = upper_gate || self.content == BOTTOM_CACHE;
        let jade_shield_era = bottom_cache || self.content == JADE_SHIELD;
        let healing_trade = jade_shield_era || self.content == HEALING_TRADE;
        let yellow_trade = healing_trade || self.content == YELLOW_TRADE;
        let supports_water = yellow_trade || self.content == HOLY_WATER;
        let supports_west = supports_water || self.content == WEST_BAT;
        let supports_north = supports_west || self.content == NORTH_RED;
        let supports_jade = supports_north || self.content == JADE;
        let max_floor = match self.content.as_str() {
            v if supports_jade || matches!(v, LOWER_GATE | RED_ENTRY) => {
                crate::game::wizard::RED_ENTRY
            }
            NORTHEAST_CACHE | NORTH_SHORTCUT | STAIR_APPROACH | WEST_POCKET | CENTRAL_GUARDS
            | EAST_ENTRY => crate::game::wizard::EAST_ENTRY,
            NORTHWEST | HIGH_WIZARD | EAST_APPROACH | PICKAXE_CACHE | OCTOPUS | SOUTH_PASSAGE => {
                crate::game::wizard::SOUTH_PASSAGE
            }
            WEST_SUPPLIES | EAST_AISLE => crate::game::wizard::EAST_AISLE,
            LATE_BLUE_TRADE | WIZARD_CHAMBER => crate::game::wizard::ANTECHAMBER,
            WEST_AISLE => 43,
            FAREWELL => 42,
            MAGIC_GUARD => 41,
            GAUNTLET => 40,
            RED_MERCHANT | CLOCK_CORRIDORS => 39,
            SHIELD_TRAP => 38,
            QUAKE_TREASURY => 37,
            KEY_BUNDLE | MOVEMENT_ROUTES => 36,
            LATE_RESCUE => 35,
            GUARD_CACHE => 34,
            KNIGHT_VAULT => 33,
            KNIGHT_CAPTAIN => 32,
            SLIMES => 30,
            ORACLE => 27,
            LETTERS => 24,
            VAMPIRE => 21,
            MARKET | CROSS | FOOTHOLD => 20,
            SUPPLIES => 18,
            SWORD => 17,
            THIEF => 15,
            SHIELD => 12,
            PRE_SHIELD => 11,
            _ => bail!("incompatible tower content"),
        };
        let claims = |inside: fn(Location) -> bool| {
            inside(self.hero) || self.cells.iter().any(|d| inside(d.site))
        };
        ensure!(
            golden_era || !claims(crate::game::jar::golden_pocket),
            "Golden Jar room was sealed in this revision"
        );
        ensure!(
            clock_era || (self.clock.is_none() && !claims(clock::room)),
            "F39 clock before its revision"
        );
        ensure!(
            down_era || !claims(down_flyer::new_room),
            "sealed historical F41 side room"
        );
        ensure!(
            (!spent_down || coin_era)
                && (spent_down || !(self.stats.has_lucky_coin || claims(|s| s.floor == 0))),
            "F0 or Lucky Coin without a current spent Down Flyer"
        );
        ensure!(
            east_key_era || !claims(|s| s == down_flyer::EAST_KEY),
            "F41 east key was sealed in this revision"
        );
        ensure!(
            west_key_era || !claims(|s| s == down_flyer::WEST_KEY),
            "F41 west key was sealed in this revision"
        );
        let chamber_claim = claims(|s| s.floor == flyer::FLOOR);
        let wearing_sacred = self.stats.shield == Some(Shield::SacredShield);
        ensure!(
            flyer_era
                || !(self.flyer.is_some()
                    || wearing_sacred
                    || chamber_claim
                    || claims(|s| s.floor == flyer::ITEM.floor && flyer::west_room(s.at))),
            "Up Flyer or Sacred Shield chamber before its revision"
        );
        ensure!(
            !chamber_claim || self.flyer == Some(flyer::Flyer::Spent),
            "F44 without a spent Up Flyer"
        );
        use crate::game::{
            handbook::GIVER,
            notepad::{self, Elder, Journal, Note},
        };
        ensure!(
            if ordered_journal {
                self.f6_merchant_note.is_none() && self.f4_guard_note.is_none()
            } else {
                self.journal.is_none()
            },
            "Notepad receipt format does not match its revision"
        );
        use crate::game::wizard::{
            LOWER_WEST_GATE, LOWER_WEST_KNIGHT, SOUTHEAST_GATE, WEST_APPRENTICE, WEST_YELLOW,
            lower_west_footprint, southeast_pocket, symmetry_room, ward_alcove, west_defense_cache,
        };
        use crate::game::wizard::{east_seal, west_attack, west_seal};
        ensure!(
            west_seal_era || !claims(west_seal::owns),
            "F45 west roster was dormant in this revision"
        );
        let seal_claim = claims(east_seal::inside);
        ensure!(
            east_seal_era || !seal_claim,
            "F45 east guard corridor was sealed in this revision"
        );
        let room_claim = claims(f48_chamber::inside);
        ensure!(
            f48_room_era || !room_claim,
            "F48 northwest chamber before its revision"
        );
        let new_claim =
            claims(|s| [f47_passage::WEST_Y, f47_passage::WEST, f47_passage::SLIME].contains(&s))
                || !self.f47_highs.empty();
        ensure!(
            self.f47_highs.validate()
                && (transfer_era
                    || !new_claim
                        && self
                            .master_key
                            .as_ref()
                            .is_none_or(|u| !u.includes_passage())),
            "F47 bidirectional passage before its revision or invalid body pose"
        );
        let treasury_claim = claims(f47_treasury::inside);
        ensure!(
            crossover
                || (![f47_treasury::UPPER, f47_treasury::HIGH].contains(&self.hero)
                    && self.cells.iter().all(|d| !f47_treasury::rail(d.site))),
            "F47 treasury north rail before its revision"
        );
        ensure!(
            treasury_era || !treasury_claim,
            "F47 west treasury was sealed in this revision"
        );
        ensure!(
            second_entrance
                || (!claims(|s| s == north_room::SOUTH)
                    && self.f46_northwest_high.is_none_or(|p| !p.east())
                    && self
                        .master_key
                        .as_ref()
                        .is_none_or(|u| !u.current_catalogue())),
            "F46 northwest second entrance before its revision"
        );
        use down_flyer::wing::CONNECTORS;
        let wing_history = claims(|s| CONNECTORS.contains(&s)) || self.wing_body.is_some();
        ensure!(
            wing_era
                || !wing_history && self.master_key.as_ref().is_none_or(|u| !u.includes_wings()),
            "F41 connectors or displaced High before its revision"
        );
        let wizard_room_claim = claims(north_room::inside) || self.f46_northwest_high.is_some();
        ensure!(
            wizard_room_era || !wizard_room_claim,
            "F46 northwest room was sealed in this revision"
        );
        use down_flyer::{inner_east, northwest, southeast};
        let inner_claim = claims(inner_east::inside);
        ensure!(
            inner_era || !inner_claim,
            "F41 inner east room was sealed in this revision"
        );
        ensure!(
            upper_bat_era || !claims(|s| s == southeast::UPPER),
            "F41 upper Bat was dormant in this revision"
        );
        let bat_cache_claim = claims(southeast::inside);
        ensure!(
            bat_cache_era || !bat_cache_claim,
            "F41 southeast cache was sealed in this revision"
        );
        let northwest_claim = claims(northwest::inside);
        ensure!(
            northwest_era || !northwest_claim,
            "F41 northwest cache was sealed in this revision"
        );
        let northeast_potion_claim = claims(|s| s == down_flyer::NORTHEAST_POTION);
        ensure!(
            northeast_potion_era || !northeast_potion_claim,
            "F41 northeast potion was dormant in this revision"
        );
        let outer_claim = claims(magic_guard::outer_cache);
        ensure!(
            outer_era || !outer_claim,
            "F41 outer cache was sealed in this revision"
        );
        let behind_lower_knight = claims(|s| {
            s.floor == LOWER_WEST_GATE.floor && lower_west_footprint(s.at) && s != LOWER_WEST_GATE
        });
        let lower_west_claimed = behind_lower_knight || claims(|s| s == LOWER_WEST_GATE);
        ensure!(
            lower_west_era || !lower_west_claimed,
            "F48 lower west cache was sealed in this revision"
        );
        ensure!(
            knight_crossover_era || !claims(|s| s == west_attack::KNIGHT),
            "F45 upper Knight was dormant in this revision"
        );
        let lower_knight_claimed = claims(|s| s == west_attack::LOWER_KNIGHT);
        ensure!(
            two_shelf_era || !lower_knight_claimed,
            "F45 lower Knight was dormant in this revision"
        );
        let attack_claimed = claims(west_attack::inside);
        ensure!(
            attack_cache_era || !attack_claimed,
            "F45 upper Blue cache was sealed in this revision"
        );
        let defense_claimed = claims(west_defense_cache);
        ensure!(
            west_defense_era || !defense_claimed,
            "F45 west defense cache was sealed in this revision"
        );
        ensure!(
            key_era || self.master_key.is_none() && !claims(master_key::inside),
            "F46 Master Key or treasury before its revision"
        );
        let connector_claimed = claims(|s| s == super::f46_passage::CONNECTOR);
        ensure!(
            passage_era
                || !connector_claimed && self.master_key.as_ref().is_none_or(|u| u.legacy()),
            "F46 passage before its revision"
        );
        let ward_claimed = claims(ward_alcove);
        ensure!(
            ward_alcove_era || !ward_claimed,
            "F46 ward alcove was sealed in this revision"
        );
        let southeast_claimed = claims(southeast_pocket);
        ensure!(
            southeast_potion_era || !southeast_claimed,
            "F45 southeast pocket was sealed in this revision"
        );
        let symmetry_claimed = claims(symmetry_room);
        ensure!(
            f46_elder_era || !symmetry_claimed,
            "F46 symmetry chamber before its revision"
        );
        ensure!(
            f45_elder_era
                || (!claims(|s| s == Elder::HiddenFloor.site())
                    && !self.journal.as_ref().is_some_and(|journal| {
                        journal.entries().any(|note| note == Note::F45HiddenFloor)
                    })),
            "F45 elder or note before its revision"
        );
        ensure!(
            f33_elder_era || !claims(|s| s == Elder::SlowDown.site()),
            "F33 elder before its revision"
        );
        ensure!(
            f16_west_elder || !claims(|s| s == Elder::HiddenRedKeys.site()),
            "F16 west elder before its revision"
        );
        let legacy_f6 = self.f6_merchant_note.unwrap_or(false);
        ensure!(
            guard_elder_era
                || (self.f4_guard_note.is_none() && !claims(|s| s == Elder::GuardDoors.site())),
            "F4 guard-door elder before its revision"
        );
        ensure!(
            journal_era
                || !(legacy_f6
                    || claims(|s| s == notepad::ITEM || s == Elder::MerchantAdvice.site())),
            "F5 Notepad or F6 clue before its revision"
        );
        ensure!(
            handbook_era || !claims(|s| s == GIVER),
            "F3 Handbook before its revision"
        );
        ensure!(
            early_blue_era || !claims(|s| s == EARLY_BLUE_MERCHANT),
            "F6 merchant was inactive in this revision"
        );
        ensure!(
            early_yellow_era || !claims(|s| s == EARLY_YELLOW_MERCHANT),
            "F7 merchant was inactive in this revision"
        );
        ensure!(
            northern_knights_era || !claims(f43_knights::inside),
            "F43 northern Knights were sealed in this revision"
        );
        ensure!(
            west_high_era
                || (!f43_high::new_ground(self.hero)
                    && !self
                        .cells
                        .iter()
                        .any(|d| d.site == f43_high::GATE || f43_high::rail(d.site))),
            "F43 west Yellow and High were sealed in this revision"
        );
        let link_claimed = claims(|s| s == super::f43_link::LINK);
        ensure!(
            link_era || !link_claimed,
            "F43 center link was sealed in this revision"
        );
        let center_claimed = claims(foothold::f43_center_cache);
        ensure!(
            center_cache || !center_claimed,
            "F43 center cache was sealed in this revision"
        );
        let south_claimed = claims(foothold::f43_south_cache);
        ensure!(
            south_cache || !south_claimed,
            "F43 south cache was sealed in this revision"
        );
        ensure!(
            south_blue_era || !claims(|s| s == foothold::F43_SOUTH_BLUE),
            "F43 southern blue door was sealed in this revision"
        );
        let rim_claimed = claims(foothold::f43_east_rim);
        let lower_rim_claimed = claims(foothold::f43_lower_rim);
        ensure!(
            east_rim || !rim_claimed,
            "F43 east rim was sealed in this revision"
        );
        // These two ordinary enemies used to be solid and could never leave a defeat delta.
        // Occupancy on or past a live Bat is still checked by the ordinary rooted walk.
        ensure!(
            corridor_bats
                || !self.cells.iter().any(|d| {
                    matches!(
                        (d.site.floor, d.site.at.col, d.site.at.row),
                        (43, 9, 1) | (46, 8, 7)
                    )
                }),
            "corridor Bat was inactive in this revision"
        );
        let wearing_jade_shield = self.stats.shield == Some(Shield::JadeShield);
        ensure!(
            jade_shield_era || !(wearing_jade_shield || claims(foothold::f43_jade_approach)),
            "F43 Jade Shield approach was sealed in this revision"
        );
        ensure!(
            healing_trade || !claims(crate::game::wizard::health_route),
            "F45 merchant route was sealed in this revision"
        );
        ensure!(
            yellow_trade || !claims(|s| s == YELLOW_KEY_MERCHANT),
            "F38 merchant was inactive in this revision"
        );
        use crate::game::east_wing;
        let east_claimed = claims(east_wing::inside);
        ensure!(
            !east_claimed || east_era,
            "F42 east wing was sealed in this revision"
        );
        let bottom_claimed = claims(foothold::f42_bottom);
        ensure!(
            !bottom_claimed || bottom_cache,
            "F42 bottom cache was sealed in this revision"
        );
        let bottom_prizes = claims(|s| foothold::f42_bottom(s) && s.at.row == 0);
        let west_claimed = claims(foothold::f42_west);
        let west_prizes = claims(|s| foothold::f42_west(s) && s.at.row == 2);
        ensure!(
            !west_claimed || supports_west,
            "F42 west supplies were sealed in this revision"
        );
        let north_claimed = claims(foothold::f42_north);
        ensure!(
            !north_claimed || supports_north,
            "F42 north room was sealed in this revision"
        );
        ensure!(
            supports_jade
                || !(pickaxe_cache::jade_contains(self.hero)
                    || self
                        .cells
                        .iter()
                        .any(|d| pickaxe_cache::jade_contains(d.site))
                    || self.stats.weapon == Some(Weapon::JadeSword)),
            "the Jade chamber was sealed in this revision"
        );
        ensure!(
            upper_gate || !claims(|s| s == crate::game::guard_gate::F49_UPPER),
            "F49 upper seal was closed in this revision"
        );
        let old_red_entry = self.content == RED_ENTRY;
        let behind_seal = |s: Location| s.floor == crate::game::wizard::RED_ENTRY && s.at.row >= 2;
        ensure!(
            !old_red_entry
                || !(behind_seal(self.hero) || self.cells.iter().any(|d| behind_seal(d.site))),
            "F49 lower seal was closed in this revision"
        );
        // Every F49 revision inherits the entire F48-v6 board. Earlier
        // pocket checks must not need a new arm for each subsequent F49 slice.
        let through_f48 = if max_floor > crate::game::wizard::EAST_ENTRY {
            NORTHEAST_CACHE
        } else {
            self.content.as_str()
        };
        let center = |s: Location| {
            s.floor == crate::game::wizard::EAST_ENTRY
                && crate::game::wizard::central_footprint(s.at)
        };
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE | NORTH_SHORTCUT | STAIR_APPROACH | WEST_POCKET | CENTRAL_GUARDS
            ) || !(center(self.hero) || self.cells.iter().any(|d| center(d.site))),
            "F48 central guards were sealed in this revision"
        );
        let west = |s: Location| {
            s.floor == crate::game::wizard::EAST_ENTRY && crate::game::wizard::west_footprint(s.at)
        };
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE | NORTH_SHORTCUT | STAIR_APPROACH | WEST_POCKET
            ) || !(west(self.hero) || self.cells.iter().any(|d| west(d.site))),
            "F48 west pocket was sealed in this revision"
        );
        let stair_approach = |s: Location| {
            s.floor == crate::game::wizard::EAST_ENTRY && crate::game::wizard::stair_approach(s.at)
        };
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE | NORTH_SHORTCUT | STAIR_APPROACH
            ) || !(stair_approach(self.hero) || self.cells.iter().any(|d| stair_approach(d.site))),
            "F48 stair approach was sealed in this revision"
        );
        let shortcut = crate::game::wizard::NORTH_SHORTCUT;
        ensure!(
            matches!(through_f48, NORTHEAST_CACHE | NORTH_SHORTCUT)
                || (self.hero != shortcut && self.cells.iter().all(|d| d.site != shortcut)),
            "F48 northwest blue door was sealed in this revision"
        );
        ensure!(
            matches!(through_f48, NORTHEAST_CACHE)
                || !(pickaxe_cache::northeast_contains(self.hero)
                    || self
                        .cells
                        .iter()
                        .any(|d| pickaxe_cache::northeast_contains(d.site))),
            "F37 northeast cache was sealed in this revision"
        );
        // This pocket is on F41 but postdates the first F46 release. A
        // floor cap alone cannot authenticate mutations inside its old seal.
        let supports_west_supplies =
            max_floor > crate::game::wizard::EAST_AISLE || self.content == WEST_SUPPLIES;
        let west_supplies =
            |s: Location| s.floor == magic_guard::FLOOR && s.at.col < 5 && s.at.row <= 6;
        ensure!(
            supports_west_supplies
                || !(west_supplies(self.hero) || self.cells.iter().any(|d| west_supplies(d.site))),
            "F41 southwest supplies were sealed in this revision"
        );
        // Before the eastern Slime King became playable the entrance row
        // and its open neighbors were legal, but nobody could pass (7,2).
        let east_approach = |s: Location| {
            s.floor == crate::game::wizard::SOUTH_PASSAGE && s.at.col >= 7 && s.at.row >= 2
        };
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE
                    | NORTH_SHORTCUT
                    | STAIR_APPROACH
                    | WEST_POCKET
                    | CENTRAL_GUARDS
                    | EAST_ENTRY
                    | NORTHWEST
                    | HIGH_WIZARD
                    | EAST_APPROACH
            ) || !(east_approach(self.hero) || self.cells.iter().any(|d| east_approach(d.site))),
            "F47 east approach was sealed in this revision"
        );
        let north = |s: Location| east_approach(s) && s.at.row >= high::GATE.at.row;
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE
                    | NORTH_SHORTCUT
                    | STAIR_APPROACH
                    | WEST_POCKET
                    | CENTRAL_GUARDS
                    | EAST_ENTRY
                    | NORTHWEST
                    | HIGH_WIZARD
            ) || (self.bomb_use.is_none()
                && !north(self.hero)
                && !self.cells.iter().any(|d| north(d.site))),
            "F47 High Wizard passage was sealed in this revision"
        );
        let northwest = |s: Location| {
            s.floor == crate::game::wizard::SOUTH_PASSAGE && crate::game::wizard::northwest(s.at)
        };
        ensure!(
            matches!(
                through_f48,
                NORTHEAST_CACHE
                    | NORTH_SHORTCUT
                    | STAIR_APPROACH
                    | WEST_POCKET
                    | CENTRAL_GUARDS
                    | EAST_ENTRY
                    | NORTHWEST
            ) || !(northwest(self.hero) || self.cells.iter().any(|d| northwest(d.site))),
            "F47 northwest passage was sealed in this revision"
        );
        let supports_late_blue_trade =
            max_floor >= crate::game::wizard::EAST_AISLE || self.content == LATE_BLUE_TRADE;
        let supports_red_merchant = max_floor >= 40 || self.content == RED_MERCHANT;
        let pre_shield = self.content == PRE_SHIELD;
        let supports_vampire = max_floor >= 21;
        ensure!(
            supports_vampire || self.vampire.is_none(),
            "Vampire chamber was sealed in this revision"
        );
        let phase = self.vampire.unwrap_or_default();
        self.validate_stats()?;
        let supports_market = supports_vampire || self.content == MARKET;
        let supports_cross = supports_market || self.content == CROSS;
        // The first visit leaves its only mark on F2. Don't skip the proof of
        // the climb just because the hero is back downstairs.
        let highest_board = self.cells.iter().map(|d| d.site.floor).fold(
            // The one-way warp departs F24, not F49. Never let a finale pose
            // raise the historical highest floor or justify earlier receipts.
            (if self.finale.is_some() {
                finale::MOUTH.floor
            } else {
                self.hero.floor
            })
            .max(if self.archmage.is_some() { 25 } else { 0 })
            .max(if self.visited_f42 {
                42
            } else if self.down_flyer.is_some() || self.wing_body.is_some() {
                41
            } else {
                0
            }),
            i32::max,
        );
        let visited_dragon = self.dragon.is_some()
            || highest_board >= 35
            || self.cells.iter().any(|d| d.site == late_thief::JAIL);
        let highest_floor = if visited_dragon {
            highest_board.max(35)
        } else {
            highest_board
        };
        ensure!(
            highest_floor <= max_floor
                && (supports_cross || !self.stats.has_cross)
                && (max_floor >= 38 || self.stats.shield != Some(Shield::KnightShield))
                && (max_floor >= 33 || self.stats.weapon != Some(Weapon::KnightSword))
                && (max_floor >= 17 || self.stats.weapon != Some(Weapon::SilverSword))
                && (!pre_shield || self.stats.shield != Some(Shield::SilverShield)),
            "save contains content unavailable in the previous tower"
        );
        let baseline = Tower::bundled()?;
        ensure!(
            self.cells.len() <= baseline.floors.len() * (GRID_SIZE * GRID_SIZE) as usize,
            "too many cell changes"
        );
        let mut changes = BTreeMap::new();
        for d in &self.cells {
            ensure!(
                !f48_chamber::inside(d.site)
                    || f48_chamber::valid_delta(
                        d.site,
                        d.value == Cell::Empty,
                        d.value == Cell::Enemy(high::ID)
                    ),
                "invalid F48 northwest cell"
            );
            ensure!(
                !f47_treasury::inside(d.site)
                    || (f47_treasury::ROLES.contains(&d.site) || d.site == f47_treasury::HIGH)
                        && d.value == Cell::Empty
                    || f47_treasury::rail(d.site)
                        && d.site != f47_treasury::HIGH
                        && d.value == Cell::Enemy(high::ID),
                "invalid F47 treasury cell"
            );
            ensure!(
                !west_seal::staged_cell(d.site) || d.value == Cell::Empty,
                "invalid F45 seal or Flyer cell"
            );
            ensure!(
                !west_attack::footprint(d.site)
                    || west_attack::target(d.site) && d.value == Cell::Empty,
                "invalid F45 west shelf cell"
            );
            ensure!(
                !inner_east::inside(d.site) || inner_east::target(d.site) && d.value == Cell::Empty,
                "invalid F41 inner east cell"
            );
            ensure!(
                !southeast::inside(d.site) || southeast::target(d.site) && d.value == Cell::Empty,
                "invalid F41 southeast cell"
            );
            ensure!(
                !north_room::inside(d.site)
                    || north_room::ROLES.contains(&d.site) && d.value == Cell::Empty,
                "F46 northwest cells require their original role; High position is typed"
            );
            ensure!(
                d.site.floor != finale::FLOOR,
                "F50 is projected by its story, not map deltas"
            );
            ensure!(
                baseline.floors.contains_key(&d.site.floor) && d.site.at.in_bounds(),
                "invalid cell coordinate"
            );
            ensure!(
                changes
                    .last_key_value()
                    .is_none_or(|(&last, _)| last < d.site),
                "duplicate or unsorted cell"
            );
            ensure!(
                Cell::from_tile(baseline.floor(d.site.floor).get(d.site.at)) != Some(d.value),
                "redundant cell change"
            );
            ensure!(
                !demon::owns(d.site),
                "Demon King cells come from its encounter, not map deltas"
            );
            ensure!(
                !dragon::owns(d.site),
                "Dragon footprint and seal come from the victory, not cell deltas"
            );
            ensure!(
                !archmage::owns(d.site),
                "F25 chamber comes from its receipt, not cell deltas"
            );
            ensure!(
                !portal_corridor::owns(d.site),
                "F24 geometry comes from its story, not map deltas"
            );
            ensure!(
                corridor_era || d.site != portal_corridor::DOOR,
                "F24 Red was sealed in this revision"
            );
            ensure!(
                !clock::owns(d.site),
                "F39 clock face comes from paid doors, not cell deltas"
            );
            ensure!(
                !down_flyer::owns(d.site),
                "F41 encounter comes from its phase, not cells"
            );
            changes.insert(d.site, d.value);
        }
        let empty = |site: Location| {
            changes.get(&site).map_or_else(
                || baseline.floor(site.floor).get(site.at).is_none(),
                |v| *v == Cell::Empty,
            )
        };

        use super::f43_high::{ANCHOR, GATE, NORTH, SOUTH};
        let cell = |s| changes.get(&s).copied();
        ensure!(
            [GATE, ANCHOR, super::f43_link::LINK]
                .into_iter()
                .all(|s| matches!(cell(s), None | Some(Cell::Empty)))
                && [NORTH, SOUTH]
                    .into_iter()
                    .all(|s| matches!(cell(s), None | Some(Cell::Enemy(high::ID)))),
            "invalid F43 west gate or High displacement"
        );
        let west_high =
            f43_high::Phase::decode(empty(ANCHOR), cell(NORTH).is_some(), cell(SOUTH).is_some())?;

        // Refund and potion are optional pickups, never substitutes for a
        // paid gate. The existing rooted walk and both key ledgers check the rest.
        ensure!(
            !lower_rim_claimed || empty(foothold::F43_LOWER_GATE),
            "F43 east rim reached without its paid yellow gate"
        );
        // The rooted walk below also requires the defeated Knight to reach
        // the western side, and cannot cross any unclaimed ground potion.
        ensure!(
            !south_claimed || empty(foothold::F43_SOUTH_GATE),
            "F43 south cache reached without its paid yellow gate"
        );
        ensure!(
            self.stats.has_lucky_coin == empty(lucky_coin::ITEM)
                && self
                    .cells
                    .iter()
                    .filter(|d| d.site.floor == 0)
                    .all(|d| d.site == lucky_coin::ITEM && d.value == Cell::Empty),
            "Lucky Coin and F0 board disagree"
        );
        let took_jade_shield = changes.get(&foothold::JADE_SHIELD) == Some(&Cell::Empty);
        ensure!(
            !wearing_jade_shield || took_jade_shield,
            "equipped uncollected Jade Shield"
        );
        let took_sacred_shield = empty(flyer::SHIELD);
        ensure!(
            !wearing_sacred || took_sacred_shield,
            "equipped uncollected Sacred Shield"
        );
        ensure!(
            self.flyer.is_some() == empty(flyer::ITEM)
                && (west_seal_era
                    || ((!empty(flyer::RED) || empty(flyer::YELLOW))
                        && (self.flyer.is_none() || empty(flyer::RED)))),
            "Up Flyer and its two paid doors disagree"
        );
        let mut staged = Tower::bundled()?;
        let supports_octopus = matches!(
            through_f48,
            OCTOPUS
                | PICKAXE_CACHE
                | EAST_APPROACH
                | HIGH_WIZARD
                | NORTHWEST
                | EAST_ENTRY
                | CENTRAL_GUARDS
                | WEST_POCKET
                | STAIR_APPROACH
                | NORTH_SHORTCUT
                | NORTHEAST_CACHE
        );
        let supports_pickaxe_cache = matches!(
            through_f48,
            PICKAXE_CACHE
                | EAST_APPROACH
                | HIGH_WIZARD
                | NORTHWEST
                | EAST_ENTRY
                | CENTRAL_GUARDS
                | WEST_POCKET
                | STAIR_APPROACH
                | NORTH_SHORTCUT
                | NORTHEAST_CACHE
        );
        let water = changes.get(&holy_water::SITE);
        ensure!(
            (water.is_none() || supports_water)
                && (!self.stats.has_holy_water || water == Some(&Cell::Empty)),
            "Holy Water was not claimed from its giver in this revision"
        );
        let octopus_won = changes.contains_key(&octopus::CENTER);
        let pickaxe_taken = changes.get(&octopus::CENTER) == Some(&Cell::Empty);
        let mut breaches = pickaxe_cache::BREACHES
            .into_iter()
            .filter(|b| changes.get(&b.wall) == Some(&Cell::Empty));
        let breach = breaches.next();
        ensure!(
            breaches.next().is_none(),
            "one Pickaxe cannot open two walls"
        );
        let sacred_taken = changes.get(&freeze::SWORD) == Some(&Cell::Empty);
        let admits_thaw = freeze_era && self.stats.has_freeze_charm;
        ensure!(
            self.stats.weapon != Some(Weapon::SacredSword) || sacred_taken,
            "equipped uncollected Sacred Sword"
        );
        let jade_taken = changes.get(&pickaxe_cache::SWORD) == Some(&Cell::Empty);
        ensure!(
            (!jade_taken || breach == Some(pickaxe_cache::JADE))
                && (self.stats.weapon != Some(Weapon::JadeSword) || jade_taken),
            "Jade Sword, its chamber and equipped weapon do not agree"
        );
        let quake_spent = self.earthquake.is_some_and(earthquake::Scroll::spent);
        let quake_red = self.earthquake.and_then(earthquake::Scroll::red);
        ensure!(
            self.earthquake.is_some() == changes.contains_key(&earthquake::COUNTER)
                && (quake_red.is_none() || empty(earthquake::RED))
                && (!empty(earthquake::RED)
                    || breach == Some(pickaxe_cache::NORTHEAST)
                    || quake_red.is_some()),
            "Earthquake receipt, merchant and F37 Red disagree"
        );
        let bomb_taken = changes.get(&pickaxe_cache::BOMB) == Some(&Cell::Empty);
        ensure!(
            (supports_octopus || !octopus_won)
                && changes.get(&octopus::SEAL) == octopus_won.then_some(&Cell::Empty)
                && self.stats.has_pickaxe == (pickaxe_taken && breach.is_none()),
            "Octopus, seal and carried Pickaxe do not agree"
        );
        ensure!(
            (breach.is_none() || (supports_pickaxe_cache && pickaxe_taken))
                && self.stats.has_bomb == (bomb_taken && self.bomb_use.is_none())
                && (self.bomb_use.is_none() || bomb_taken)
                && (!bomb_taken || quake_spent || breach == Some(pickaxe_cache::NORTHWEST))
                // The old merchant required East defeated; the new reverse route must prove its own earlier purchase.
                && (self.bomb_use.is_none() || breach == Some(pickaxe_cache::NORTHWEST) || transfer_era && new_claim && quake_spent),
            "Pickaxe breach, Bomb and inventory do not agree"
        );
        // A displaced wizard always leaves its authored anchor empty. A
        // defeated one leaves the same anchor and no live destination. Never
        // hydrate an arbitrary enemy ID or accept a second copy of the caster.
        let high_departed = empty(high::ANCHOR);
        let high_pinned = changes.get(&high::PIN) == Some(&Cell::Enemy(high::ID));
        let extended = transfer_era && new_claim;
        ensure!(
            (!high_departed || empty(high::GATE) || extended)
                && (!high_pinned || high_departed)
                && !(high_pinned && self.f47_highs.east.is_some())
                && (self.f47_highs.east.is_none() || high_departed)
                && (self.f47_highs.west.is_none() || empty(f47_passage::WEST))
                && (self.bomb_use.is_none()
                    || (high_departed && !high_pinned && self.f47_highs.east.is_none()))
                && (self.hero != high::APPROACH || high_departed || wearing_sacred || extended),
            "inconsistent High Wizard, yellow gate or Bomb history"
        );
        let yellow = empty(crate::game::wizard::NW_YELLOW);
        let blue = empty(crate::game::wizard::NW_BLUE);
        ensure!(
            extended || (!yellow || (high_departed && !high_pinned)) && (!blue || yellow),
            "F47 northwest gates must be reached and paid in order"
        );
        if high_pinned {
            ensure!(high::shift(&mut staged), "invalid High Wizard retreat");
        } else if self.bomb_use.is_some() {
            // Unlike a melee win, the original Bomb ignores the target's armor.
            staged.clear(high::ANCHOR);
        }
        staged.bomb_use = self.bomb_use;
        staged.pickaxe_breach = breach;
        if let Some(b) = breach {
            // Never seed a treasury: the ordinary reachability check must prove
            // the trip to this exact opening and every claimed prize behind it.
            staged.clear(b.wall);
        }
        if octopus_won {
            let enemy = octopus::contact(&baseline, octopus::CENTER).context("missing Octopus")?;
            ensure!(
                matches!(changes[&octopus::CENTER], Cell::Pickaxe | Cell::Empty)
                    && self.stats.attack > enemy.stats.defense,
                "invalid Octopus victory"
            );
            octopus::release(&mut staged);
        } else if !supports_octopus && octopus::covers(self.hero) && self.hero != octopus::CENTER {
            // Old boards had only a one-square blocker. Restore any of their
            // eight legal neighboring positions to the open southern approach.
            self.hero.at.row = 4;
        }
        staged.prison.restore(&mut staged, &empty);
        staged
            .passage
            .restore(&mut staged, crate::game::upper_thief::GREETING, &empty)?;
        LETTER_PASSAGE.restore(&mut staged, crate::game::letter_thief::GREETING, &empty)?;
        let jail = prison::Progress::project(
            &mut staged,
            max_floor >= 35,
            visited_dragon,
            self.dragon.is_some(),
            self.hero,
            &changes,
            &empty,
        )?;
        let shield_door = staged.guard_gates.silver_shield.door();
        staged.guard_gates.validate_wings(&empty)?;
        let red_cache = staged.guard_gates.red_cache.door();
        // Only the blue door leads into the NW guard room, even before the wall
        // revealed a key. Don't infer ownership from a player's mutable key counts.
        let inside_red_room =
            self.hero.floor == red_cache.floor && self.hero.at.col <= 2 && self.hero.at.row >= 8;
        if inside_red_room || staged.guard_gates.red_cache.any_defeated(&empty) {
            ensure!(
                empty(Location {
                    at: [1, 7].into(),
                    ..red_cache
                }),
                "closed red-cache entrance"
            );
        }
        let f49_lower = staged.guard_gates.f49_lower.door();
        let f49_upper = staged.guard_gates.f49_upper.door();
        for gate in staged.guard_gates.iter_mut() {
            if gate.door() != west_seal::SEAL
                && (!pre_shield || gate.door() != shield_door)
                && (supports_market || gate.door() != red_cache)
                && (!old_red_entry || gate.door() != f49_lower)
                && (upper_gate || gate.door() != f49_upper)
            {
                gate.restore(&mut staged.floors, &empty);
            }
        }
        staged
            .captain
            .restore(&mut staged.floors, self.captain, &empty, highest_floor)?;

        vampire::project(&mut staged, phase);
        // Derive the entire paired lock from the consumed trigger and the
        // actual guard cells. The general delta pass must match both seals.
        let vault_started = empty(knight_vault::TRIGGER);
        let vault_cleared = knight_vault::GUARDS.iter().all(|(g, _)| empty(*g));
        let side = empty(knight_vault::SIDE);
        if side || changes.contains_key(&knight_vault::REAR) {
            ensure!(side_era && side, "unearned Knight vault rear wall");
            let wall = match changes.get(&knight_vault::REAR) {
                Some(Cell::HiddenWall) => LetterWall::Hidden,
                Some(Cell::RevealedWall) => LetterWall::Revealed,
                _ => bail!("incorrect Knight vault rear wall"),
            };
            knight_vault::project_side(&mut staged, wall);
        }
        if vault_started {
            knight_vault::project(&mut staged, !vault_cleared);
        }
        // Empty corners are ordinary ground before the F34 event. Project all
        // five prizes first; a missing corner delta after release means that
        // key has been picked up, whereas the central wall always needs a delta.
        let cache_open = guard_cache::stage(&mut staged, &empty)?;
        let plate_sprung = empty(shield_trap::PLATE);
        if plate_sprung {
            shield_trap::project(&mut staged);
        }
        // Revisions from F36 v2 onward can spend the F31 bundle. Check inventory even
        // on an early visit, before a trip to F34 or the blue prison entrance.
        let supports_bundle = max_floor >= 37 || self.content == KEY_BUNDLE;
        let bundle_era = supports_bundle && highest_floor >= 31;
        let red_sold = changes.contains_key(&RED_KEY_MERCHANT);
        ensure!(
            red_sold == self.red_key_purchase.is_some()
                && (!red_sold || supports_red_merchant)
                && (self.red_key_purchase != Some(RedKeyPurchase::AfterVampireDoor)
                    || !phase.dormant()),
            "invalid red-key sale history"
        );
        staged.red_key_purchase = self.red_key_purchase;
        // Stable F40 states have the full original roster, or one released
        // stair and exactly twelve claimable prizes. No live charge is a slot.
        let won_gauntlet = changes.get(&gauntlet::CAPTAIN) == Some(&Cell::UpStair);
        if won_gauntlet {
            ensure!(
                empty(gauntlet::DOOR) && empty(gauntlet::PLATE),
                "unpaid Knight Captain formation"
            );
            gauntlet::project_victory(&mut staged);
        }
        let late_gem = 3 * i32::from(empty(f47_treasury::ATTACK));
        if empty(gauntlet::DOOR) {
            // HP may be lower after a paid retreat. Attack is monotone: an
            // impenetrable roster could never have been admitted even once.
            // Victory gems cannot retroactively pierce the enemies that yielded them.
            let power_at_payment = self.stats.attack
                - late_gem
                - gauntlet::ROSTER
                    .iter()
                    .filter(|(s, _)| {
                        won_gauntlet && gauntlet::prize(*s) == Some(ItemKind::RED_GEM) && empty(*s)
                    })
                    .count() as i32
                    * 3;
            for (s, _) in gauntlet::ROSTER {
                let Some(Tile::Enemy(e)) = baseline.floor(40).get(s.at) else {
                    bail!("missing Knight Captain roster")
                };
                ensure!(
                    power_at_payment > e.stats.defense,
                    "undamageable Knight Captain formation"
                );
            }
        }
        // The encounter has only two stable boards. Its projected actors never exist in saves.
        let farewell = empty(crate::game::farewell::PLATE);
        ensure!(
            farewell == empty(crate::game::farewell::CAPTAIN),
            "partial F42 Captain farewell"
        );
        ensure!(
            !north_claimed || (won_gauntlet && farewell && empty(foothold::NORTH_KNIGHT)),
            "F42 north room requires the F40 stair, the farewell and the defeated Black Knight"
        );
        ensure!(
            !west_claimed || (won_gauntlet && farewell && empty(foothold::WEST_DOOR)),
            "F42 west supplies require the F40 stair, the farewell and the paid yellow door"
        );
        ensure!(
            !west_prizes || empty(foothold::WEST_BAT),
            "F42 west supplies are behind the living Vampire Bat"
        );
        ensure!(
            !east_claimed || (won_gauntlet && farewell && empty(east_wing::GATE)),
            "F42 east wing requires the F40 stair, Captain farewell and paid Yellow"
        );
        if bottom_claimed {
            // The only approach crosses every original west pickup, ending
            // at the large potion directly above the second Bat.
            ensure!(
                won_gauntlet
                    && farewell
                    && empty(foothold::WEST_DOOR)
                    && empty(foothold::WEST_BAT)
                    && (0..=2).all(|x| empty(Location {
                        floor: 42,
                        at: [x, 2].into()
                    })),
                "F42 bottom cache requires the cleared western supply corridor"
            );
            ensure!(
                !bottom_prizes || empty(foothold::BOTTOM_BAT),
                "F42 bottom cache is behind the living Vampire Bat"
            );
        }
        if farewell {
            crate::game::farewell::complete(&mut staged);
        }
        let early_blue_sold = changes.contains_key(&EARLY_BLUE_MERCHANT);
        let early_yellow_sold = changes.contains_key(&EARLY_YELLOW_MERCHANT);
        // Once a shop approach has been opened, removing its receipt must not
        // turn the same five keys into a new unsold offer (including on v7).
        let f7_market = early_yellow_sold
            || [[4, 6], [6, 6]].into_iter().any(|at| {
                empty(Location {
                    at: at.into(),
                    ..EARLY_YELLOW_MERCHANT
                })
            });
        let initial_yellow =
            (highest_floor >= 34 || bundle_era || red_sold || f7_market || early_blue_sold)
                .then(|| yellow_on_board(&staged));
        let treasury_sources =
            empty(master_key::BLUE).then(|| master_key::Sources::from_projection(&staged));
        let knight_collected = empty(knight_vault::SWORD);
        let Some(&Tile::Item(ItemKind::Weapon {
            attack_bonus: knight_bonus,
            ..
        })) = baseline.floor(33).get(knight_vault::SWORD.at)
        else {
            bail!("missing Knight Sword");
        };
        // Projection produces the maximal board for the requested story phase.
        // A cell must match exactly, or be an ordinary consumed pickup, door or
        // defeated enemy. Even a valid enemy ID cannot be moved to another cell.
        let shield_reachable = !pre_shield
            && staged
                .floor(shield_door.floor)
                .get(shield_door.at)
                .is_none();
        let sword_reachable = staged.guard_gates.silver_sword.iter().all(|g| {
            let door = g.door();
            staged.floor(door.floor).get(door.at).is_none()
        });
        let mut shield_collected = false;
        let mut iron_shield_collected = false;
        let mut earned_defense = if took_jade_shield || took_sacred_shield {
            3 * i32::from(empty(f47_treasury::DEFENSE))
        } else {
            0
        };
        let mut sword_collected = false;
        let mut iron_collected = false;
        for site in board_cells(&baseline) {
            let expected = staged.floor(site.floor).get(site.at);
            let matches = match changes.get(&site) {
                Some(&value) => Cell::from_tile(expected) == Some(value),
                None => expected == baseline.floor(site.floor).get(site.at),
            };
            if matches {
                continue;
            }
            if (site == f47_passage::WEST && self.f47_highs.west.is_some())
                || (site == high::ANCHOR && self.f47_highs.east.is_some())
            {
                ensure!(
                    cell(site) == Some(Cell::Empty),
                    "F47 displaced High did not leave its anchor"
                );
                staged.clear(site);
                continue;
            }
            // Keep these rooms solid until their outside approaches have been proven below.
            if site == GATE
                || f43_high::rail(site)
                || site == super::f43_link::LINK
                || f47_treasury::inside(site)
                || f48_chamber::inside(site)
                || north_room::inside(site)
                || west_attack::target(site)
                || west_seal::staged_cell(site)
            {
                continue;
            }
            if notepad::SITES.iter().any(|(landmark, _)| *landmark == site) {
                ensure!(empty(site), "invalid Notepad landmark receipt");
                continue; // Leave each target solid until the independent approach is proven.
            }
            if down_flyer::KEYS.contains(&site)
                || site == down_flyer::NORTHEAST_POTION
                || northwest::inside(site)
                || southeast::inside(site)
                || inner_east::inside(site)
            {
                ensure!(empty(site), "invalid F41 wing delta");
                continue; // Keep each original target solid until its own approach is proven below.
            }
            if site == GIVER {
                ensure!(empty(site), "invalid F3 Handbook receipt");
                continue; // Keep him solid until the original approach has been proven.
            }
            if captives::SITES.contains(&site) {
                ensure!(
                    captives_era && empty(site),
                    "invalid captive reward era or delta"
                );
                continue; // Require both ordinary approaches before removing either actor.
            }
            if site == gauntlet::PLATE
                || site == gauntlet::CAPTAIN
                || gauntlet::prize(site).is_some()
            {
                ensure!(
                    won_gauntlet && gauntlet::prize(site).is_some() && empty(site),
                    "incorrect Knight Captain formation or reward at {site:?}"
                );
                staged.clear(site);
                continue;
            }
            if site == shield_trap::WALL || site == shield_trap::PLATE {
                bail!("incorrect Knight Shield pressure plate at {site:?}");
            }
            if [
                knight_vault::TRIGGER,
                knight_vault::SIDE,
                knight_vault::REAR,
            ]
            .contains(&site)
                || knight_vault::SEALS.contains(&site)
            {
                bail!("incorrect Knight Sword vault lock at {site:?}");
            }
            if vampire::owns(site) {
                // Exact projected boss, formation, trigger and locks are mandatory.
                // Only a genuine victory creates pickups that may later disappear.
                ensure!(
                    phase == vampire::Phase::Complete
                        && vampire::reward(site.at).is_some()
                        && empty(site),
                    "incorrect Vampire chapter cell at {site:?}"
                );
                staged.clear(site);
                continue;
            }
            if site == earthquake::COUNTER {
                ensure!(
                    quake_era && (extended || yellow && high_departed && !high_pinned),
                    "unearned F47 scroll"
                );
                match changes.get(&site) {
                    Some(Cell::EarthquakeTip) => {
                        staged.set(site, Tile::Story(StoryBeat::EarthquakeTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F47 scroll merchant stage"),
                }
                continue;
            }
            if site == holy_water::SITE {
                match changes.get(&site) {
                    Some(Cell::HolyWaterGift) => {
                        staged.set(site, Tile::Story(StoryBeat::HolyWaterGift))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid Holy Water giver stage"),
                }
                continue;
            }
            if site == RED_KEY_MERCHANT {
                match changes.get(&site) {
                    Some(Cell::RedKeyTip) => staged.set(site, Tile::Story(StoryBeat::RedKeyTip)),
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid red-key merchant stage"),
                }
                continue;
            }
            if site == HEALING_MERCHANT {
                match changes.get(&site) {
                    Some(Cell::HealingTip) => staged.set(site, Tile::Story(StoryBeat::HealingTip)),
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F45 merchant stage"),
                }
                continue;
            }
            if site == EARLY_BLUE_MERCHANT {
                match changes.get(&site) {
                    Some(Cell::EarlyBlueKeyTip) => {
                        staged.set(site, Tile::Story(StoryBeat::EarlyBlueKeyTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F6 merchant stage"),
                }
                continue;
            }
            if site == EARLY_YELLOW_MERCHANT {
                match changes.get(&site) {
                    Some(Cell::EarlyYellowKeyTip) => {
                        staged.set(site, Tile::Story(StoryBeat::EarlyYellowKeyTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F7 merchant stage"),
                }
                continue;
            }
            if site == YELLOW_KEY_MERCHANT {
                match changes.get(&site) {
                    Some(Cell::YellowKeyTip) => {
                        staged.set(site, Tile::Story(StoryBeat::YellowKeyTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F38 merchant stage"),
                }
                continue;
            }
            if site == LATE_BLUE_MERCHANT {
                ensure!(
                    supports_late_blue_trade,
                    "F39 merchant was inactive in this revision"
                );
                match changes.get(&site) {
                    Some(Cell::LateBlueKeyTip) => {
                        staged.set(site, Tile::Story(StoryBeat::LateBlueKeyTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid F39 merchant stage"),
                }
                continue;
            }
            if site == BUNDLE_MERCHANT {
                ensure!(supports_bundle, "key bundle was not sold in this revision");
                match changes.get(&site) {
                    Some(Cell::KeyBundleTip) => {
                        staged.set(site, Tile::Story(StoryBeat::KeyBundleTip))
                    }
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid key bundle stage"),
                }
                continue;
            }
            if site == BLUE_KEY_MERCHANT {
                ensure!(
                    supports_market,
                    "blue-key merchant was inactive in this revision"
                );
                // The southeast shop can be reached through either corridor, not just
                // the bottom yellow door used by a particular walkthrough.
                ensure!(
                    [[7, 0], [8, 2]].into_iter().any(|at| empty(Location {
                        at: at.into(),
                        ..site
                    })),
                    "merchant outside reach"
                );
                match changes.get(&site) {
                    Some(Cell::MerchantTip) => staged.set(site, Tile::Story(StoryBeat::BlueKeyTip)),
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid blue-key merchant stage"),
                }
                continue;
            }
            // The old foothold had a non-spending blue seal. Reject old-header
            // snapshots that claim to have cleared it (or its concealed relic).
            if !supports_cross && site.floor == 19 && site.at == [5, 4].into() {
                bail!("Cross chamber was sealed in this revision");
            }
            if expected == Some(&Tile::ConcealedItem(ItemKind::Cross)) {
                ensure!(supports_cross, "Cross was concealed in this revision");
                match changes.get(&site) {
                    Some(Cell::Cross) => staged.set(site, Tile::Item(ItemKind::Cross)),
                    Some(Cell::Empty) => staged.clear(site),
                    _ => bail!("invalid Cross chamber tile"),
                }
                continue;
            }
            if expected == Some(&Tile::LetterWall(LetterWall::Hidden)) {
                ensure!(
                    changes.get(&site) == Some(&Cell::RevealedWall),
                    "hidden letters may only become solid walls"
                );
                staged.set(site, Tile::LetterWall(LetterWall::Revealed));
                continue;
            }
            // F3 capture resets stats. Late shields still require the earned
            // defense floor; an F28 exchange cannot spend through that proof.
            if (took_jade_shield || took_sacred_shield) && site.floor >= 4 && empty(site) {
                earned_defense += match expected {
                    Some(Tile::Item(
                        ItemKind::Shield { defense_bonus, .. }
                        | ItemKind::DefenseGem(defense_bonus),
                    )) => *defense_bonus,
                    _ => 0,
                };
            }
            let removable = match expected {
                Some(Tile::Lava) => freeze::supports(site.floor),
                Some(Tile::Item(ItemKind::Weapon {
                    kind: Weapon::SacredSword,
                    ..
                })) => site == freeze::SWORD && self.stats.weapon.is_some(),
                Some(Tile::Enemy(e)) => {
                    // Retain enough attack to explain earned kills, even after F28.
                    // The Cross multiplies penetrating damage, not armor penetration.
                    if late_thief::GUARDS.contains(&site)
                        || (site.floor == 19 && e.id == 14)
                        || matches!(site.floor, 31..=43)
                        || crate::game::wizard::has_authored_board(site.floor)
                    {
                        // The sword beyond these guards cannot retroactively make
                        // the hero strong enough to defeat them.
                        let attack = if knight_collected
                            && !side
                            && knight_vault::GUARDS.contains(&(site, e.id))
                        {
                            self.stats.attack - knight_bonus
                        } else if site == high::ANCHOR && !extended {
                            // This High is on the only way to F48. The Bomb
                            // and Jade need the same single-use Pickaxe.
                            self.stats.attack
                                - late_gem
                                - i32::from(jade_taken) * pickaxe_cache::JADE_BONUS
                        } else if site.floor == 49 {
                            // These mandatory Knights stood before the boss and all its prizes.
                            self.stats.attack - court.map_or(0, demon::Stable::attack_gain)
                        } else {
                            self.stats.attack
                        };
                        ensure!(attack > e.stats.defense, "undamageable chamber guard");
                    }
                    staged.captain.contact(site, e.id).is_none()
                }
                Some(Tile::Item(ItemKind::Shield {
                    kind: Shield::SacredShield,
                    defense_bonus,
                })) => {
                    site == flyer::SHIELD
                        && took_sacred_shield
                        && self.stats.shield.is_some()
                        && *defense_bonus == 100
                }
                Some(Tile::Item(ItemKind::Shield {
                    kind: Shield::JadeShield,
                    defense_bonus,
                })) => {
                    site == foothold::JADE_SHIELD
                        && took_jade_shield
                        && self.stats.shield.is_some()
                        && *defense_bonus == 50
                }
                Some(Tile::Item(ItemKind::Shield {
                    kind: Shield::IronShield,
                    ..
                })) => {
                    iron_shield_collected = true;
                    true
                }
                Some(Tile::Item(ItemKind::Shield {
                    kind: Shield::KnightShield,
                    defense_bonus,
                })) => {
                    site == shield_trap::SHIELD
                        && self.stats.shield.is_some()
                        && self.stats.defense >= *defense_bonus
                }
                Some(Tile::Item(ItemKind::Shield {
                    kind: Shield::SilverShield,
                    ..
                })) => {
                    shield_collected = true;
                    shield_reachable
                }
                Some(Tile::Item(ItemKind::Weapon {
                    kind: Weapon::IronSword,
                    ..
                })) => {
                    iron_collected = true;
                    true
                }
                Some(Tile::Item(ItemKind::Weapon {
                    kind: Weapon::JadeSword,
                    attack_bonus,
                })) => {
                    site == pickaxe_cache::SWORD
                        && jade_taken
                        && self.stats.weapon.is_some()
                        && self.stats.attack >= *attack_bonus
                }
                Some(Tile::Item(ItemKind::Weapon {
                    kind: Weapon::SilverSword,
                    ..
                })) => {
                    sword_collected = true;
                    sword_reachable
                }
                Some(Tile::Item(ItemKind::Weapon {
                    kind: Weapon::KnightSword,
                    ..
                })) => {
                    site == knight_vault::SWORD
                        && (vault_started && vault_cleared
                            || side && self.stats.attack > knight_bonus)
                        && self.stats.weapon.is_some()
                }
                // A completed charge leaves a single empty trigger. No saved
                // phase or temporary actor is needed for this event.
                Some(Tile::Story(StoryBeat::KnightCharge)) => {
                    site == knight_captain::TRIGGER
                        && phase == vampire::Phase::Complete
                        && self.stats.attack > staged.knight_captain.enemy.stats.defense
                }
                // Upper guides require the Vampire victory; F18 needs an open approach.
                Some(Tile::Story(
                    StoryBeat::LetterHint
                    | StoryBeat::ArchmageHint
                    | StoryBeat::ReadinessHint
                    | StoryBeat::SwordsmanHint
                    | StoryBeat::MovementHint
                    | StoryBeat::EarthquakeHint
                    | StoryBeat::ClockHint
                    | StoryBeat::WizardHint,
                )) => phase == vampire::Phase::Complete,
                Some(Tile::Story(StoryBeat::StoneManHint)) => {
                    site == STONE_MAN_GUIDE
                        && [[3, 10], [0, 8]].into_iter().any(|at| {
                            empty(Location {
                                at: at.into(),
                                ..site
                            })
                        })
                }
                Some(Tile::Item(_) | Tile::Door(_) | Tile::SecretDoor) => true,
                _ => false,
            };
            if !removable || !empty(site) {
                bail!("cell does not match the chapter at {site:?}");
            }
            // Neither a claimed Knight nor the Jade pickup may seed its own route.
            if !f43_knights::KNIGHTS.contains(&site) && site != foothold::JADE_SHIELD {
                staged.clear(site);
            }
        }
        let staged_f43 = self.cells.iter().any(|d| d.site.floor == 43);
        if staged_f43 {
            // Certify older openings with the new crossing still solid, so that a
            // south-first displacement and an otherwise unrooted link cannot
            // prove one another. The witnessed crossing may then enable later claims.
            super::f43_link::advance(&mut staged, empty, self.stats.attack)?;
            west_high.restore(&mut staged, empty(GATE), self.stats.attack)?;
            super::f43_link::advance(&mut staged, empty, self.stats.attack)?;
            ensure!(
                f43_knights::KNIGHTS
                    .into_iter()
                    .chain([foothold::JADE_SHIELD, super::f43_link::LINK])
                    .all(|s| !empty(s) || staged.floor(43).get(s.at).is_none()),
                "unrooted F43 northern Knight, Jade Shield, or center link"
            );
        }
        // The new west room and Flyer are still solid. Certify the old southeast
        // payments and east roster before they can witness any western receipt.
        ensure!(
            !southeast_claimed
                || (empty(SOUTHEAST_GATE)
                    && staged
                        .ordinary_berths(SOUTHEAST_GATE)
                        .any(|s| s.at == [10, 3].into())),
            "F45 southeast pocket without its rooted Yellow door"
        );
        ensure!(
            !seal_claim
                || (empty(east_seal::YELLOW)
                    && east_seal::rooted(&staged)
                    && empty(east_seal::SEAL) == east_seal::GUARDS.iter().all(|&s| empty(s))),
            "F45 east seal requires two rooted payments and both guard victories"
        );
        west_seal::restore(&mut staged, &empty, self.stats.attack)?;
        // The eight shelf actors are still solid. They can use certified outside
        // payments and seals, never supply a face for those earlier events.
        if defense_claimed || attack_claimed || lower_knight_claimed {
            west_attack::restore(&mut staged, empty, self.stats.attack)?;
            if took_jade_shield || took_sacred_shield {
                earned_defense += 3 * west_attack::DEFENSE
                    .into_iter()
                    .filter(|&s| empty(s))
                    .count() as i32;
            }
        }
        captives::restore(
            &mut staged,
            &baseline,
            captives::SITES.map(&empty),
            self.prison_blessing,
            self.stats,
        )?;
        freeze::validate(
            freeze::FLOOR,
            baseline.floor(freeze::FLOOR),
            staged.floor(freeze::FLOOR),
            self.hero,
            admits_thaw,
        )?;
        let f26 = staged.floor(puppet::FLOOR);
        let seen = freeze::validate(
            puppet::FLOOR,
            baseline.floor(puppet::FLOOR),
            f26,
            self.hero,
            puppet_era && admits_thaw,
        )?;
        puppet::validate(f26, &seen, puppet_era, self.plot18)?;
        staged.plot18 = self.plot18;
        if staged.plot18 == Some(CorridorReady) {
            portal_corridor::project(&mut staged);
        }
        if let Some(won) = self.dragon {
            let enemy = dragon::live(&baseline).context("missing Dragon")?;
            ensure!(
                // The Dragon must have been damageable *before* its charm led to this sword.
                self.stats.attack - if sacred_taken { freeze::BONUS } else { 0 }
                    > enemy.stats.defense,
                "undamageable Dragon victory"
            );
            dragon::release(&mut staged, won);
        }
        clock::restore(&mut staged, self.clock)?;
        let f41_keys_taken = down_flyer::KEYS.map(empty);
        if wing_history {
            down_flyer::history::restore(
                &mut staged,
                &baseline,
                self.down_flyer,
                self.wing_body,
                self.visited_f42,
                &self.stats,
                self.hero,
                empty,
                |p| self.master_key.as_ref().is_some_and(|u| u.opened(p)),
            )?;
        } else {
            down_flyer::restore(&mut staged, self.down_flyer, self.visited_f42, &self.stats)?;
            // Prove the single-berth leaf while both wing keys are still solid.
            // Clearing this dead end never connects two previously separate cells.
            if northeast_potion_claim {
                ensure!(
                    empty(down_flyer::NORTHEAST_POTION),
                    "F41 northeast potion not collected"
                );
                down_flyer::restore_potion(&mut staged)?;
            }
            down_flyer::restore_keys(&mut staged, f41_keys_taken)?;
            // Neither the leaf nor its paid door can authenticate the West High, cut or keys.
            if northwest_claim {
                ensure!(
                    !northwest::inside(self.hero) || empty(self.hero),
                    "uncleared F41 northwest footing"
                );
                northwest::restore(
                    &mut staged,
                    empty(northwest::GATE),
                    empty(northwest::POTION),
                )?;
            }
        }
        if bat_cache_claim {
            southeast::restore(&mut staged, empty, self.stats.attack)?;
        }
        if outer_claim {
            // Only the paid prefix can be empty. The outside mouth is a dead-end
            // branch point, not a root: prove it *after* the real High/cut projection.
            let cleared = magic_guard::OUTER_CACHE.map(empty);
            ensure!(
                cleared[0]
                    && cleared.windows(2).all(|pair| !pair[1] || pair[0])
                    && (!magic_guard::outer_cache(self.hero) || empty(self.hero))
                    && down_flyer::may_touch(
                        &staged,
                        magic_guard::OUTER_MOUTH,
                        crate::game::TurnRules::STANDARD
                    ),
                "F41 outer cache requires its rooted mouth and paid Yellow doors in order"
            );
        }
        if inner_claim {
            inner_east::restore(&mut staged, empty, self.stats.attack, self.hero)?;
            if empty(inner_east::GEM) {
                let Some(Tile::Item(ItemKind::DefenseGem(bonus))) =
                    baseline.floor(41).get(inner_east::GEM.at)
                else {
                    bail!("missing F41 inner defense gem");
                };
                earned_defense += bonus;
            }
        }
        if spent_down {
            // Down Flyer restoration already proves the real F41 pickup route.
            // F0 is not a stair/search root for any other floor or receipt.
            ensure!(
                lucky_coin::route(&staged)
                    && (self.hero.floor != 0 || staged.rooted_ground(lucky_coin::ENTRY, self.hero))
                    && (!self.stats.has_lucky_coin
                        || staged.rooted_ground(lucky_coin::ENTRY, lucky_coin::ITEM)),
                "unreachable F0 room or coin"
            );
        }
        staged.flyer = self.flyer;
        if self.flyer == Some(flyer::Flyer::Spent) {
            // Attack never falls after F3. Current HP, unlike attack, may have
            // fallen after a voluntary early exit; never demand a refund/replay.
            let mut remaining = Vec::new();
            for guard in flyer::GUARDS {
                let Some(Tile::Enemy(original)) = baseline.floor(guard.floor).get(guard.at) else {
                    bail!("missing original Elite Guard")
                };
                ensure!(
                    self.stats.attack > original.stats.defense,
                    "Up Flyer spent before Elite armor could be pierced"
                );
                if let Some(Tile::Enemy(enemy)) = staged.floor(guard.floor).get(guard.at) {
                    remaining.push(enemy);
                }
            }
            ensure!(
                self.hero.floor != flyer::FLOOR
                    || (crate::game::combat::survive_formation(
                        &self.stats,
                        remaining.iter().copied()
                    )
                    .is_ok()
                        && crate::game::combat::rewards_fit(&self.stats, remaining)),
                "unfunded F44 combat or reward"
            );
        }
        staged.earthquake = self.earthquake;
        if quake_spent {
            earthquake::open_masonry(&mut staged);
        }
        // First prove and apply the ordinary guard/door deltas. Only then may
        // the summoned actors and their separate temporary seal occupy those cells.
        if let Some(court) = court {
            demon::restore(&mut staged, court, &self.stats)?;
        }
        if let Some(a) = self.archmage {
            a.restore(&mut staged, self.stats.attack)?;
        }
        ensure!(
            staged.letter_passage_closed() || staged.all_letters_revealed(),
            "the thief opened the passage before all the wall letters were revealed"
        );
        ensure!(
            !(took_jade_shield || took_sacred_shield)
                || (self.stats.defense
                    >= earned_defense + court.map_or(0, demon::Stable::defense_gain)
                    && (self.stats.shield != Some(Shield::IronShield) || iron_shield_collected)),
            "defense or equipped armor does not match collected shields"
        );
        ensure!(
            self.stats.shield != Some(Shield::KnightShield) || empty(shield_trap::SHIELD),
            "equipped Knight Shield has not been collected"
        );
        ensure!(
            self.stats.shield != Some(Shield::SilverShield) || shield_collected,
            "equipped silver shield has not been collected"
        );
        ensure!(
            !(jade_taken || sacred_taken)
                || self.stats.weapon != Some(Weapon::IronSword)
                || iron_collected,
            "equipped iron sword has not been collected"
        );
        ensure!(
            water.is_none() || foothold::holy_water_reachable(&staged),
            "Holy Water giver could not be approached from the F16 entry"
        );
        ensure!(
            !supports_jade || !pickaxe_taken || foothold::pickaxe_reachable(&staged),
            "Pickaxe could not have been collected through the F14-15 approach"
        );
        ensure!(
            self.stats.weapon != Some(Weapon::SilverSword) || sword_collected,
            "equipped silver sword has not been collected"
        );
        ensure!(
            self.stats.weapon != Some(Weapon::KnightSword) || knight_collected,
            "equipped Knight Sword has not been collected"
        );
        ensure!(
            self.stats.has_cross == staged.floor(19).get([5, 8].into()).is_none(),
            "Cross possession and its pickup disagree"
        );
        if red_sold {
            ensure!(
                foothold::red_merchant_reachable(&staged),
                "unreachable red-key merchant"
            );
        }
        if self.earthquake.is_some() {
            ensure!(
                won_gauntlet
                    && farewell
                    && (extended && f47_passage::upstream(&staged)
                        || foothold::merchant_reachable(
                            &staged,
                            earthquake::COUNTER,
                            Location {
                                floor: 46,
                                at: [10, 0].into()
                            }
                        )),
                "unreachable F47 scroll merchant"
            );
        }
        if !phase.dormant() || (supports_red_merchant && highest_floor >= RED_KEY_MERCHANT.floor) {
            validate_red_balance(
                &baseline,
                &staged,
                self.stats.red_keys,
                court.map_or(0, demon::Stable::red),
            )?;
        }
        ensure!(
            !changes.contains_key(&YELLOW_KEY_MERCHANT)
                || foothold::merchant_reachable(
                    &staged,
                    YELLOW_KEY_MERCHANT,
                    Location {
                        floor: 37,
                        at: [0, 10].into()
                    }
                ),
            "unreachable F38 yellow-key merchant"
        );
        ensure!(
            !changes.contains_key(&HEALING_MERCHANT)
                || foothold::merchant_reachable(
                    &staged,
                    HEALING_MERCHANT,
                    Location {
                        floor: 43,
                        at: [0, 0].into()
                    }
                ),
            "unreachable F45 healing merchant"
        );
        // With the link held shut, certify the paying side from F42, not
        // the saved pose or a return from F45. Only that witnessed side
        // can replace the old entrance proof for the *opposite* room.
        let link_paid = empty(super::f43_link::LINK);
        let roots = if link_paid {
            super::f43_link::approaches(&staged)
        } else {
            Default::default()
        };
        ensure!(
            !link_paid || roots.west || roots.east,
            "F43 link has no rooted payer"
        );
        ensure!(
            !rim_claimed || empty(foothold::F43_RIM_GATE) || roots.west,
            "F43 east rim reached without a paid approach"
        );
        ensure!(
            !center_claimed || empty(foothold::F43_CENTER_GATE) || roots.east,
            "F43 center cache reached without a paid approach"
        );
        // Block the lower door during the flood: only a walk from the original
        // F47 up-stair landing through the cleared upper gallery can prove payment.
        // The normal rooted flood below also checks every prize/pose past the Knight.
        ensure!(
            !lower_west_claimed
                || (empty(WEST_YELLOW)
                    && empty(WEST_APPRENTICE)
                    && empty(LOWER_WEST_GATE)
                    && staged
                        .ordinary_berths(LOWER_WEST_GATE)
                        .any(|s| s.at == [3, 3].into())
                    && (empty(LOWER_WEST_KNIGHT) || !behind_lower_knight)),
            "F48 lower west cache requires both paid Yellows, the cleared gallery and its own guard"
        );
        if wizard_room_claim {
            north_room::restore(
                &mut staged,
                self.f46_northwest_high,
                north_room::ROLES.map(empty),
                self.master_key
                    .as_ref()
                    .is_some_and(|u| u.opened(north_room::SOUTH)),
                self.hero,
                &self.stats,
            )?;
        }
        self.f47_highs.place(&mut staged, &baseline)?;
        // F47 must see the already-proved real F46 crossing, including its live High.
        if treasury_claim {
            f47_treasury::project(&mut staged, empty, |s| {
                changes.get(&s) == Some(&Cell::Enemy(high::ID))
            })?;
        }
        if room_claim {
            f48_chamber::restore(
                &mut staged,
                |s| cell(s) == Some(Cell::Empty),
                |s| cell(s) == Some(Cell::Enemy(high::ID)),
                self.hero,
                &self.stats,
                took_sacred_shield,
            )?;
        }
        for (site, _) in notepad::SITES {
            if empty(site) {
                ensure!(
                    staged.prison.escaped(&staged) && staged.ordinary_berths(site).next().is_some(),
                    "Notepad landmark before escape or ordinary approach: {site:?}"
                );
                staged.clear(site);
            }
        }
        if ward_claimed || symmetry_claimed || connector_claimed {
            super::f46_passage::restore(&staged, self.master_key.as_ref(), self.hero, empty)?;
        }
        // Never infer notes from vanished speakers: any of them could have left
        // before the player picked up the pad (or before that note was supported).
        let journal = if ordered_journal {
            self.journal.take().unwrap_or_default()
        } else {
            let mut legacy = Journal::default();
            if matches!(self.f4_guard_note, Some(GuardNote::First)) {
                legacy.record(Note::F4GuardDoors);
            }
            if legacy_f6 {
                legacy.record(Note::F6ElderTrading);
            }
            if matches!(self.f4_guard_note, Some(GuardNote::AfterF6)) {
                ensure!(legacy_f6, "F4 note after an unrecorded F6 note");
                legacy.record(Note::F4GuardDoors);
            }
            legacy
        };
        for note in journal.entries() {
            ensure!(
                f48_room_era || note != Note::F48DiceSeal,
                "F48 northwest advice before its revision"
            );
            ensure!(
                f46_elder_era || note != Note::F46Symmetry,
                "F46 symmetry note before its revision"
            );
            ensure!(
                f33_elder_era || note != Note::F33SlowDown,
                "F33 elder note before its revision"
            );
            ensure!(
                f16_west_elder || note != Note::F16HiddenRedKeys,
                "F16 west elder note before its revision"
            );
            ensure!(
                f7_merchant_note || note != Note::F7MerchantDefense,
                "F7 merchant note before its revision"
            );
            ensure!(
                empty(notepad::ITEM)
                    && (empty(note.speaker())
                        || note == Note::F48DiceSeal
                            && cell(note.speaker()) == Some(Cell::Enemy(high::ID))),
                "recorded advice without Notepad or actual speaker departure"
            );
        }
        staged.journal = journal;
        if empty(GIVER) {
            ensure!(
                staged.prison.escaped(&staged) && staged.handbook_berths().next().is_some(),
                "F3 Handbook before escape or ordinary giver approach"
            );
            staged.clear(GIVER);
        }
        // Both original approach tiles connect to this east berth without ever
        // stepping through the merchant, even after he leaves.
        ensure!(
            !early_blue_sold
                || staged.early_shop_ground(
                    EARLY_BLUE_MERCHANT,
                    Location {
                        at: [8, 7].into(),
                        ..EARLY_BLUE_MERCHANT
                    }
                ),
            "unreachable F6 blue-key merchant"
        );
        // The three original berths all connect on open ground at (5,9),
        // independently of which of the two original shop doors was paid.
        ensure!(
            !early_yellow_sold
                || staged.early_shop_ground(
                    EARLY_YELLOW_MERCHANT,
                    Location {
                        at: [5, 9].into(),
                        ..EARLY_YELLOW_MERCHANT
                    }
                ),
            "unreachable F7 yellow-key merchant"
        );
        master_key::restore_room(&staged, &baseline, self.hero, self.stats.attack)?;
        master_key::restore_use(&mut staged, &baseline, self.master_key.take(), &self.stats)?;
        let mut f47_yellow = None;
        if let Some(initial) = initial_yellow {
            let sales: i64 = [
                (EARLY_YELLOW_MERCHANT, EARLY_YELLOWS),
                (BUNDLE_MERCHANT, BUNDLE_YELLOWS),
                (YELLOW_KEY_MERCHANT, YELLOW_KEYS),
            ]
            .into_iter()
            .filter(|(site, _)| changes.contains_key(site))
            .map(|(_, keys)| i64::from(keys))
            .sum();
            let refunds = empty(inner_east::GATE)
                .then(|| inner_east::KEYS.into_iter().filter(|&k| empty(k)).count() as i64);
            f47_yellow = Some(YellowFunding::from_projection(
                initial,
                yellow_on_board(&staged),
                sales,
                FreeYellows {
                    clock: self.clock,
                    artifact: staged
                        .master_key
                        .as_ref()
                        .map_or(0, |u| u.doors.len() as i64),
                },
                refunds,
                empty(f47_treasury::YELLOW_KEY),
                self.stats.yellow_keys,
            )?);
        }
        let upper_history = matches!(self.hero.floor, 48 | 49)
            || changes.keys().any(|s| matches!(s.floor, 48 | 49))
            || court.is_some();
        if highest_floor >= 19 {
            let mut reachable = foothold::reachable(&staged, self.hero, &self.stats, max_floor)?;
            if extended && upper_history && reachable.contains(&f47_passage::ENTRY) {
                // An actual historical ascent is certified below from the earlier lower
                // landing. A newly occupied old berth is not a retroactive obstruction.
                reachable.extend(foothold::walkable(
                    &staged,
                    Location {
                        floor: 48,
                        at: [10, 1].into(),
                    },
                    48..=49,
                    true,
                    None,
                ));
            }
            if side
                && knight_collected
                && !foothold::west_before_sword(
                    &staged,
                    &baseline,
                    self.stats.attack - knight_bonus,
                )
            {
                ensure!(
                    vault_started && vault_cleared,
                    "Knight Sword cannot fund its own western approach"
                );
                // East contact after clearing the old northern route cannot retroactively
                // pay for those fights with the Sword they guarded.
                for (g, _) in knight_vault::GUARDS {
                    let Some(Tile::Enemy(e)) = baseline.floor(33).get(g.at) else {
                        unreachable!()
                    };
                    ensure!(
                        self.stats.attack - knight_bonus > e.stats.defense,
                        "Knight Sword cannot fund its own northern guards"
                    );
                }
            }
            if east_claimed {
                let local =
                    foothold::walkable(&staged, crate::game::farewell::ENTRY, 42..=42, false, None);
                ensure!(
                    reachable.contains(&crate::game::farewell::ENTRY)
                        && std::iter::once(self.hero)
                            .chain(changes.keys().copied())
                            .filter(|&s| east_wing::inside(s))
                            .all(|s| local.contains(&s)),
                    "unreachable F42 east-wing pose or receipt"
                );
            }
            ensure!(
                !visited_dragon || reachable.contains(&late_thief::ENTRY),
                "late thief before the first possible F35 arrival"
            );
            if let Some(won) = self.dragon {
                // The rooted entry and unobstructed middle approach exist on the
                // original board; do not seed a pocket behind the Dragon or its seal.
                ensure!(
                    reachable.contains(&dragon::MOUTH)
                        && dragon::PRIZES
                            .iter()
                            .enumerate()
                            .all(|(i, (s, _))| !won.has(i) || reachable.contains(s)),
                    "unreachable Dragon approach or claimed prize"
                );
            }
            if let Some(r) = self.archmage {
                ensure!(
                    reachable.contains(&archmage::DOOR)
                        && (r.phase == archmage::Phase::Paid
                            || reachable.contains(&archmage::WARNING))
                        && (!matches!(r.phase, archmage::Phase::Defeated { .. })
                            || reachable.contains(&archmage::BOSS))
                        && r.claims()
                            .iter()
                            .zip(archmage::PRIZES)
                            .all(|(d, s)| d.is_none() || reachable.contains(&s)),
                    "unreachable F25 chamber or claimed Red"
                );
            }
            ensure!(
                staged.plot18 != Some(CorridorReady) || reachable.contains(&portal_corridor::ENTRY),
                "F24 corridor before its reachable entry"
            );
            if let Some(phase) = self.finale {
                ensure!(
                    reachable.contains(&finale::MOUTH)
                        && staged.floor(24).get(portal_corridor::DOOR.at).is_none(),
                    "final chamber before the paid F24 approach"
                );
                finale::restore(&mut staged, phase, self.hero, &self.stats)?;
            }
            let trapped = court.is_some_and(demon::Stable::is_active);
            let in_chamber = if let Some(court) = court {
                ensure!(
                    reachable.contains(&demon::MOUTH),
                    "unreachable Demon King vestibule"
                );
                foothold::validate_demon_room(&staged, court, self.hero)?
            } else {
                false
            };
            ensure!(
                (in_chamber
                    || self.finale.is_some()
                    || self.hero.floor < 19
                    // The paid chamber's exact pose/history above is stronger
                    // than a static flood with its movable High held fixed.
                    || f48_chamber::inside(self.hero) && reachable.contains(&f48_chamber::MOUTH)
                    || wing_history && down_flyer::history::upper_pose(self.hero) && reachable.contains(&down_flyer::NORTH)
                    || extended && self.hero.floor==47 && reachable.contains(&f47_passage::ENTRY)
                    || reachable.contains(&self.hero))
                    && breach.is_none_or(|b| reachable.contains(&b.approach))
                    && changes
                        .iter()
                        .filter(|(s, _)| s.floor >= 19)
                        .all(|(s, cell)| {
                            if staged.master_key.as_ref().is_some_and(|u| u.opened(*s)) {
                                // A genuine remote unlock does not imply the hero walked here.
                                *cell == Cell::Empty
                            } else if *s == north_room::GATE && north_room::east_body(&staged, *s) {
                                // Local history proved the ordinary paid Yellow under the one live body.
                                reachable.contains(&north_room::SOUTH_BERTH)
                            } else if wing_history && down_flyer::history::owns(*s) {
                                // Historical contact was replayed with the real occupying body.
                                *cell == Cell::Empty && reachable.contains(&down_flyer::NORTH)
                            } else if extended && s.floor == 47 {
                                reachable.contains(&f47_passage::ENTRY)
                            } else if f48_chamber::inside(*s) {
                                reachable.contains(&f48_chamber::MOUTH)
                            } else if f47_treasury::inside(*s) {
                                // Historical contact and current pose are checked by the rooted room witness.
                                reachable.contains(&f47_treasury::MOUTH)
                            } else if staged.down_flyer == Some(down_flyer::Phase::Ground)
                                && s.floor == 41
                                && matches!((s.at.col, s.at.row), (4 | 6, 7))
                            {
                                // The loose Flyer now occupies the only approach to the
                                // two guard alcoves. Their legitimate earlier fights
                                // were possible from the historically paid central aisle.
                                // A receipt is not a walkable seed for a current hero there.
                                *cell == Cell::Empty && reachable.contains(&down_flyer::NORTH)
                            } else if trapped && *s == crate::game::guard_gate::F49_UPPER {
                                // Its historical lower approach was proven above. The active
                                // chamber's own reach set cannot seed any outside receipt.
                                true
                            } else if [NORTH, SOUTH].contains(s) && *cell == Cell::Enemy(high::ID) {
                                // The actual caster is solid. Its original berth is now
                                // reachable from the independently certified casting side.
                                reachable.contains(&ANCHOR)
                            } else if *s == high::PIN && high_pinned {
                                // The caster is solid, not a new flood-fill origin.
                                reachable.contains(&high::APPROACH)
                            } else if *s == late_thief::FRIEND && jail.friend_present() {
                                // An actor occupies this cell; the entry next door was proven above.
                                true
                            } else if won_gauntlet
                                && (*s == gauntlet::CAPTAIN
                                    || gauntlet::prize(*s).is_some() && !empty(*s))
                            {
                                // The release is atomic from the reachable plate. Surviving prizes
                                // and the stair cannot be stood on; claimed prizes must be.
                                reachable.contains(&gauntlet::PLATE)
                            } else if *s == shield_trap::WALL && plate_sprung {
                                // Projected masonry is solid. The plate's reachable origin is checked below.
                                true
                            } else if side && *s == knight_vault::REAR {
                                // The solid rear and consumed event were projected together;
                                // the historical approach was checked by the vault flood.
                                true
                            } else if knight_vault::SEALS.contains(s)
                                && knight_vault::active(&staged)
                            {
                                // The two projected doors aren't themselves standable.
                                true
                            } else if cache_open && guard_cache::REWARDS.contains(s) {
                                // Pending prizes are not walkable. Consumed ones
                                // were separately proven reachable after release.
                                true
                            } else if vampire::owns(*s) && !phase.dormant() {
                                // These cells were projected and checked individually
                                // above. Live bosses, seals and prizes aren't standable.
                                true
                            } else if matches!(
                                cell,
                                Cell::Cross
                                    | Cell::RevealedWall
                                    | Cell::EarthquakeTip
                                    | Cell::HealingTip
                                    | Cell::YellowKeyTip
                                    | Cell::KeyBundleTip
                                    | Cell::LateBlueKeyTip
                            ) {
                                // Contact reveals these without entering the cell. An uncollected
                                // Cross, a visible letter wall and a paid merchant remain solid.
                                [
                                    Direction::Up,
                                    Direction::Down,
                                    Direction::Left,
                                    Direction::Right,
                                ]
                                .into_iter()
                                .any(|dir| {
                                    reachable.contains(&Location {
                                        at: s.at.step(dir),
                                        ..*s
                                    })
                                })
                            } else {
                                reachable.contains(s)
                            }
                        }),
                "save contains an unreachable foothold cell"
            );
        }
        if extended
            || early_blue_era
            || bundle_era
            || red_sold
            || empty(late_thief::BLUE)
            || early_yellow_sold
        {
            let independent_blue = validate_blue_balance(
                &baseline,
                &staged,
                &self.stats,
                f41_keys_taken,
                self.dragon.is_some(),
            )?;
            if extended || empty(f47_treasury::YELLOW) || treasury_sources.is_some() {
                let yellow = f47_yellow.context("missing upper treasury Yellow budget")?;
                let before_gem = self.stats.attack
                    - late_gem
                    - 3 * i32::from(extended && empty(f47_passage::site(5, 1)));
                let before_f43 = before_gem - i32::from(jade_taken) * pickaxe_cache::JADE_BONUS;
                let passage = extended.then(|| {
                    f47_passage::Goal::read(
                        &staged,
                        &baseline,
                        self.hero,
                        &self.stats,
                        upper_history,
                        took_sacred_shield,
                    )
                });
                let goal = (!extended && empty(f47_treasury::YELLOW)).then(|| {
                    f47_treasury::Goal::new(
                        &baseline,
                        &staged,
                        self.hero,
                        took_sacred_shield,
                        wearing_sacred,
                        before_gem,
                    )
                });
                let credits = f47_treasury::Credit {
                    independent_y: yellow.independent,
                    inner_y: yellow.f41_inner,
                    independent_b: independent_blue,
                    prison_blue: self.dragon.is_none(),
                };
                if let Some(p) = &passage
                    && treasury_sources.is_none()
                {
                    ensure!(
                        f47_passage::funded(p, &staged, &baseline, credits, before_gem, before_f43),
                        "F47 passage lacks a rooted funded history"
                    );
                } else if let Some(goal) = goal.as_ref() {
                    ensure!(
                        f47_treasury::witness(
                            &staged, &baseline, credits, before_gem, before_f43, goal
                        ),
                        "F47 treasury lacks a funded earlier route"
                    );
                }
                if let Some(sources) = treasury_sources {
                    ensure!(
                        master_key::witness(
                            &mut staged,
                            &baseline,
                            sources,
                            self.dragon.is_none(),
                            before_gem,
                            before_f43,
                            (goal.as_ref(), passage.as_ref())
                        ),
                        "F46 treasury lacks an independently funded earlier route"
                    );
                }
            }
        }
        // Validate the old board first: neither a cleared door nor a hero standing
        // on it was legal in that revision, even with both High Mages defeated.
        self.validate_hero(&staged)?;
        ensure!(
            self.content != EAST_ENTRY
                || crate::game::wizard::can_retreat_before_center(&staged, self.hero, &self.stats),
            "hero could not retreat in the first F48 release"
        );
        // Both historical decoration and real ownership require an ordinary
        // path to the original item, without any Page jump or the saved pose.
        if staged.has_scepter() {
            ensure!(staged.early_ground(scepter::ITEM), "unreachable F1 Scepter");
            if !scepter_era {
                staged.set(scepter::ITEM, Tile::Item(ItemKind::PharaohScepter));
                if self.hero == scepter::ITEM {
                    ensure!(
                        staged.early_ground(scepter::OLD_FOOTING),
                        "no footing beside restored Scepter"
                    );
                    self.hero = scepter::OLD_FOOTING;
                }
            }
        }
        for next in 2..=scepter::Visits::highest(self.stair_visits) {
            ensure!(
                staged
                    .early_landing(next - 1, next)
                    .is_some_and(|to| staged.early_walk(to, true)),
                "unreachable Scepter stair visit"
            );
        }
        staged.stair_visits = self.stair_visits;
        jail.validate_and_migrate(&self, &baseline, &mut staged, &empty)?;
        if pre_shield {
            staged
                .guard_gates
                .silver_shield
                .restore(&mut staged.floors, &empty);
        }
        if old_red_entry {
            // The old entrance tracked real kills but never opened this gate.
            // Validate its sealed board first, then project only the earned opening.
            staged
                .guard_gates
                .f49_lower
                .restore(&mut staged.floors, &empty);
        }
        if !upper_gate {
            // Earlier boards kept this door shut. Only after validating that board
            // may the actual Knight defeats prune its roster or open the door.
            staged
                .guard_gates
                .f49_upper
                .restore(&mut staged.floors, &empty);
        }
        if !supports_market {
            // Validate the old intact wall (and hero) before exposing a reward.
            // Previous versions allowed all three kills but never opened this cache.
            staged
                .guard_gates
                .red_cache
                .restore(&mut staged.floors, &empty);
        }
        // Only now may a v20 reveal already on F24 trigger the on-load event.
        // In particular, never repair an unreachable old pose behind the portal.
        if self.content == PUPPET {
            portal_corridor::arrive(&mut staged, &mut self.hero);
        }
        Ok((staged, self.hero, self.stats))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yellow_clock_openings_never_pay_for_loot_or_their_own_gate() {
        use serde_json::{from_value, json};
        for (face, opened, hand_payments) in [
            (None, 0, 0),
            (Some(json!({"paid": 2})), 1, 1),
            (Some(json!({"paid": 98})), 3, 3), // Wrong combination: all three really cost keys.
            (Some(json!({"paid": 34, "mirror":"ground"})), 9, 2),
            (Some(json!({"paid": 34, "mirror":"held"})), 9, 2),
            (Some(json!({"paid": 34, "mirror":"spent"})), 9, 2),
            (Some(json!({"paid": 34, "mirror":"spent_f41"})), 9, 2),
        ] {
            let face = face.map(|f| from_value(f).unwrap());
            let funding = |wallet| {
                YellowFunding::from_projection(
                    (8, 20),
                    (5, 20 - opened),
                    0,
                    face,
                    None,
                    false,
                    wallet,
                )
            };
            let wallet = 3 - hand_payments;
            assert_eq!(funding(wallet).unwrap().independent, 3);
            assert!(funding(wallet + 1).is_err());
            if wallet > 0 {
                assert!(funding(wallet - 1).is_err());
            }
        }
        let held = Some(from_value(json!({"paid":34,"mirror":"held"})).unwrap());
        for (clock, inside, hands, waived) in [(None, 1, 0, 0), (held, 3, 2, 7)] {
            let funding = |earned: i64, paid: i64, wallet: u32| {
                YellowFunding::from_projection(
                    (earned, paid + waived),
                    (0, 0),
                    0,
                    clock,
                    Some(inside),
                    false,
                    wallet,
                )
            };
            // Even after paying the hands and the gate, the wallet can balance solely
            // on inside refunds. None existed before the first payment.
            let paid = hands + 1;
            let error = funding(inside, paid, 0).err().unwrap();
            assert_eq!(error.to_string(), "F41 inner Yellow cannot fund itself");
            assert_eq!(funding(inside + 1, paid, 1).unwrap().independent, 1);
            assert!(funding(inside + 1, paid + 1, 0).is_ok());
            assert!(funding(inside + 1, paid + 1, 1).is_err());
        }
    }

    #[test]
    fn artifact_and_clock_waivers_leave_the_earned_principal_unchanged() {
        let face = serde_json::from_value(serde_json::json!({"paid":34,"mirror":"held"})).unwrap();
        let funds = |wallet| {
            YellowFunding::from_projection(
                (4, 12),
                (0, 1),
                1,
                FreeYellows {
                    clock: Some(face),
                    artifact: 2,
                },
                None,
                false,
                wallet,
            )
        };
        assert_eq!(funds(3).unwrap().independent, 5);
        assert!(funds(4).is_err());
    }
    #[test]
    fn projected_cache_pickups_and_actual_sales_remain_earned_keys() {
        let mut t = Tower::bundled().unwrap();
        assert!(guard_cache::stage(&mut t, &|_| true).unwrap());
        let initial = yellow_on_board(&t);
        let y = guard_cache::REWARDS[1];
        assert_eq!(
            t.floor(y.floor).get(y.at),
            Some(&Tile::Item(ItemKind::YellowKey))
        );
        t.clear(y);
        let sales = i64::from(EARLY_YELLOWS);
        let f = YellowFunding::from_projection(
            initial,
            yellow_on_board(&t),
            sales,
            None,
            None,
            false,
            EARLY_YELLOWS + 1,
        )
        .unwrap();
        assert_eq!(f.independent, sales + 1);
    }

    fn old_blue_balance(
        baseline: &Tower,
        staged: &Tower,
        wallet: u32,
        taken: [bool; 2],
        dragon: bool,
    ) -> Result<i64> {
        validate_blue_balance(
            baseline,
            staged,
            &PlayerStats {
                blue_keys: wallet,
                ..Default::default()
            },
            taken,
            dragon,
        )
    }

    #[test]
    fn west_blue_cannot_pay_its_own_gate_or_the_earlier_rescue() {
        let site = |floor, col, row| Location {
            floor,
            at: TilePos::new(col, row),
        };
        let baseline = Tower::bundled().unwrap();
        let mut staged = Tower::bundled().unwrap();
        let west_gate = site(41, 4, 5);
        let early_blue = site(3, 4, 8);
        let second_blue = site(4, 1, 10);
        let f40_treasury = site(40, 3, 0);
        for s in [west_gate, late_thief::BLUE, f40_treasury] {
            assert_eq!(
                baseline.floor(s.floor).get(s.at),
                Some(&Tile::Door(DoorColor::Blue))
            );
        }
        for s in [down_flyer::WEST_KEY, early_blue, second_blue] {
            assert_eq!(
                baseline.floor(s.floor).get(s.at),
                Some(&Tile::Item(ItemKind::BlueKey))
            );
        }

        staged.clear(down_flyer::WEST_KEY);
        staged.clear(west_gate);
        // The purse is balanced. The only claimed key is past its own paid gate.
        assert!(
            old_blue_balance(&baseline, &staged, 0, [true, false], true)
                .unwrap_err()
                .to_string()
                .contains("cannot fund its own access")
        );
        staged.clear(early_blue);
        old_blue_balance(&baseline, &staged, 1, [true, false], true).unwrap();

        // Without the Dragon victory, the first Blue was already spent to
        // release the thief. That same credit cannot also open the west wing.
        staged.clear(late_thief::BLUE);
        assert!(
            old_blue_balance(&baseline, &staged, 0, [true, false], false)
                .unwrap_err()
                .to_string()
                .contains("cannot fund its own access")
        );
        staged.clear(second_blue);
        old_blue_balance(&baseline, &staged, 1, [true, false], false).unwrap();

        // A prior floor is not necessarily a prior expense.
        staged.clear(f40_treasury);
        old_blue_balance(&baseline, &staged, 0, [true, false], false).unwrap();
        assert!(old_blue_balance(&baseline, &staged, 1, [true, false], false).is_err());
    }

    #[test]
    fn f47_treasury_blue_refunds_are_not_independent_opening_credit() {
        let baseline = Tower::bundled().unwrap();
        let regular: Vec<_> = board_cells(&baseline)
            .filter(|s| {
                s.floor < 20
                    && baseline.floor(s.floor).get(s.at) == Some(&Tile::Item(ItemKind::BlueKey))
            })
            .take(4)
            .collect();
        for dragon in [false, true] {
            let required = 2 + usize::from(!dragon);
            for n in [required - 1, required] {
                let mut t = Tower::bundled().unwrap();
                for &s in regular.iter().take(n) {
                    t.clear(s);
                }
                if !dragon {
                    t.clear(late_thief::BLUE);
                }
                // The old west refund balances its own gate, and the new refund balances
                // the second F47 Blue. Neither can finance the initial NW Blue.
                for s in [
                    Location {
                        floor: 41,
                        at: [4, 5].into(),
                    },
                    down_flyer::WEST_KEY,
                    crate::game::wizard::NW_BLUE,
                    f47_treasury::BLUE,
                    f47_treasury::BLUE_KEY,
                ] {
                    t.clear(s);
                }
                let wallet = (1 + n - required) as u32;
                let outcome = old_blue_balance(&baseline, &t, wallet, [true, false], dragon);
                assert_eq!(outcome.is_ok(), n >= required, "{outcome:?}");
            }
        }
    }

    #[test]
    fn a_single_outside_blue_can_fund_either_first_wing_but_zero_never_can() {
        for prison in [false, true] {
            let fee = i64::from(prison);
            for paid in [[true, false], [false, true], [true, true]] {
                assert!(!wing_blue_order(fee, prison, paid, true));
                assert!(wing_blue_order(fee + 1, prison, paid, true));
            }
            assert!(!wing_blue_order(fee + 1, prison, [false, true], false));
            assert!(wing_blue_order(fee + 1, prison, [true, true], false));
            assert!(wing_blue_order(fee + 2, prison, [false, true], false));
        }
    }
    #[test]
    fn each_f41_refund_needs_prior_independent_blue_but_west_can_buy_east() {
        let baseline = Tower::bundled().unwrap();
        let external: Vec<_> = board_cells(&baseline)
            .filter(|s| {
                !down_flyer::KEYS.contains(s)
                    && baseline.floor(s.floor).get(s.at) == Some(&Tile::Item(ItemKind::BlueKey))
            })
            .take(4)
            .collect();
        assert_eq!(external.len(), 4);
        for dragon in [false, true] {
            for claimed in [[false, false], [true, false], [false, true], [true, true]] {
                let [west, east] = claimed;
                for n in 0..=external.len() {
                    let mut staged = Tower::bundled().unwrap();
                    for &s in external.iter().take(n) {
                        staged.clear(s);
                    }
                    for (s, taken) in down_flyer::KEYS.into_iter().zip(claimed) {
                        if taken {
                            staged.clear(s);
                        }
                    }
                    let gate = |x| Location {
                        floor: 41,
                        at: TilePos::new(x, 5),
                    };
                    let mut wallet = n as i32 + i32::from(west) + i32::from(east);
                    for (s, paid) in [
                        (late_thief::BLUE, !dragon),
                        (gate(4), west || east),
                        (gate(6), east),
                    ] {
                        if paid {
                            staged.clear(s);
                            wallet -= 1;
                        }
                    }
                    // After a possible F2 rescue, pay West before any refund, and
                    // pay East before its own. This also rules out simultaneous credit.
                    let after_prison = n as i32 - i32::from(!dragon);
                    let from_play = wallet >= 0
                        && (!(west || east) || after_prison >= 1)
                        && (!east || after_prison - 1 + i32::from(west) >= 1);
                    let decoded =
                        old_blue_balance(&baseline, &staged, wallet.max(0) as u32, claimed, dragon);
                    assert_eq!(
                        decoded.is_ok(),
                        from_play,
                        "external={n} claims={claimed:?} dragon={dragon}: {decoded:?}"
                    );
                }
            }
        }
    }
}
