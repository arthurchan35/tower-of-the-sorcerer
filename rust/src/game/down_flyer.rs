//! EventLevel41Wall1: two distinct Highs, one concealed wall and a loose
//! reward. Persist the authored phases, not arbitrary walls/enemy coordinates.
use super::{
    Floor, GateOpening, ItemKind, Location, PlayerStats, Shield, Stair, Tile, TilePos, Tower,
    TurnRules, gauntlet, magic_guard,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub(super) mod history;
pub(super) mod inner_east;
pub(super) mod northwest;
pub(super) mod southeast;
pub(super) mod wing;

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 41,
        at: TilePos { col, row },
    }
}
const fn pad(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}

pub(super) const NORTH: Location = magic_guard::ENTRY;
pub(super) const SOUTH: Location = site(5, 1);
pub(super) const F40: Location = pad(40, 5, 9);
pub(super) const F42: Location = pad(42, 4, 0);
// Loose map items, not part of the Highs' phase projection.
pub(super) const WEST_KEY: Location = site(3, 10);
pub(super) const EAST_KEY: Location = site(7, 10);
pub(super) const KEYS: [Location; 2] = [WEST_KEY, EAST_KEY];
pub(super) const WEST_KEY_BERTHS: [Location; 2] = [site(2, 10), site(3, 9)];
const EAST_KEY_BERTHS: [Location; 2] = [site(8, 10), PIN];
pub(super) const HIGH_ID: u32 = 27;
pub(super) const WEST: Location = site(1, 9);
pub(super) const EAST: Location = site(9, 9);
const SHIFT: Location = site(8, 9);
const PIN: Location = site(7, 9);
const OUTER: Location = site(10, 9);
pub(super) const NORTHEAST_POTION: Location = site(10, 10);
const EAST_BLUE: Location = site(6, 5);
const EAST_WING_DOORS: [Location; 4] = [EAST_BLUE, site(10, 7), site(10, 8), OUTER];
pub(super) const CUT: Location = site(5, 6);
pub(super) const DROP: Location = site(5, 7);
const MIRROR_FROM: Location = site(5, 2);
const MIRROR_TO: Location = site(5, 8);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Phase {
    Hidden,
    HiddenShifted,
    Exposed,
    ExposedShifted,
    Pinned,
    Ground,
    Held,
    Spent,
}

impl Phase {
    pub(super) fn split(self) -> bool {
        matches!(self, Self::Ground | Self::Held | Self::Spent)
    }
    fn hidden(self) -> bool {
        matches!(self, Self::Hidden | Self::HiddenShifted)
    }
    fn actor(self) -> Option<Location> {
        match self {
            Self::Hidden | Self::Exposed => Some(EAST),
            Self::HiddenShifted | Self::ExposedShifted => Some(SHIFT),
            Self::Pinned => Some(PIN),
            Self::Ground | Self::Held | Self::Spent => None,
        }
    }
}

/// The west victory, not a port hold, starts the eastern reveal and retreat.
pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    ensure!(
        matches!(floor.get(WEST.at), Some(Tile::Enemy(e)) if e.id == HIGH_ID)
            && floor.get(EAST.at) == Some(&Tile::Wall)
            && [SHIFT, PIN]
                .into_iter()
                .all(|site| floor.get(site.at).is_none()),
        "invalid F41 Down Flyer High or eastern retreat"
    );
    ensure!(
        wing::CONNECTORS
            .iter()
            .all(|p| floor.get(p.at) == Some(&Tile::Door(super::DoorColor::Yellow))),
        "invalid F41 wing connectors"
    );
    Ok(())
}

pub(super) fn owns(s: Location) -> bool {
    [WEST, EAST, SHIFT, PIN, CUT, DROP].contains(&s)
}

