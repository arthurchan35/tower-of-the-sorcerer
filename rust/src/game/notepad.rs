//! Only a one-shot conversation heard while holding the F5 Notepad becomes a note.
use super::{
    ItemKind, Location, Tile, TilePos, Tower, TurnRules,
    story::{Confirmation, StoryBeat},
};
use serde::{Deserialize, Serialize};

pub(super) const ITEM: Location = Location {
    floor: 5,
    at: TilePos { col: 3, row: 2 },
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Elder {
    GuardDoors,
    MerchantAdvice,
}

impl Elder {
    pub(super) const fn site(self) -> Location {
        match self {
            Self::GuardDoors => Location {
                floor: 4,
                at: TilePos { col: 9, row: 10 },
            },
            Self::MerchantAdvice => Location {
                floor: 6,
                at: TilePos { col: 3, row: 3 },
            },
        }
    }

    pub(super) const fn line(self) -> &'static str {
        match self {
            Self::GuardDoors => {
                "F4 ELDER\nKeys cannot open some doors. Defeat their guards to open them."
            }
            Self::MerchantAdvice => {
                "F6 ELDER\nAfter buying something, speak to the merchant again for useful information."
            }
        }
    }

    pub(super) const fn tile(self) -> Tile {
        Tile::Story(StoryBeat::NotepadClue(self))
    }

    pub(super) fn confirm(
        self,
        tower: &mut Tower,
        hero: Location,
        rules: TurnRules,
    ) -> Option<Confirmation> {
        let site = self.site();
        if tower.floor(site.floor).get(site.at) != Some(&self.tile())
            || !can_touch(tower, hero, site, rules)
        {
            return None;
        }
        let recorded = tower.has_notepad();
        if recorded {
            match self {
                Self::GuardDoors => {
                    tower.f4_guard_note = Some(if tower.f6_merchant_note {
                        GuardNote::AfterF6
                    } else {
                        GuardNote::First
                    })
                }
                Self::MerchantAdvice => tower.f6_merchant_note = true,
            }
        }
        tower.clear(site);
        Some(Confirmation {
            next: None,
            changes: vec![site],
            status: if recorded {
                "The elder leaves. His advice is in your Notepad."
            } else {
                "The elder leaves."
            }
            .into(),
        })
    }
}

pub(super) const SITES: [(Location, Tile); 3] = [
    (ITEM, Tile::Item(ItemKind::Notepad)),
    (Elder::GuardDoors.site(), Elder::GuardDoors.tile()),
    (Elder::MerchantAdvice.site(), Elder::MerchantAdvice.tile()),
];

/// V11 already records F6 as a boolean. Only F4's position in the journal is new.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum GuardNote {
    First,
    AfterF6,
}

pub(super) fn can_touch(tower: &Tower, hero: Location, site: Location, rules: TurnRules) -> bool {
    !rules.invulnerable
        && !rules.no_clip
        && hero.floor == site.floor
        && tower.prison.escaped(tower)
        && tower.ordinary_berths(site).any(|berth| berth == hero)
}
