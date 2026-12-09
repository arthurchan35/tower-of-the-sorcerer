//! Project the late thief independently of the original prison escape. No
//! separate phase is serialized: the actor tiles and wall are the journal.
use super::*;

#[derive(Clone, Copy)]
enum Visit {
    Unseen,
    Jailed,
    RescuedAway,
    Returned,
    Departed,
}

pub(super) struct Progress {
    visit: Visit,
    defeated: [bool; 2],
    modern: bool,
}

impl Progress {
    pub(super) fn project(
        staged: &mut Tower,
        modern: bool,
        visited: bool,
        hero: Location,
        changes: &BTreeMap<Location, Cell>,
        empty: &impl Fn(Location) -> bool,
    ) -> Result<Self> {
        use late_thief::{DOORS, FRIEND, GUARDS, JAIL, WALL};
        let defeated = GUARDS.map(empty);
        let jailed = changes.get(&JAIL) == Some(&Cell::JailedAgain);
        let returned = changes.get(&FRIEND) == Some(&Cell::DragonFarewell);
        let dug = empty(WALL);
        // Upstairs progress requires the dug passage, not the optional farewell.
        ensure!(
            (hero.floor < 36 && changes.keys().all(|s| s.floor < 36)) || dug,
            "upper floor before the F35 rescue passage"
        );
        let visit = match (visited, jailed, returned, dug) {
            (false, false, false, false) => Visit::Unseen,
            (true, true, false, false) => Visit::Jailed,
            (true, false, true, false) if hero.floor != 35 => Visit::RescuedAway,
            (true, false, true, true) => Visit::Returned,
            (true, false, false, true) => Visit::Departed,
            _ => bail!("inconsistent late thief and passage"),
        };
        if modern && defeated == [true; 2] {
            late_thief::open_doors(staged);
        }
        if matches!(
            visit,
            Visit::RescuedAway | Visit::Returned | Visit::Departed
        ) {
            ensure!(
                DOORS.iter().all(|s| staged.floor(2).get(s.at).is_none()),
                "rescue behind closed prison doors"
            );
        }
        if jailed {
            staged.set(JAIL, Tile::Story(StoryBeat::JailedAgain));
        }
        if returned {
            staged.set(FRIEND, Tile::Story(StoryBeat::DragonFarewell));
        }
        if dug {
            staged.clear(WALL);
        }
        Ok(Self {
            visit,
            defeated,
            modern,
        })
    }

    pub(super) fn friend_present(&self) -> bool {
        matches!(self.visit, Visit::RescuedAway | Visit::Returned)
    }

    pub(super) fn validate_and_migrate(
        self,
        checkpoint: &Checkpoint,
        baseline: &Tower,
        staged: &mut Tower,
        empty: &impl Fn(Location) -> bool,
    ) -> Result<()> {
        let prison = late_thief::prison_reachable(staged, empty(staged.prison.ambush));
        ensure!(
            checkpoint.hero.floor != 2 || prison.contains(&checkpoint.hero.at),
            "unreachable prison hero"
        );
        for d in checkpoint.cells.iter().filter(|d| d.site.floor == 2) {
            if matches!(
                baseline.floor(2).get(d.site.at),
                Some(Tile::Item(_) | Tile::Enemy(_))
            ) {
                ensure!(
                    prison.contains(&d.site.at),
                    "unreachable prison guard or pickup"
                );
            }
        }
        ensure!(
            !self.defeated.contains(&true) || empty(late_thief::BLUE),
            "defeated prison guard behind unpaid blue door"
        );
        if empty(late_thief::BLUE) {
            // Every blue pickup, paid door and the one F15 sale. Do not require
            // the walkthrough's choice of key source or particular inventory count.
            let balance: i64 = board_cells(baseline)
                .map(|s| {
                    let before = baseline.floor(s.floor).get(s.at);
                    let after = staged.floor(s.floor).get(s.at);
                    match before {
                        Some(Tile::Item(ItemKind::BlueKey)) if after.is_none() => 1,
                        Some(Tile::Door(DoorColor::Blue)) if after.is_none() => -1,
                        Some(Tile::Story(StoryBeat::BlueKeyOffer)) if before != after => 1,
                        _ => 0,
                    }
                })
                .sum();
            ensure!(
                balance == i64::from(checkpoint.stats.blue_keys),
                "unfunded prison blue entrance"
            );
        }
        if matches!(
            self.visit,
            Visit::RescuedAway | Visit::Returned | Visit::Departed
        ) {
            ensure!(
                prison.contains(&late_thief::JAIL.at),
                "late thief rescued from an unreachable cell"
            );
        }
        // The old release let both guards die but kept all six doors inert.
        // Only upgrade after validating both the old deltas and the old hero.
        if !self.modern && self.defeated == [true; 2] {
            late_thief::open_doors(staged);
        }
        Ok(())
    }
}