/// These spaces could not be entered under the earlier F41 side-room seals.
pub(super) fn new_room(s: Location) -> bool {
    s.floor == 41 && ((s.at.col < 4 && s.at.row >= 7) || (s.at.col >= 6 && s.at != [6, 7].into()))
}

pub(super) fn door(s: Location) -> bool {
    s.floor == 41 && matches!((s.at.col, s.at.row), (2, 7) | (6, 5) | (10, 7..=9))
}

fn clear(t: &Tower, s: Location) -> bool {
    t.floor(s.floor).get(s.at).is_none()
}

fn stairs(t: &Tower) -> bool {
    [
        (gauntlet::CAPTAIN, NORTH),
        (site(5, 10), F40),
        (site(5, 0), F42),
        (pad(42, 5, 0), SOUTH),
    ]
    .into_iter()
    .all(|(stair, to)| {
        matches!(t.floor(stair.floor).get(stair.at), Some(Tile::Stairs(_)))
            && t.landing(stair) == Some(to)
            && clear(t, to)
    })
}

fn ordinary(r: TurnRules) -> bool {
    !r.no_clip && !r.invulnerable
}

fn grounded(t: &Tower, root: Location, at: Location) -> bool {
    t.rooted_ground(root, at)
}

/// Only the physical F41 south stair authenticates F42. A migrated hero, a
/// paid door, an old F42 pose, or a Page hop is never a discovery event.
pub(super) fn record_stair(t: &mut Tower, from: Location, to: Location, r: TurnRules) {
    if !t.visited_f42
        && from == SOUTH
        && to == F42
        && ordinary(r)
        && stairs(t)
        && grounded(t, NORTH, SOUTH)
    {
        t.visited_f42 = true;
    }
}

pub(super) fn may_touch(t: &Tower, from: Location, r: TurnRules) -> bool {
    ordinary(r)
        && gauntlet::complete(t)
        && (grounded(t, NORTH, from)
            || wing::earned_exit(t, from)
            || t.down_flyer.is_some_and(Phase::split) && t.visited_f42 && grounded(t, SOUTH, from))
}

/// This loose potion predates the High event. Its only approach is the last
/// paid Yellow, reachable before the cut or from the certified south side.
pub(super) fn may_take_potion(t: &Tower, from: Location, r: TurnRules) -> bool {
    from == OUTER
        && (east_wing_paid(t) || wing::active(t) && clear(t, EAST_BLUE))
        && may_touch(t, from, r)
}

fn east_root(t: &Tower) -> Option<Location> {
    if !clear(t, EAST_BLUE) || !gauntlet::complete(t) {
        return None;
    }
    if t.down_flyer.is_some_and(Phase::split) {
        t.visited_f42.then_some(SOUTH)
    } else {
        Some(NORTH)
    }
}

fn east_wing_paid(t: &Tower) -> bool {
    EAST_WING_DOORS.into_iter().all(|s| clear(t, s))
}

fn west_wing_open(t: &Tower) -> bool {
    [site(4, 5), site(2, 7), site(2, 6)]
        .into_iter()
        .all(|s| clear(t, s))
}

/// Both loose keys keep the original item solid until the paid approach is proven.
pub(super) fn may_take_key(t: &Tower, from: Location, key: Location, r: TurnRules) -> bool {
    if wing::active(t) {
        return match key {
            WEST_KEY => clear(t, site(4, 5)),
            EAST_KEY => clear(t, EAST_BLUE),
            _ => false,
        } && wing::DIRS.into_iter().any(|d| from.at.step(d) == key.at)
            && t.floor(41).get(key.at) == Some(&Tile::Item(ItemKind::BlueKey))
            && may_touch(t, from, r);
    }
    let legal_berth = match key {
        WEST_KEY => WEST_KEY_BERTHS.contains(&from),
        EAST_KEY => {
            let after_wall = match t.down_flyer {
                Some(Phase::Pinned) => from == EAST_KEY_BERTHS[0], // The High occupies PIN.
                Some(p) if p.split() => EAST_KEY_BERTHS.contains(&from),
                _ => false,
            };
            after_wall && east_wing_paid(t)
        }
        _ => false,
    };
    legal_berth
        && t.floor(key.floor).get(key.at) == Some(&Tile::Item(ItemKind::BlueKey))
        && west_wing_open(t)
        && may_touch(t, from, r)
}

