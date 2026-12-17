use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

pub(super) mod checkpoint;
pub(super) mod f43_high;
pub(super) mod f43_knights;
pub(super) mod f43_link;
pub(super) mod f46_passage;
pub(super) mod f47_passage;
pub(super) mod f47_treasury;
pub(super) mod f48_chamber;
mod foothold;
mod layers;
pub(super) mod master_key;

use super::captain::{CaptainBeat, CaptainChapter};
use super::guard_gate::{GuardGates, SLIME_SEAL, VETERAN_SEAL};
use super::story::{
    BLUE_KEY_MERCHANT, BUNDLE_MERCHANT, BUNDLE_YELLOWS, EARLY_BLUE_MERCHANT, EARLY_YELLOW_MERCHANT,
    LETTER_EXIT, LETTER_PASSAGE, PrisonBreak, RED_KEY_MERCHANT, RedKeyPurchase, STONE_MAN_GUIDE,
    StoryBeat, ThiefPassage,
};
use super::{Blocker, DoorColor, EnemyTile, Floor, ItemKind, Stair, Tile, TilePos};
use super::{
    GateOpening, dragon, gauntlet, guard_cache, knight_captain, knight_vault, magic_guard,
    shield_trap, vampire,
};
use super::{octopus, pickaxe_cache};
use crate::data::{
    self, EnemyStats, ResourceKind,
    map_info::{MapResourceInfo, PortStatus},
    resource_info::PropertyTable,
};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub floor: i32,
    pub at: TilePos,
}

#[derive(Deserialize)]
struct FloorLinks {
    start_floor: i32,
    floors: Vec<i32>,
    stairs: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    floor: i32,
    at: [i32; 2],
    to: i32,
    // Omitted: use the destination floor's player marker.
    landing: Option<[i32; 2]>,
}

/// One mutable tile map per enabled floor, and immutable, directed stair links.
/// Leaving a floor never reloads its map.
#[derive(Resource)]
pub struct Tower {
    pub start: Location,
    pub(super) prison: PrisonBreak,
    pub(super) ambush: Option<super::ambush::Phase>,
    pub(super) tunnel: Option<super::tunnel::Scene>,
    pub(super) letter_thief: Option<super::letter_thief::Scene>,
    pub(super) upper_thief: Option<super::upper_thief::Scene>,
    pub(super) handbook_cue: Option<super::HandbookCue>, // live conversation only
    pub(super) journal: super::notepad::Journal,
    pub(super) enemy_names: HashMap<u32, String>,
    pub(super) passage: ThiefPassage,
    guard_gates: GuardGates,
    pub(super) captain: CaptainChapter,
    pub(super) finale: super::finale::Encounter,
    pub(super) plot18: Option<super::puppet::Plot18>,
    pub(super) puppet_cue: Option<super::PuppetCue>,
    pub(super) archmage: Option<super::archmage::Receipt>,
    pub(super) demon: super::demon::Court,
    pub(super) vampire: vampire::Phase,
    pub(super) red_key_purchase: Option<RedKeyPurchase>,
    pub(super) prison_blessing: Option<super::captives::Blessing>,
    pub(super) earthquake: Option<super::earthquake::Scroll>,
    pub(super) clock: Option<super::clock::Face>,
    pub(super) flyer: Option<super::flyer::Flyer>,
    /// Displaced F41 body not encoded by an original stable phase.
    pub(super) wing_body: Option<TilePos>,
    pub(super) down_flyer: Option<super::down_flyer::Phase>,
    pub(super) down_high: EnemyTile,
    pub(super) visited_f42: bool,
    pub(super) stair_visits: Option<super::scepter::Visits>,
    // Immutable provenance, not every tile currently drawn as a wall.
    pub(super) earthquake_masonry: std::collections::BTreeSet<TilePos>,
    // A Quake may erase the very wall that used to prove this single spend.
    pub(super) pickaxe_breach: Option<pickaxe_cache::Breach>,
    pub(super) master_key: Option<master_key::Use>,
    pub(super) bomb_use: Option<super::wizard::high::BombUse>,
    pub(super) vampire_enemy: EnemyTile,
    pub(super) knight_captain: knight_captain::Encounter,
    pub(super) farewell: Option<super::farewell::Phase>,
    pub(super) gauntlet: Option<gauntlet::Active>,
    floors: HashMap<i32, Floor>,
    links: HashMap<Location, Location>,
}

impl Tower {
    pub(crate) fn has_mirror(&self) -> bool {
        self.clock
            .is_some_and(|c| c.mirror == Some(super::clock::Mirror::Held))
    }

    pub(super) fn clock_ground(&self, hero: Location) -> bool {
        foothold::rooted_ground(self, super::clock::ENTRY, hero)
    }

    pub(crate) fn has_handbook(&self) -> bool {
        let giver = super::handbook::GIVER;
        self.floor(giver.floor).get(giver.at).is_none()
    }

    /// The old giver square and stairs from above can never prove his own receipt.
    pub(super) fn handbook_berths(&self) -> impl Iterator<Item = Location> {
        use super::{Direction::*, handbook::GIVER};
        let ground = foothold::walkable(self, self.start, 1..=GIVER.floor, false, Some(GIVER));
        [Up, Down, Left, Right]
            .into_iter()
            .map(|d| Location {
                at: GIVER.at.step(d),
                ..GIVER
            })
            .filter(move |s| ground.contains(s) && self.floor(s.floor).get(s.at).is_none())
    }

