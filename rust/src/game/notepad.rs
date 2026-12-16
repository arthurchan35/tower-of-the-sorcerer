//! Only a one-shot conversation heard while holding the F5 Notepad becomes a note.
use super::{
    ItemKind, Location, Tile, TilePos, Tower, TurnRules,
    story::{Confirmation, StoryBeat},
};
use serde::{Deserialize, Serialize};

use super::story::{EARLY_BLUE_MERCHANT, EARLY_YELLOW_MERCHANT};

pub(super) const ITEM: Location = Location {
    floor: 5,
    at: TilePos { col: 3, row: 2 },
};

/// Only authored, heard lines can enter a journal. Its order is the player's, not the floor order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Note {
    F4GuardDoors,
    F6ElderTrading,
    F6MerchantBosses,
    F7MerchantDefense,
    F16HiddenRedKeys,
    F33SlowDown,
    F45HiddenFloor,
    F46Symmetry,
    F48DiceSeal,
}

impl Note {
    pub(super) const fn speaker(self) -> Location {
        match self {
            Self::F4GuardDoors => Elder::GuardDoors.site(),
            Self::F6ElderTrading => Elder::MerchantAdvice.site(),
            Self::F6MerchantBosses => EARLY_BLUE_MERCHANT,
            Self::F7MerchantDefense => EARLY_YELLOW_MERCHANT,
            Self::F16HiddenRedKeys => Elder::HiddenRedKeys.site(),
            Self::F33SlowDown => Elder::SlowDown.site(),
            Self::F45HiddenFloor => Elder::HiddenFloor.site(),
            Self::F46Symmetry => Elder::Symmetry.site(),
            Self::F48DiceSeal => Elder::DiceSeal.site(),
        }
    }

    pub(super) const fn line(self) -> &'static str {
        match self {
            Self::F48DiceSeal => {
                "F48 ELDER\nThe five dots on a die form a sealing spell. Remember that pattern when you face the Demon King."
            }
            Self::F46Symmetry => "F46 ELDER\nFloor 41 is actually symmetrical from left to right.",
            Self::F45HiddenFloor => {
                "F45 ELDER\nFloor 44 is hidden in another world. Only a secret artifact can take you there."
            }
            Self::F33SlowDown => "F33 ELDER\nDon't rush. Slow down.",
            Self::F16HiddenRedKeys => {
                "F16 ELDER\nI've heard there are two hidden red keys in this tower."
            }
            Self::F4GuardDoors => {
                "F4 ELDER\nKeys cannot open some doors. Defeat their guards to open them."
            }
            Self::F6ElderTrading => {
                "F6 ELDER\nAfter buying something, speak to the merchant again for useful information."
            }
            Self::F7MerchantDefense => {
                "F7 MERCHANT\nImprove defense first. Raise attack only when it is below enemy defense."
            }
            Self::F6MerchantBosses => {
                "F6 MERCHANT\nThe tower has 50 floors. Every ten floors a boss guards the way. Defeat it to enter the next area."
            }
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(transparent)]
pub(super) struct Journal(Vec<Note>);

impl Journal {
    pub(super) fn entries(&self) -> impl ExactSizeIterator<Item = Note> + '_ {
        self.0.iter().copied()
    }

    /// Typed IDs bound the journal; a speaker cannot add the same entry twice.
    pub(super) fn record(&mut self, note: Note) -> bool {
        if self.0.contains(&note) {
            return false;
        }
        self.0.push(note);
        true
    }
}

impl<'de> Deserialize<'de> for Journal {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Notes;
        impl<'de> serde::de::Visitor<'de> for Notes {
            type Value = Journal;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("distinct authored notes in discovery order")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Journal, A::Error> {
                let mut journal = Journal::default();
                while let Some(note) = seq.next_element()? {
                    if !journal.record(note) {
                        return Err(serde::de::Error::custom("repeated Notepad entry"));
                    }
                }
                Ok(journal)
            }
        }
        deserializer.deserialize_seq(Notes)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Elder {
    GuardDoors,
    MerchantAdvice,
    HiddenRedKeys,
    SlowDown,
    HiddenFloor,
    Symmetry,
    DiceSeal,
}

impl Elder {
    pub(super) const fn site(self) -> Location {
        match self {
            Self::DiceSeal => super::tower::f48_chamber::ELDER,
            Self::Symmetry => Location {
                floor: 46,
                at: TilePos { col: 7, row: 2 },
            },
            Self::HiddenFloor => Location {
                floor: 45,
                at: TilePos { col: 8, row: 5 },
            },
            Self::SlowDown => Location {
                floor: 33,
                at: TilePos { col: 3, row: 8 },
            },
            Self::HiddenRedKeys => Location {
                floor: 16,
                at: TilePos { col: 0, row: 0 },
            },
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

    const fn note(self) -> Note {
        match self {
            Self::HiddenRedKeys => Note::F16HiddenRedKeys,
            Self::SlowDown => Note::F33SlowDown,
            Self::HiddenFloor => Note::F45HiddenFloor,
            Self::Symmetry => Note::F46Symmetry,
            Self::DiceSeal => Note::F48DiceSeal,
            Self::GuardDoors => Note::F4GuardDoors,
            Self::MerchantAdvice => Note::F6ElderTrading,
        }
    }

    pub(super) const fn line(self) -> &'static str {
        self.note().line()
    }

    pub(super) const fn tile(self) -> Tile {
        Tile::Story(StoryBeat::NotepadClue(self))
    }

    pub(super) fn can_speak(
        self,
        tower: &Tower,
        hero: Location,
        stats: &super::PlayerStats,
        rules: TurnRules,
    ) -> bool {
        if self == Self::DiceSeal {
            use super::tower::f48_chamber;
            return tower.prison.escaped(tower)
                && f48_chamber::may_touch(tower, hero, self.site(), stats, rules)
                && f48_chamber::safe_standing(tower, hero, stats);
        }
        can_touch(tower, hero, self.site(), rules)
    }

    pub(super) fn confirm(
        self,
        tower: &mut Tower,
        hero: Location,
        stats: &super::PlayerStats,
        rules: TurnRules,
    ) -> Option<Confirmation> {
        let site = self.site();
        if tower.floor(site.floor).get(site.at) != Some(&self.tile())
            || !self.can_speak(tower, hero, stats, rules)
        {
            return None;
        }
        let recorded = tower.has_notepad();
        if recorded {
            tower.journal.record(self.note());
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

pub(super) const SITES: [(Location, Tile); 7] = [
    (ITEM, Tile::Item(ItemKind::Notepad)),
    (Elder::GuardDoors.site(), Elder::GuardDoors.tile()),
    (Elder::MerchantAdvice.site(), Elder::MerchantAdvice.tile()),
    (Elder::HiddenRedKeys.site(), Elder::HiddenRedKeys.tile()),
    (Elder::SlowDown.site(), Elder::SlowDown.tile()),
    (Elder::HiddenFloor.site(), Elder::HiddenFloor.tile()),
    (Elder::Symmetry.site(), Elder::Symmetry.tile()),
];

pub(super) fn can_touch(tower: &Tower, hero: Location, site: Location, rules: TurnRules) -> bool {
    !rules.invulnerable
        && !rules.no_clip
        && hero.floor == site.floor
        && tower.prison.escaped(tower)
        && tower.ordinary_berths(site).any(|berth| berth == hero)
}