/// Validate both receipts against the projected High and the still-occupied original key
/// tiles; neither receipt, nor the saved hero, is a root for the other.
pub(super) fn restore_keys(t: &mut Tower, taken: [bool; 2]) -> Result<()> {
    let berths = [WEST_KEY_BERTHS, EAST_KEY_BERTHS];
    for ((key, claimed), from) in KEYS.into_iter().zip(taken).zip(berths) {
        ensure!(
            !claimed
                || from
                    .into_iter()
                    .any(|s| may_take_key(t, s, key, TurnRules::STANDARD)),
            "F41 key at {:?} without its paid, reachable approach",
            key.at
        );
    }
    for (key, claimed) in KEYS.into_iter().zip(taken) {
        if claimed {
            t.clear(key);
        }
    }
    Ok(())
}

pub(super) fn restore_potion(t: &mut Tower) -> Result<()> {
    ensure!(
        may_take_potion(t, OUTER, TurnRules::STANDARD),
        "F41 northeast potion without its paid, reachable east berth"
    );
    t.clear(NORTHEAST_POTION);
    Ok(())
}

/// The east death is irreversible. After the cut the north stair still
/// descends to F40 and the south stair still ascends to F42. Prove the two
/// opposite Page jumps and the southern walk home *before* mutating anything.
/// No Mirror is required: south PageDown / physical Up returns to the north.
pub(super) fn crossing(t: &Tower) -> bool {
    t.visited_f42
        && t.has_scepter()
        && stairs(t)
        && [site(5, 2), site(5, 3), site(5, 4), site(5, 5), MIRROR_TO]
            .into_iter()
            .all(|s| clear(t, s))
}

pub(super) fn page(t: &Tower, hero: Location, d: Stair) -> Option<Location> {
    if !t.down_flyer.is_some_and(Phase::split) || !crossing(t) {
        return None;
    }
    match (hero, d) {
        (NORTH, Stair::Up) => Some(F42),
        (SOUTH, Stair::Down) => Some(F40),
        _ => None,
    }
}

pub(super) fn reflect(t: &Tower, at: Location) -> Option<Location> {
    (at == MIRROR_FROM
        && t.down_flyer.is_some_and(Phase::split)
        && crossing(t)
        && grounded(t, SOUTH, at)
        && grounded(t, NORTH, MIRROR_TO))
    .then_some(MIRROR_TO)
}

pub(super) fn reveal(t: &mut Tower, from: Location, r: TurnRules) -> bool {
    let caster = wing::Caster::current(t);
    if caster.role != wing::Role::Hidden
        || !wing::DIRS.into_iter().any(|d| from.at.step(d) == EAST.at)
        || !may_touch(t, from, r)
    {
        return false;
    }
    wing::Caster {
        role: wing::Role::East,
        ..caster
    }
    .write(t);
    true
}

/// Damage was already charged once by ordinary arrival. The source role,
/// not its original map square, owns the subsequent death callback.
pub(super) fn flee(t: &mut Tower, at: Location) -> Option<[Location; 2]> {
    if at.floor != 41 {
        return None;
    }
    let caster = wing::Caster::current(t);
    let from = Location {
        at: caster.body?,
        ..WEST
    };
    let next = caster.shifted(at.at, false, |p| t.floor(41).get(p).is_none());
    let to = Location {
        at: next.body?,
        ..WEST
    };
    if from == to {
        return None;
    }
    t.clear(from);
    next.write(t);
    Some([from, to])
}