    /// An ordinary cardinal approach from the real stair below. A cleared landmark
    /// cannot prove its own acquisition or let a return stair from above vouch for it.
    pub(super) fn ordinary_berths(&self, site: Location) -> impl Iterator<Item = Location> {
        self.ordinary_berths_avoiding(site, None)
    }

    pub(super) fn ordinary_berths_avoiding(
        &self,
        site: Location,
        barrier: Option<Location>,
    ) -> impl Iterator<Item = Location> {
        use super::Direction::*;
        // The physical stair to F45 skips the optional one-visit F44 chamber.
        let below = if site.floor == super::wizard::ANTECHAMBER {
            43
        } else {
            site.floor - 1
        };
        let ground = self.early_landing(below, site.floor).map(|root| {
            foothold::walkable_avoiding(self, root, site.floor..=site.floor, false, |p| {
                p == site || Some(p) == barrier
            })
        });
        [Up, Down, Left, Right]
            .into_iter()
            .map(move |direction| Location {
                at: site.at.step(direction),
                ..site
            })
            .filter(move |berth| {
                ground.as_ref().is_some_and(|g| g.contains(berth))
                    && self.floor(site.floor).get(berth.at).is_none()
            })
    }

    pub(crate) fn has_notepad(&self) -> bool {
        let site = super::notepad::ITEM;
        self.floor(site.floor).get(site.at).is_none()
    }

    pub(crate) fn notepad_entries(&self) -> impl ExactSizeIterator<Item = &'static str> + '_ {
        self.journal.entries().map(super::notepad::Note::line)
    }

    pub(crate) fn has_scepter(&self) -> bool {
        let item = super::scepter::ITEM;
        self.floor(item.floor).get(item.at).is_none()
    }

    /// Only ordinary ground/stairs from the original F1 spawn are roots.
    /// Narrow to the target floor so a return landing cannot prove first entry.
    pub(super) fn early_ground(&self, hero: Location) -> bool {
        self.early_walk(hero, false)
    }

    fn early_walk(&self, hero: Location, historical: bool) -> bool {
        (1..=3).contains(&hero.floor)
            && hero.at.in_bounds()
            && self.floor(hero.floor).get(hero.at).is_none()
            && foothold::walkable(self, self.start, 1..=hero.floor, historical, None)
                .contains(&hero)
    }

    /// Root both markets at the real F5 → F6 landing. Neither a return from
    /// above nor the departed seller’s cell can prove the original approach.
    fn early_shop_ground(&self, counter: Location, berth: Location) -> bool {
        matches!(counter, EARLY_BLUE_MERCHANT | EARLY_YELLOW_MERCHANT)
            && berth.floor == counter.floor
            && berth.at.in_bounds()
            && self.floor(berth.floor).get(berth.at).is_none()
            && self.early_landing(5, 6).is_some_and(|enter| {
                foothold::walkable(self, enter, 6..=counter.floor, false, Some(counter))
                    .contains(&berth)
            })
    }

    pub(super) fn can_shop_early(
        &self,
        counter: Location,
        hero: Location,
        rules: super::TurnRules,
    ) -> bool {
        !rules.no_clip && !rules.invulnerable && self.early_shop_ground(counter, hero)
    }

    pub(super) fn early_landing(&self, floor: i32, to: i32) -> Option<Location> {
        self.links.iter().find_map(|(&source, dest)| {
            (source.floor == floor
                && dest.floor == to
                && matches!(self.floor(floor).get(source.at), Some(Tile::Stairs(_))))
            .then(|| self.landing(source))
            .flatten()
        })
    }

    pub(crate) fn has_down_flyer(&self) -> bool {
        self.down_flyer == Some(super::down_flyer::Phase::Held)
    }

    pub(super) fn rooted_ground(&self, start: Location, hero: Location) -> bool {
        foothold::rooted_ground(self, start, hero)
    }

    pub(super) fn f41_south_return(&self, hero: Location) -> bool {
        hero.floor == 41
            && self.floor(41).get(hero.at).is_none()
            && foothold::walkable(
                self,
                super::down_flyer::SOUTH,
                41..=41,
                false,
                Some(super::down_flyer::CUT),
            )
            .contains(&hero)
    }

    pub(crate) fn has_flyer(&self) -> bool {
        self.flyer == Some(super::flyer::Flyer::Held)
    }

    pub(super) fn flyer_ground(&self, hero: Location) -> bool {
        foothold::flyer_ground(self, hero)
    }

    pub(crate) fn has_earthquake(&self) -> bool {
        self.earthquake == Some(super::earthquake::Scroll::Held)
    }

    pub fn bundled() -> Result<Self> {
        let placements = data::load_map(include_str!("../../assets/data/map.json"))?;
        let stats = data::load_enemy_stats(include_str!("../../assets/data/enemy_stats.json"))?;
        let links = serde_json::from_str(include_str!("../../assets/data/floor_links.json"))?;
        let properties = data::load_properties(include_str!("../../assets/data/properties.json"))?;
        Self::load(
            links,
            &placements,
            &stats,
            &properties,
            PrisonBreak::bundled()?,
            GuardGates::bundled()?,
        )
    }

