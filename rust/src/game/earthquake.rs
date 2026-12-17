//! The F47 merchant gives Item14 directly. Its first supported destination
//! is the F37 treasury: opening masonry and taking loose prizes are separate turns.
use super::{Location, Tile, TilePos, Tower, TurnRules, archmage::Epoch, wizard};
use serde::{Deserialize, Serialize};

pub(super) const COUNTER: Location = Location {
    floor: 47,
    at: TilePos { col: 4, row: 9 },
};
pub(super) const F37: i32 = 37;
pub(super) const RED: Location = Location {
    floor: F37,
    at: TilePos { col: 6, row: 6 },
};
pub(super) const PRICE: i32 = 4000;

// A F37 key newly reached after F47 is not an early F37 key. F25 admission
// and a pickup can both occur during one gate epoch, so retain their order.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RedClaim {
    pub epoch: Epoch,
    pub after_f25: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Scroll {
    Held,
    SpentF37 { red: Option<RedClaim> },
}

impl Scroll {
    pub(super) fn spent(self) -> bool {
        matches!(self, Self::SpentF37 { .. })
    }
    pub(super) fn red(self) -> Option<RedClaim> {
        match self {
            Self::SpentF37 { red } => red,
            Self::Held => None,
        }
    }
}

pub(super) fn can_shop(tower: &Tower, hero: Location, rules: TurnRules) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && hero.floor == COUNTER.floor
        && hero.at.in_bounds()
        && (hero.at.col - COUNTER.at.col).abs() + (hero.at.row - COUNTER.at.row).abs() == 1
        && tower.floor(hero.floor).get(hero.at).is_none()
        && (if crate::game::tower::f47_passage::extended(tower) {
            crate::game::tower::f47_passage::historically_open(tower, hero)
        } else {
            tower
                .floor(wizard::NW_YELLOW.floor)
                .get(wizard::NW_YELLOW.at)
                .is_none()
                && tower
                    .floor(wizard::high::ANCHOR.floor)
                    .get(wizard::high::ANCHOR.at)
                    .is_none()
                && tower
                    .floor(wizard::high::PIN.floor)
                    .get(wizard::high::PIN.at)
                    .is_none()
        })
}

pub(super) fn use_scroll(tower: &mut Tower, hero: Location, rules: TurnRules) -> Vec<Location> {
    if tower.earthquake != Some(Scroll::Held)
        || !matches!(
            tower.floor(COUNTER.floor).get(COUNTER.at),
            None | Some(Tile::Story(super::story::StoryBeat::EarthquakeTip))
        )
        || hero.floor != F37
        || rules.no_clip
        || rules.invulnerable
        || !hero.at.in_bounds()
        || tower.floor(hero.floor).get(hero.at).is_some()
    {
        return vec![];
    }
    let walls = open_masonry(tower);
    if !walls.is_empty() {
        tower.earthquake = Some(Scroll::SpentF37 { red: None });
    }
    walls
}

/// Shared by the turn and cold projection. Update only source Env6 cells
/// that are still ordinary walls; never synthesize or consume a pickup.
pub(super) fn open_masonry(tower: &mut Tower) -> Vec<Location> {
    let walls = tower
        .earthquake_masonry
        .iter()
        .copied()
        .filter(|at| tower.floor(F37).get(*at) == Some(&Tile::Wall))
        .map(|at| Location { floor: F37, at })
        .collect::<Vec<_>>();
    for &wall in &walls {
        tower.clear(wall);
    }
    walls
}

pub(super) fn record_pickup(tower: &mut Tower, site: Location) {
    if site == RED && matches!(tower.earthquake, Some(Scroll::SpentF37 { .. })) {
        tower.earthquake = Some(Scroll::SpentF37 {
            red: Some(RedClaim {
                epoch: Epoch::now(tower),
                after_f25: tower.archmage.is_some(),
            }),
        });
    }
}