pub(super) fn fights(t: &Tower, at: Location) -> bool {
    at.floor == 41 && wing::Caster::current(t).body == Some(at.at)
}

pub(super) fn can_split(
    t: &Tower,
    from: Location,
    stats: &PlayerStats,
    total_loss: i32,
    target: Location,
) -> bool {
    // Reaching the southern stair cannot be proven through the northern arm;
    // forbid the soon-to-be wall and permit the one enemy removed by this turn.
    crossing(t)
        && t.down_flyer.is_some_and(|p| !p.hidden())
        && fights(t, target)
        && (wing::active(t)
            || t.f41_south_return(from)
                && stats.health - total_loss
                    >= if stats.shield == Some(Shield::SacredShield) {
                        1
                    } else {
                        super::wizard::minimum_after(t, target, Some(target.at)) - 1
                            + pickup_min(t, stats)
                    })
}

pub(super) fn pickup_min(t: &Tower, stats: &PlayerStats) -> i32 {
    if stats.shield != Some(Shield::SacredShield) && magic_guard::f41_pair(t.floor(41)) {
        2
    } else {
        1
    }
}

pub(super) fn victory(t: &mut Tower, at: Location) -> GateOpening {
    t.clear(at);
    t.wing_body = None;
    if t.down_flyer.is_none() {
        t.down_flyer = Some(Phase::Hidden);
        t.set(EAST, Tile::ConcealedEnemy(t.down_high));
        GateOpening::One(EAST)
    } else {
        t.down_flyer = Some(Phase::Ground);
        t.set(CUT, Tile::Wall);
        t.set(DROP, Tile::Item(ItemKind::DownFlyer));
        GateOpening::Pair([CUT, DROP])
    }
}

pub(super) fn collect(t: &mut Tower, from: Location, r: TurnRules) -> bool {
    if t.down_flyer != Some(Phase::Ground) || from != MIRROR_TO || !may_touch(t, from, r) {
        return false;
    }
    t.down_flyer = Some(Phase::Held);
    true
}

/// Project on the staging tower only. Prove historical approaches with the
/// center still intact; never open its real wall to authenticate the live pose.
pub(super) fn restore(
    t: &mut Tower,
    phase: Option<Phase>,
    visit: bool,
    stats: &PlayerStats,
) -> Result<()> {
    if visit {
        ensure!(
            stairs(t) && grounded(t, NORTH, SOUTH),
            "unreachable ordinary F42 stair"
        );
    }
    t.visited_f42 = visit;
    let Some(p) = phase else { return Ok(()) };
    ensure!(
        gauntlet::complete(t)
            && stats.attack > t.down_high.stats.defense
            && grounded(t, NORTH, site(2, 9)),
        "unreachable F41 western High"
    );
    t.clear(WEST);
    let east_approached = !matches!(p, Phase::Hidden);
    if east_approached {
        ensure!(grounded(t, NORTH, OUTER), "unreachable F41 eastern wall");
    }
    if p.split() {
        ensure!(
            crossing(t) && t.f41_south_return(OUTER),
            "F41 split without a two-way route"
        );
    }
    // The projection contains at most one eastern enemy and one ground item.
    t.clear(EAST);
    match p {
        Phase::Hidden => t.set(EAST, Tile::ConcealedEnemy(t.down_high)),
        Phase::HiddenShifted => {
            t.set(EAST, Tile::SecretDoor);
            t.set(SHIFT, Tile::Enemy(t.down_high));
        }
        Phase::Exposed | Phase::ExposedShifted | Phase::Pinned => {
            t.set(p.actor().unwrap(), Tile::Enemy(t.down_high))
        }
        Phase::Ground | Phase::Held | Phase::Spent => {
            t.set(CUT, Tile::Wall);
            if p == Phase::Ground {
                t.set(DROP, Tile::Item(ItemKind::DownFlyer));
            }
        }
    }
    t.down_flyer = Some(p);
    Ok(())
}