    fn load(
        config: FloorLinks,
        placements: &[MapResourceInfo],
        stats: &HashMap<u32, EnemyStats>,
        properties: &PropertyTable,
        prison: PrisonBreak,
        guard_gates: GuardGates,
    ) -> Result<Self> {
        let captain = CaptainChapter::bundled()?;
        let passage = ThiefPassage::bundled()?;
        let mut starts = HashMap::new();
        let mut floors = HashMap::new();
        for id in config.floors {
            ensure!(!floors.contains_key(&id), "duplicate floor {id}");
            let (floor, start) = read_floor(
                id,
                placements,
                stats,
                properties,
                prison.ambush,
                captain.trap(),
                passage.thief,
            )
            .with_context(|| format!("reading floor {id}"))?;
            floors.insert(id, floor);
            starts.insert(id, start);
        }
        let start = Location {
            floor: config.start_floor,
            at: *starts
                .get(&config.start_floor)
                .context("unknown start floor")?,
        };
        let mut links = HashMap::new();
        for link in config.stairs {
            let from = Location {
                floor: link.floor,
                at: TilePos::new(link.at[0], link.at[1]),
            };
            ensure!(link.floor != link.to, "same-floor stair at {from:?}");
            let marker = starts
                .get(&link.to)
                .with_context(|| format!("unknown destination floor {}", link.to))?;
            let to = Location {
                floor: link.to,
                at: link.landing.map_or(*marker, |[x, y]| TilePos::new(x, y)),
            };
            let source = floors.get(&from.floor).and_then(|floor| floor.get(from.at));
            // Only victory replaces this specific actor with a stair. Never
            // install that stair in the authored, pre-fight board.
            let earned_stair = from == gauntlet::CAPTAIN
                && to == magic_guard::ENTRY
                && matches!(source, Some(Tile::Enemy(e)) if e.id == 25);
            ensure!(
                matches!(source, Some(Tile::Stairs(_))) || earned_stair,
                "no stair at {from:?}"
            );
            ensure!(
                to.at.in_bounds() && floors[&to.floor].get(to.at).is_none(),
                "occupied or invalid landing {to:?}"
            );
            ensure!(
                links.insert(from, to).is_none(),
                "duplicate link at {from:?}"
            );
        }
        prison.validate(&floors)?;
        passage.validate(&floors)?;
        guard_gates.validate(&floors)?;
        captain.validate(&floors)?;
        let earthquake_masonry = placements
            .iter()
            .filter(|m| {
                m.level == super::earthquake::F37
                    && (m.kind, m.id) == (ResourceKind::Environment, 6)
            })
            .map(|m| TilePos::from_origin_centered(m.point.x, m.point.y))
            .collect();
        Ok(Self {
            start,
            handbook_cue: None,
            upper_thief: None,
            letter_thief: None,
            journal: Default::default(),
            enemy_names: properties
                .values()
                .filter(|p| p.kind == ResourceKind::Enemy && !p.name.is_empty())
                .map(|p| (p.id, p.name.clone()))
                .collect(),
            earthquake: None,
            flyer: None,
            stair_visits: None,
            down_flyer: None,
            wing_body: None,
            visited_f42: false,
            down_high: EnemyTile {
                id: super::down_flyer::HIGH_ID,
                stats: *stats
                    .get(&super::down_flyer::HIGH_ID)
                    .context("missing High Wizard")?,
            },
            clock: None,
            earthquake_masonry,
            pickaxe_breach: None,
            prison,
            ambush: None,
            tunnel: None,
            passage,
            guard_gates,
            captain,
            red_key_purchase: None,
            archmage: None,
            finale: super::finale::Encounter::new(
                *stats
                    .get(&super::finale::ID)
                    .context("missing true Demon King stats")?,
            ),
            plot18: None,
            puppet_cue: None,
            master_key: None,
            bomb_use: None,
            prison_blessing: None,
            demon: super::demon::Court::new(
                *stats
                    .get(&super::demon::GUARD)
                    .context("missing Magic Guard stats")?,
                *stats
                    .get(&super::demon::KING)
                    .context("missing Demon King stats")?,
            ),
            vampire: vampire::Phase::Dormant,
            knight_captain: knight_captain::Encounter::new(
                *stats
                    .get(&knight_captain::ID)
                    .context("missing Knight Captain stats")?,
            ),
            vampire_enemy: EnemyTile {
                id: vampire::ENEMY_ID,
                stats: *stats
                    .get(&vampire::ENEMY_ID)
                    .context("missing Vampire stats")?,
            },
            farewell: None,
            gauntlet: None,
            floors,
            links,
        })
    }

    pub fn floor(&self, id: i32) -> &Floor {
        &self.floors[&id]
    }

    /// The tile the player sees, including temporary actors in a dialogue.
    /// Movement, combat and checkpoints always use the underlying floor.
    pub(crate) fn displayed_tile(&self, site: Location) -> Option<Tile> {
        if site == self.passage.thief
            && matches!(
                self.upper_thief,
                Some(super::upper_thief::Scene::Leaving(_))
            )
        {
            return None;
        }
        if site == LETTER_PASSAGE.thief
            && matches!(
                self.letter_thief,
                Some(super::letter_thief::Scene::Leaving(_))
            )
        {
            return None;
        }
        let base = self.floor(site.floor).get(site.at).copied();
        match self.farewell {
            Some(cue) if site.floor == super::farewell::PLATE.floor => {
                super::farewell::project(cue, site, base)
            }
            _ => base,
        }
    }

    pub(super) fn set(&mut self, site: Location, tile: Tile) {
        self.floors
            .get_mut(&site.floor)
            .expect("loaded floor")
            .set(site.at, tile);
    }

    pub(super) fn clear(&mut self, site: Location) {
        self.floors
            .get_mut(&site.floor)
            .expect("loaded floor")
            .remove(site.at);
    }

