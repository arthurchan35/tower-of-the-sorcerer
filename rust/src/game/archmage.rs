//! F25's Red is an ordinary door. Only the original Archmage's defeat releases
//! four ground keys. Date the payment and pickups against the other Red gates:
//! either this chamber or the F49 prize can legitimately fund the other.
use super::{DoorColor, Floor, ItemKind, Location, Stair, Tile, TilePos, Tower};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}
pub(super) const ID: u32 = 17;
pub(super) const DOOR: Location = site(25, 5, 1);
pub(super) const WARNING: Location = site(25, 5, 2);
pub(super) const BOSS: Location = site(25, 5, 5);
pub(super) const PRIZES: [Location; 4] = [
    site(25, 3, 3),
    site(25, 4, 3),
    site(25, 6, 3),
    site(25, 7, 3),
];
pub(super) const F38_RED: Location = site(38, 2, 10);

pub(super) fn owns(s: Location) -> bool {
    s.floor == 25 && ([DOOR, WARNING, BOSS].contains(&s) || PRIZES.contains(&s))
}

// North first. Missing masonry must not become a second entrance around the
// paid Red or warning. Never overwrite an authored site when spawning prizes.
pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    let rows = [
        b"...........",
        b"...#####...",
        b"..##...##..",
        b".##.....##.",
        b".#..#.#..#.",
        b".#...M...#.",
        b".#..#.#..#.",
        b".##.....##.",
        b"..##.t.##..",
        b".v.##R##...",
        b"^..........",
    ];
    for (row, cols) in rows.into_iter().rev().enumerate() {
        for (col, ch) in cols.iter().enumerate() {
            let at = TilePos::new(col as i32, row as i32);
            let cell = floor.get(at);
            let valid = match ch {
                b'#' => cell == Some(&Tile::Wall),
                b'M' => matches!(cell, Some(Tile::Enemy(e)) if e.id == ID),
                b't' => cell == Some(&Tile::Story(super::story::StoryBeat::ArchmageWarning)),
                b'R' => cell == Some(&Tile::Door(DoorColor::Red)),
                b'v' => cell == Some(&Tile::Stairs(Stair::Down)),
                b'^' => cell == Some(&Tile::Stairs(Stair::Up)),
                _ => cell.is_none(),
            };
            ensure!(valid, "invalid F25 chamber at {at:?}");
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Epoch {
    BeforeF38,
    BeforeF40,
    BeforeF49,
    AfterF49Gate,
    AfterF49Prize,
}
impl Epoch {
    pub(super) fn now(tower: &Tower) -> Self {
        let open = |s: Location| tower.floor(s.floor).get(s.at).is_none();
        if super::demon::red_claimed(tower) {
            Self::AfterF49Prize
        } else if open(super::wizard::RED_GATE) {
            Self::AfterF49Gate
        } else if open(super::gauntlet::DOOR) {
            Self::BeforeF49
        } else if open(F38_RED) {
            Self::BeforeF40
        } else {
            Self::BeforeF38
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Phase {
    Paid,
    Warned,
    Defeated { claimed: [Option<Epoch>; 4] },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub(super) paid: Epoch,
    pub(super) phase: Phase,
}
impl Receipt {
    pub(super) fn claims(self) -> [Option<Epoch>; 4] {
        match self.phase {
            Phase::Defeated { claimed } => claimed,
            _ => [None; 4],
        }
    }
    // Net contribution through a *historical* paid gate, not today's wallet.
    pub(super) fn net_until(self, epoch: Epoch) -> i64 {
        let count = self
            .claims()
            .into_iter()
            .flatten()
            .filter(|&date| date <= epoch)
            .count();
        count as i64 - i64::from(self.paid <= epoch)
    }
    /// Stage only on a fresh bundled board. No historical reward is paid on load.
    pub(super) fn restore(self, tower: &mut Tower, attack: i32) -> Result<()> {
        let now = Epoch::now(tower);
        ensure!(
            self.paid <= now
                && self
                    .claims()
                    .into_iter()
                    .flatten()
                    .all(|e| self.paid <= e && e <= now),
            "impossible F25 Red history"
        );
        tower.clear(DOOR);
        if self.phase != Phase::Paid {
            tower.clear(WARNING);
        }
        if let Phase::Defeated { claimed } = self.phase {
            ensure!(
                matches!(tower.floor(25).get(BOSS.at), Some(Tile::Enemy(e)) if e.id == ID && attack > e.stats.defense),
                "undamageable Archmage victory"
            );
            release(tower, claimed);
        }
        tower.archmage = Some(self);
        Ok(())
    }
}

pub(super) fn pay(tower: &mut Tower) {
    tower.archmage = Some(Receipt {
        paid: Epoch::now(tower),
        phase: Phase::Paid,
    });
}
pub(super) fn ready(tower: &Tower, phase: Phase) -> bool {
    tower.archmage.is_some_and(|r| r.phase == phase) && tower.floor(25).get(DOOR.at).is_none()
}
pub(super) fn warn(tower: &mut Tower) {
    tower.archmage.as_mut().unwrap().phase = Phase::Warned;
    tower.clear(WARNING);
}
fn release(tower: &mut Tower, claimed: [Option<Epoch>; 4]) {
    tower.clear(BOSS);
    for (s, date) in PRIZES.into_iter().zip(claimed) {
        if date.is_none() {
            tower.set(s, Tile::Item(ItemKind::RedKey));
        }
    }
}
pub(super) fn defeat(tower: &mut Tower) -> bool {
    if !ready(tower, Phase::Warned) || tower.floor(25).get(WARNING.at).is_some() {
        return false;
    }
    tower.archmage.as_mut().unwrap().phase = Phase::Defeated { claimed: [None; 4] };
    release(tower, [None; 4]);
    true
}
pub(super) fn collect(tower: &mut Tower, index: usize) -> bool {
    let now = Epoch::now(tower);
    if let Some(Receipt {
        phase: Phase::Defeated { claimed },
        ..
    }) = &mut tower.archmage
        && claimed[index].is_none()
    {
        claimed[index] = Some(now);
        true
    } else {
        false
    }
}
