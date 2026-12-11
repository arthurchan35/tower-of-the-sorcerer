//! The F5 item records the elder only if it is already held when he leaves.
use super::{
    ItemKind, Location, Tile, TilePos, Tower, TurnRules,
    story::{Confirmation, StoryBeat},
};

pub(super) const ITEM: Location = Location {
    floor: 5,
    at: TilePos { col: 3, row: 2 },
};
pub(super) const ELDER: Location = Location {
    floor: 6,
    at: TilePos { col: 3, row: 3 },
};
pub(super) const SITES: [(Location, Tile); 2] = [
    (ITEM, Tile::Item(ItemKind::Notepad)),
    (ELDER, Tile::Story(StoryBeat::NotepadClue)),
];
pub(super) const CLUE: &str =
    "F6 ELDER\nAfter buying something, speak to the merchant again for useful information.";

pub(super) fn can_touch(tower: &Tower, hero: Location, site: Location, rules: TurnRules) -> bool {
    !rules.invulnerable
        && !rules.no_clip
        && hero.floor == site.floor
        && tower.prison.escaped(tower)
        && tower.ordinary_berths(site).any(|berth| berth == hero)
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, rules: TurnRules) -> Option<Confirmation> {
    if tower.floor(ELDER.floor).get(ELDER.at) != Some(&Tile::Story(StoryBeat::NotepadClue))
        || !can_touch(tower, hero, ELDER, rules)
    {
        return None;
    }
    tower.f6_merchant_note = tower.has_notepad();
    tower.clear(ELDER);
    Some(Confirmation {
        next: None,
        changes: vec![ELDER],
        status: if tower.f6_merchant_note {
            "The elder leaves. His advice is in your Notepad."
        } else {
            "The elder leaves."
        }
        .into(),
    })
}