    pub(super) fn defeat_enemy(
        &mut self,
        site: Location,
        enemy_id: u32,
    ) -> (Option<GateOpening>, Option<StoryBeat>) {
        if !matches!(self.floor(site.floor).get(site.at), Some(Tile::Enemy(e)) if e.id == enemy_id)
        {
            return (None, None);
        }
        if enemy_id == super::down_flyer::HIGH_ID && super::down_flyer::fights(self, site) {
            return (Some(super::down_flyer::victory(self, site)), None);
        }
        if site == super::archmage::BOSS && enemy_id == super::archmage::ID {
            return (
                super::archmage::defeat(self).then_some(GateOpening::Archmage),
                None,
            );
        }
        if site == dragon::CENTER && enemy_id == dragon::ID {
            dragon::defeat(self);
            return (Some(GateOpening::Dragon), None);
        }
        if site == octopus::CENTER && enemy_id == octopus::ID {
            octopus::release(self);
            return (Some(GateOpening::One(octopus::SEAL)), None);
        }
        if site == super::finale::ACTOR && enemy_id == super::finale::ID {
            return (None, Some(super::finale::victory(self)));
        }
        self.clear(site);
        if let Some(doors) = super::late_thief::victory(self, site, enemy_id) {
            return (Some(GateOpening::Prison(doors)), None);
        }
        if let Some(rewards) = guard_cache::victory(self, site, enemy_id) {
            return (Some(GateOpening::KeyCache(rewards)), None);
        }
        if let Some(pair) = knight_vault::victory(self, site, enemy_id) {
            return (Some(GateOpening::Pair(pair)), None);
        }
        if let Some(beat) = super::demon::victory(self, site, enemy_id) {
            return (None, Some(beat));
        }
        if let Some(beat) = vampire::victory(self, site, enemy_id) {
            return (None, Some(beat));
        }
        let (captain_door, dialogue) = self.captain.record_victory(site, enemy_id);
        if let Some(door) = captain_door {
            self.clear(door);
        }
        let guard_change = self
            .guard_gates
            .iter_mut()
            .find_map(|gate| gate.record_victory(&mut self.floors, site, enemy_id));
        (
            guard_change.or(captain_door).map(GateOpening::One),
            dialogue,
        )
    }

    pub(super) fn confirm_captain(
        &mut self,
        hero: Location,
        beat: CaptainBeat,
        stats: &super::PlayerStats,
    ) -> Option<Vec<Location>> {
        self.captain.confirm(&mut self.floors, hero, beat, stats)
    }

    pub(super) fn all_letters_revealed(&self) -> bool {
        foothold::all_letters_revealed(self.floor(23))
    }

    fn letter_passage_closed(&self) -> bool {
        self.floor(LETTER_PASSAGE.thief.floor)
            .get(LETTER_PASSAGE.thief.at)
            .is_some()
    }

    /// F7 must not enter a story-gated room sideways through its enclosing masonry.
    /// Ordinary walls elsewhere retain their normal developer behavior.
    pub(super) fn blocks_story_phasing(&self, from: Location, site: Location) -> bool {
        // Never phase into the NW clock enclosure or through its southern controller;
        // ordinary F39 corridor scenery keeps the usual developer behavior.
        let clock_enclosure = site.floor == 39
            && ((site.at.col <= 7 && site.at.row >= 3) || site.at == [5, 1].into());
        // F25 has a single authentic entry. Its surrounding masonry is never a shortcut.
        if site.floor == super::flyer::FLOOR
            || site.floor == super::finale::FLOOR
            || site.floor == 25
            || super::portal_corridor::blocks_phasing(site)
        {
            return true;
        }
        // Enter the lava chamber only through its paid door and genuinely cleared lava.
        if super::freeze::supports(site.floor) && site.at.row >= 1 {
            return true;
        }
        // Keep the unopened upper-floor side wings sealed even in dev mode.
        matches!(site.floor, 42 | 43 | super::wizard::ANTECHAMBER | super::wizard::EAST_AISLE | super::wizard::SOUTH_PASSAGE | super::wizard::EAST_ENTRY | super::wizard::RED_ENTRY) || octopus::blocks_phasing(self, site) || magic_guard::blocks_phasing(site) || (self.down_flyer.is_some_and(super::down_flyer::Phase::split) && site == super::down_flyer::CUT) || gauntlet::blocks_phasing(self, site) || clock_enclosure || shield_trap::blocks_phasing(site) || (site.floor == 37 && foothold::in_quake_treasury(site.at)) || super::late_thief::blocks_phasing(self, site) || guard_cache::blocks_phasing(site) || knight_vault::blocks_phasing(self, site) || (site.floor == LETTER_EXIT.floor
            && site.at.row < LETTER_PASSAGE.thief.at.row
            && (3..=7).contains(&site.at.col)
            && self.letter_passage_closed())
            || (site.floor == SLIME_SEAL.floor
                && site.at.row == SLIME_SEAL.at.row
                && self.floor(site.floor).get(SLIME_SEAL.at).is_some())
            // F32 has a single ordinary exit from its landing besides the down stair.
            || (from == knight_captain::LANDING
                && self.floor(from.floor).get(knight_captain::TRIGGER.at).is_some())
            // Do not enter the veteran treasury through its surrounding walls.
            || (site.floor == VETERAN_SEAL.floor && site.at.col <= 4 && (2..=5).contains(&site.at.row)
                && self.floor(site.floor).get(VETERAN_SEAL.at).is_some())
    }

    pub(super) fn landing(&self, stair: Location) -> Option<Location> {
        if stair == gauntlet::CAPTAIN && !gauntlet::complete(self) {
            return None;
        }
        if stair == LETTER_EXIT && self.letter_passage_closed() {
            return None;
        }
        if (stair == vampire::EXIT || stair.floor >= vampire::RETURN.floor)
            && self.vampire != vampire::Phase::Complete
        {
            return None;
        }
        if stair.floor == 48 && stair.at == [10, 0].into() {
            return self
                .links
                .get(&stair)
                .and_then(|_| f47_passage::return_pad(self));
        }
        self.links
            .get(&stair)
            .copied()
            .or_else(|| self.captain.exit(stair))
    }
}

fn key_color(environment_id: u32) -> Option<DoorColor> {
    match environment_id {
        1 => Some(DoorColor::Yellow),
        2 => Some(DoorColor::Blue),
        3 => Some(DoorColor::Red),
        _ => None,
    }
}

/// A tagged original still needs a known identity. No trigger, wall or arbitrary
/// actor can be turned into inert scenery by misspelling or adding a hold.
fn deferred_blocker(
    row: &MapResourceInfo,
    stats: &HashMap<u32, EnemyStats>,
    properties: &PropertyTable,
) -> Result<Blocker> {
    use ResourceKind::{Actor, Enemy, Environment, Item};
    ensure!(
        properties.contains_key(&(row.kind, row.id)),
        "missing resource {:?} {}",
        row.kind,
        row.id
    );
    Ok(match (row.kind, row.id) {
        (Environment, id) if let Some(color) = key_color(id) => Blocker::SealedGate(color),
        (Enemy, id) if stats.contains_key(&id) => Blocker::DormantEnemy(id),
        // Original key and ordinary consumable placements may be deferred.
        (Item, id @ 1..=8) => Blocker::DormantItem(id),
        (Actor, 45) => Blocker::OldMan,
        (kind, id) => bail!("cannot defer {kind:?} {id}"),
    })
}

fn read_floor(
    id: i32,
    placements: &[MapResourceInfo],
    stats: &HashMap<u32, EnemyStats>,
    properties: &PropertyTable,
    ambush: Location,
    captain_trap: Location,
    thief_passage: Location,
) -> Result<(Floor, TilePos)> {
    let mut floor = Floor::default();
    let mut start = None;
    let mut occupied = HashSet::new();
    let mut layered = layers::LayeredCell::for_floor(id, stats)?;
    let floor_jar = super::jar::on_floor(id);
    'placements: for m in placements.iter().filter(|m| m.level == id) {
        let upper_corridor = (22..=30).contains(&id);
        if matches!(id, 0 | 2 | 13 | 22..=43 | super::finale::FLOOR)
            || matches!(
                (id, m.kind, m.id),
                (4, ResourceKind::Environment, 2)
                    | (4, ResourceKind::Actor, 5)
                    | (5, ResourceKind::Item, 11)
                    | (6, ResourceKind::Actor, 4)
                    | (16, ResourceKind::Actor, 17)
            )
            || super::wizard::has_authored_board(id)
        {
            ensure!(
                m.point.x.fract() == 0.0 && m.point.y.fract() == 0.0,
                "off-grid placement on floor {id}"
            );
        }
        let at = TilePos::from_origin_centered(m.point.x, m.point.y);
        for cell in &mut layered {
            if cell.take(at, m)? {
                ensure!(
                    m.port_status == PortStatus::AsAuthored,
                    "cannot defer an authored overlay at {at:?}"
                );
                continue 'placements;
            }
        }
        ensure!(
            !(id == octopus::CENTER.floor
                && matches!(
                    (m.kind, m.id),
                    (ResourceKind::Enemy, octopus::ID) | (ResourceKind::Item, 13)
                )),
            "Octopus or Pickaxe outside their authored overlap"
        );
        ensure!(
            at.in_bounds() && occupied.insert(at),
            "invalid or overlapping placement at {at:?}"
        );
        if id == 0 {
            use super::lucky_coin::{ENTRY, EXIT, ITEM};
            let site = Location { floor: id, at };
            ensure!(
                matches!(
                    (site, m.kind, m.id),
                    (ENTRY, ResourceKind::Actor, 1)
                        | (ITEM, ResourceKind::Item, 18)
                        | (EXIT, ResourceKind::Environment, 7)
                ),
                "unexpected F0 placement at {at:?}"
            );
        }
        if id == super::finale::FLOOR {
            ensure!(
                super::finale::placement(at) == Some((m.kind, m.id)),
                "unexpected F50 placement at {at:?}"
            );
        }
        if super::wizard::has_authored_board(id) {
            ensure!(
                super::wizard::placement(id, at) == Some((m.kind, m.id)),
                "unexpected F{id} placement at {at:?}"
            );
        }
        if let Some((kind, expected_id, tile)) = foothold::required(id, at) {
            ensure!(
                (m.kind, m.id) == (kind, expected_id)
                    && m.point.x.fract() == 0.0
                    && m.point.y.fract() == 0.0,
                "unexpected placement for {tile:?} at {at:?}"
            );
            ensure!(
                m.port_status == PortStatus::AsAuthored,
                "cannot defer an authored landmark at {at:?}"
            );
            floor.set(at, tile);
            continue;
        }
        // Special tiles (including the F26 lava moat) were matched above.
        // A misplaced actor, trigger or reward must not gain a generic effect.
        if upper_corridor {
            ensure!(
                (m.kind, m.id) == (ResourceKind::Actor, 1)
                    || (id != 23 && (m.kind, m.id) == (ResourceKind::Environment, 6))
                    || ((Location { floor: id, at }) == super::archmage::BOSS
                        && (m.kind, m.id) == (ResourceKind::Enemy, super::archmage::ID))
                    || (id == 30
                        && m.kind == ResourceKind::Enemy
                        && at.row == 6
                        && matches!(at.col, 2..=4 | 6..=8)),
                "unexpected corridor placement at {at:?}"
            );
        }
        if matches!(id, 31 | 32) {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (id, m.kind, m.id),
                    (_, Actor, 1)
                        | (_, Environment, 1 | 6)
                        | (32, Environment, 2)
                        | (_, Item, 1 | 2 | 6..=8)
                        | (31, Item, 5)
                        | (_, Enemy, 18..=20 | 24)
                        | (31, Enemy, 13 | 22)
                        | (32, Enemy, 21)
                ),
                "unexpected upper-wing placement at {at:?}"
            );
        }
        if id == 33 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1)
                        | (Environment, 1 | 2 | 6)
                        | (Enemy, 13 | 18..=20 | 22)
                        | (Item, 1 | 5)
                ) || (m.kind, m.id, at) == (Item, 28, knight_vault::SWORD.at),
                "unexpected vault-floor placement at {at:?}"
            );
        }
        if id == 34 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!((m.kind, m.id),
                    (Actor, 1) | (Environment, 1 | 6)
                    | (Enemy, 1..=3 | 9 | 18..=20 | 22 | 24)
                    | (Item, 1 | 5..=8)),
                "unexpected cache-floor placement at {at:?}"
            );
        }
        if id == 35 {
            ensure!(
                matches!((m.kind, m.id), (ResourceKind::Actor, 1))
                    || (m.kind, m.id) == (ResourceKind::Item, 6)
                        && at.row == 6
                        && (4..=6).contains(&at.col),
                "unexpected Dragon-floor placement at {at:?}"
            );
        }
        if id == 36 {
            use ResourceKind::{Actor, Enemy, Environment};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1) | (Environment, 6) | (Enemy, 13 | 18..=20 | 22 | 24)
                ),
                "unexpected route-floor placement at {at:?}"
            );
        }
        if id == 37 {
            use ResourceKind::{Actor, Environment, Item};
            // Perimeter landmarks and the Pickaxe rooms are matched above.
            ensure!(
                matches!((m.kind, m.id), (Actor, 1) | (Environment, 6))
                    || (m.kind == ResourceKind::Enemy && foothold::quake_guard(at) == Some(m.id))
                    || (m.kind == Item
                        && matches!(m.id, 1..=3 | 5..=8)
                        && foothold::in_quake_treasury(at)),
                "unexpected treasury-floor placement at {at:?}"
            );
        }
        if id == 38 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1)
                        | (Environment, 1 | 6)
                        | (Enemy, 12 | 18..=22 | 24)
                        | (Item, 1 | 5 | 6 | 8)
                ) || (m.kind, m.id, at) == (Item, 29, shield_trap::SHIELD.at),
                "unexpected shield-floor placement at {at:?}"
            );
        }
        if id == 39 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1)
                        | (Environment, 6)
                        | (Enemy, 18..=20 | 22 | 24)
                        | (Item, 1 | 5 | 7 | 8)
                ),
                "unexpected clock-floor placement at {at:?}"
            );
        }
        if id == 43 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1) | (Environment, 6) | (Item, 1 | 2 | 5 | 6)
                ) || matches!(
                    (m.kind, m.id, at.col, at.row),
                    (Enemy, 27, 3, 7)
                        | (Enemy, 28, 1, 6)
                        | (Enemy, 28, 4, 4)
                        | (Enemy, 29, 1, 2)
                        | (Enemy, 29, 9, 1)
                        | (Enemy, 28, 4, 10)
                        | (Enemy, 31, 8, 10)
                        | (Enemy, 26, 8, 4)
                        | (Enemy, 30, 5, 2 | 8)
                        | (Enemy, 30, 6, 7)
                        | (Item, 31, 8, 7)
                ),
                "unexpected F43 placement at {at:?}"
            );
        }
        if id == 42 {
            use ResourceKind::{Actor, Enemy, Environment, Item};
            ensure!(
                matches!(
                    (m.kind, m.id),
                    (Actor, 1) | (Environment, 6) | (Enemy, 26..=29 | 31) | (Item, 1 | 2 | 6 | 8)
                ) || (m.kind, m.id, at) == (Enemy, 30, foothold::NORTH_KNIGHT.at)
                    || (m.kind, m.id, at) == (Item, 3, foothold::NORTH_RED.at),
                "unexpected F42 placement at {at:?}"
            );
        }
        if id == 40 {
            ensure!(
                gauntlet::placement(at) == Some((m.kind, m.id)),
                "unexpected F40 placement at {at:?}"
            );
        }
        // A hold changes contact, never the placement we just validated.
        if m.port_status == PortStatus::Deferred {
            let blocker = deferred_blocker(m, stats, properties)
                .with_context(|| format!("invalid deferred placement on F{id} at {at:?}"))?;
            floor.set(at, Tile::Blocker(blocker));
            continue;
        }
        let tile = match (m.kind, m.id) {
            (ResourceKind::Actor, 1) => {
                ensure!(start.replace(at).is_none(), "duplicate player marker");
                continue;
            }
            (ResourceKind::Actor, 11) if BLUE_KEY_MERCHANT == (Location { floor: id, at }) => {
                ensure!(
                    m.point.x.fract() == 0.0 && m.point.y.fract() == 0.0,
                    "off-grid blue-key merchant"
                );
                Tile::Story(StoryBeat::BlueKeyOffer)
            }
            (ResourceKind::Actor, 14) if thief_passage == (Location { floor: id, at }) => {
                Tile::Story(super::upper_thief::GREETING)
            }
            (ResourceKind::Actor, 19) if STONE_MAN_GUIDE == (Location { floor: id, at }) => {
                Tile::Story(StoryBeat::StoneManHint)
            }
            (ResourceKind::Actor, 46) if id == super::finale::FLOOR => super::finale::THIEF_TILE,
            (ResourceKind::Environment, 38) if id == super::finale::FLOOR => {
                Tile::Blocker(Blocker::Starscape)
            }
            (ResourceKind::Actor, 13) => Tile::Blocker(Blocker::Thief),
            (ResourceKind::Actor, 17)
                if (Location { floor: id, at }) == super::NotepadElder::HiddenRedKeys.site() =>
            {
                super::NotepadElder::HiddenRedKeys.tile()
            }
            (ResourceKind::Actor, 32) if (Location { floor: id, at }) == super::captives::GOLD => {
                Tile::Story(StoryBeat::CaptiveGold)
            }
            (ResourceKind::Actor, 33) if (Location { floor: id, at }) == super::captives::BOON => {
                Tile::Story(StoryBeat::CaptiveBoon)
            }
            (ResourceKind::Actor, 3) if (Location { floor: id, at }) == super::handbook::GIVER => {
                super::handbook::ACTOR
            }
            (ResourceKind::Actor, 4)
                if (Location { floor: id, at }) == super::NotepadElder::MerchantAdvice.site() =>
            {
                super::NotepadElder::MerchantAdvice.tile()
            }
            (ResourceKind::Actor, 5)
                if (Location { floor: id, at }) == super::NotepadElder::GuardDoors.site() =>
            {
                super::NotepadElder::GuardDoors.tile()
            }
            (ResourceKind::Actor, 3..=5) => Tile::Blocker(Blocker::OldMan),
            (ResourceKind::Actor, actor)
                if matches!(actor, 15 | 16) || floor_jar.is_some_and(|jar| jar.actor == actor) =>
            {
                if let Some(jar) = floor_jar.filter(|j| j.actor == m.id || j.site.at == at) {
                    ensure!(
                        m.id == jar.actor
                            && at == jar.site.at
                            && m.point.x.fract() == 0.0
                            && m.point.y.fract() == 0.0,
                        "invalid jar placement on F{id} at {at:?}"
                    );
                    Tile::Story(jar.offer)
                } else {
                    Tile::Blocker(Blocker::Shop)
                }
            }
            (ResourceKind::Actor, 7..=9 | 11) => Tile::Blocker(Blocker::Merchant),
            (ResourceKind::Environment, id) if let Some(color) = key_color(id) => Tile::Door(color),
            (ResourceKind::Environment, 4 | 5) => Tile::Blocker(Blocker::MagicDoor),
            (ResourceKind::Environment, 6) => Tile::Wall,
            (ResourceKind::Environment, 7) => Tile::Stairs(Stair::Up),
            (ResourceKind::Environment, 8) => Tile::Stairs(Stair::Down),
            (ResourceKind::Environment, 10) if ambush == (Location { floor: id, at }) => {
                Tile::Story(StoryBeat::Ambush)
            }
            (ResourceKind::Environment, 13) if captain_trap == (Location { floor: id, at }) => {
                Tile::Story(StoryBeat::Captain(CaptainBeat::Muster))
            }
            (ResourceKind::Environment, 11) => Tile::Blocker(Blocker::IronDoor),
            (ResourceKind::Environment, 12) => Tile::SecretDoor,
            (ResourceKind::Environment, 15) => Tile::Lava,
            (ResourceKind::Item, 1) => Tile::Item(ItemKind::YellowKey),
            (ResourceKind::Item, 2) => Tile::Item(ItemKind::BlueKey),
            (ResourceKind::Item, 3) => Tile::Item(ItemKind::RedKey),
            (ResourceKind::Item, 4) if (Location { floor: id, at }) == master_key::ITEM => {
                Tile::Item(ItemKind::MasterKey)
            }
            (ResourceKind::Item, 5) => Tile::Item(ItemKind::Potion(200)),
            (ResourceKind::Item, 6) => Tile::Item(ItemKind::LARGE_POTION),
            (ResourceKind::Item, 7) => Tile::Item(ItemKind::RED_GEM),
            (ResourceKind::Item, 8) => Tile::Item(ItemKind::BLUE_GEM),
            (ResourceKind::Item, 21) if (Location { floor: id, at }) == super::flyer::ITEM => {
                Tile::Item(ItemKind::UpFlyer)
            }
            (ResourceKind::Item, 18) if (Location { floor: id, at }) == super::lucky_coin::ITEM => {
                Tile::Item(ItemKind::LuckyCoin)
            }
            (ResourceKind::Item, 9) if (Location { floor: id, at }) == super::scepter::ITEM => {
                Tile::Item(ItemKind::PharaohScepter)
            }
            (ResourceKind::Item, 11) if (Location { floor: id, at }) == super::notepad::ITEM => {
                Tile::Item(ItemKind::Notepad)
            }
            (ResourceKind::Item, item_id @ (24 | 26 | 28 | 30 | 32))
                if match item_id {
                    28 => knight_vault::SWORD == (Location { floor: id, at }),
                    30 => pickaxe_cache::SWORD == (Location { floor: id, at }),
                    32 => super::freeze::SWORD == (Location { floor: id, at }),
                    _ => true,
                } =>
            {
                Tile::Item(ItemKind::Weapon {
                    kind: match item_id {
                        24 => super::Weapon::IronSword,
                        26 => super::Weapon::SilverSword,
                        28 => super::Weapon::KnightSword,
                        30 => super::Weapon::JadeSword,
                        _ => super::Weapon::SacredSword,
                    },
                    attack_bonus: properties
                        .get(&(m.kind, m.id))
                        .and_then(|p| p.attack_bonus)
                        .filter(|&bonus| bonus > 0)
                        .with_context(|| {
                            format!("missing or invalid AttackBonus for sword {item_id}")
                        })?,
                })
            }
            (ResourceKind::Item, item_id @ (25 | 27 | 29 | 31 | 33))
                if match item_id {
                    29 => shield_trap::SHIELD == (Location { floor: id, at }),
                    31 => foothold::JADE_SHIELD == (Location { floor: id, at }),
                    33 => super::flyer::SHIELD == (Location { floor: id, at }),
                    _ => true,
                } =>
            {
                Tile::Item(ItemKind::Shield {
                    kind: match item_id {
                        25 => super::Shield::IronShield,
                        27 => super::Shield::SilverShield,
                        29 => super::Shield::KnightShield,
                        31 => super::Shield::JadeShield,
                        _ => super::Shield::SacredShield,
                    },
                    defense_bonus: properties
                        .get(&(m.kind, m.id))
                        .and_then(|p| p.defense_bonus)
                        .filter(|&bonus| bonus > 0)
                        .with_context(|| {
                            format!("missing or invalid DefenseBonus for shield {item_id}")
                        })?,
                })
            }
            (ResourceKind::Enemy, id) => Tile::Enemy(EnemyTile {
                id,
                stats: *stats
                    .get(&id)
                    .with_context(|| format!("missing stats for enemy {id}"))?,
            }),
            (kind, id) => bail!("unhandled {kind:?} {id} at {at:?}"),
        };
        floor.set(at, tile);
    }
    for cell in layered {
        cell.finish(&mut floor)?;
    }
    if id == 0 {
        use super::lucky_coin::{ENTRY, EXIT, ITEM};
        ensure!(
            start == Some(ENTRY.at)
                && floor.get(ITEM.at) == Some(&Tile::Item(ItemKind::LuckyCoin))
                && floor.get(EXIT.at) == Some(&Tile::Stairs(Stair::Up)),
            "incomplete F0 room"
        );
    }
    for (site, tile) in super::notepad::SITES {
        if id == site.floor {
            ensure!(
                floor.get(site.at) == Some(&tile),
                "missing Notepad landmark at {site:?}"
            );
        }
    }
    if id == super::handbook::GIVER.floor {
        ensure!(
            floor.get(super::handbook::GIVER.at) == Some(&super::handbook::ACTOR),
            "missing F3 Handbook giver"
        );
    }
    if id == super::scepter::ITEM.floor {
        ensure!(
            floor.get(super::scepter::ITEM.at) == Some(&Tile::Item(ItemKind::PharaohScepter))
                && floor.get(super::scepter::OLD_FOOTING.at).is_none(),
            "missing F1 Scepter or obstructed legacy footing"
        );
    }
    if id == super::freeze::FLOOR {
        ensure!(
            floor.get(super::freeze::SWORD.at) == Some(&Tile::Item(super::freeze::ITEM))
                && floor.get([5, 1].into()) == Some(&Tile::Door(DoorColor::Yellow))
                && floor.iter().filter(|(_, t)| **t == Tile::Lava).count() == 80,
            "invalid F13 lava chamber"
        );
    }
    if let Some(jar) = floor_jar {
        ensure!(
            floor.get(jar.site.at) == Some(&Tile::Story(jar.offer)),
            "missing F{id} jar"
        );
    }
    if id == super::jar::CLAY.site.floor {
        ensure!(
            floor.get(super::jar::CLAY_DOOR) == Some(&Tile::Door(DoorColor::Blue)),
            "missing F4 jar room's blue door"
        );
    }
    if id == BLUE_KEY_MERCHANT.floor {
        ensure!(
            floor.get(BLUE_KEY_MERCHANT.at) == Some(&Tile::Story(StoryBeat::BlueKeyOffer)),
            "missing blue-key merchant"
        );
    }
    if id == STONE_MAN_GUIDE.floor {
        ensure!(
            floor.get(STONE_MAN_GUIDE.at) == Some(&Tile::Story(StoryBeat::StoneManHint)),
            "missing Stone Man guide"
        );
    }
    if let Some(marker) = foothold::entry_marker(id) {
        ensure!(start == Some(marker), "invalid floor {id} landing marker");
    }
    foothold::validate_layout(id, &floor)?;
    if id == super::wizard::EAST_AISLE {
        master_key::validate_layout(&floor)?;
        f46_passage::validate_layout(&floor)?;
    }
    if id == super::finale::FLOOR {
        super::finale::validate_layout(&floor, start)?;
    }
    if id == 2 {
        super::late_thief::validate_prison(&floor)?;
    }
    if id == octopus::CENTER.floor {
        octopus::validate(&floor)?;
    }
    if id == 35 {
        ensure!(
            floor.get(super::late_thief::FRIEND.at).is_none(),
            "occupied returning thief spawn"
        );
        dragon::cover(&mut floor)?;
    }
    Ok((floor, start.context("missing player marker")?))
}

#[cfg(test)]
mod tests;
