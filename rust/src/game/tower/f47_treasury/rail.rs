//! The High owns one body on this four-cell rail. The upper door, when
//! occupied by the body, is necessarily paid: moving onto a closed tile is impossible.
use super::*;
use crate::game::{DoorColor, Floor};
use wizard::high::ID;

pub(in crate::game) const UPPER: Location = site(3, 7);
pub(in crate::game) const HIGH: Location = site(4, 7);
pub(super) const RAIL: [Location; 4] = [site(2, 7), UPPER, HIGH, site(5, 7)];

pub(in crate::game) fn validate(f: &Floor) -> Result<()> {
    use crate::game::ItemKind;
    // These are the physical costs and refunds used by the room witness.
    // A future port hold cannot silently remove a payer, fight or real reward.
    ensure!(
        matches!(f.get(BAT.at),Some(Tile::Enemy(e)) if e.id==29)
            && [
                (YELLOW, Tile::Door(DoorColor::Yellow)),
                (BLUE, Tile::Door(DoorColor::Blue)),
                (ATTACK, Tile::Item(ItemKind::RED_GEM)),
                (DEFENSE, Tile::Item(ItemKind::BLUE_GEM)),
                (BLUE_KEY, Tile::Item(ItemKind::BlueKey)),
                (YELLOW_KEY, Tile::Item(ItemKind::YellowKey))
            ]
            .into_iter()
            .all(|(s, t)| f.get(s.at) == Some(&t)),
        "invalid F47 treasury payment, guard or refund"
    );
    ensure!(
        f.get(UPPER.at) == Some(&Tile::Door(DoorColor::Yellow))
            && matches!(f.get(HIGH.at), Some(Tile::Enemy(e)) if e.id == ID)
            && matches!(f.get(APPRENTICE.at), Some(Tile::Enemy(e)) if e.id == 26)
            && [site(2, 7), site(5, 7), site(4, 6)]
                .into_iter()
                .all(|p| f.get(p.at).is_none())
            && [[1, 7], [6, 7], [2, 8], [3, 8], [4, 8], [5, 8], [3, 6]]
                .into_iter()
                .all(|p| f.get(p.into()) == Some(&Tile::Wall)),
        "invalid F47 treasury High, upper Yellow or masonry"
    );
    Ok(())
}

pub(super) fn body(f: &Floor) -> Option<(TilePos, Tile)> {
    RAIL.into_iter().find_map(|s| match f.get(s.at) {
        Some(&t @ Tile::Enemy(e)) if e.id == ID => Some((s.at, t)),
        _ => None,
    })
}

/// Master4Controller moves away only after a fresh cardinal arrival. Vertical
/// arrivals face the solid ceiling; both horizontal end stops are masonry.
pub(super) fn after_arrival(
    body: Option<TilePos>,
    hero: TilePos,
    immune: bool,
    ground: impl Fn(TilePos) -> bool,
) -> Option<TilePos> {
    let from = body?;
    if !immune && hero.row == from.row && (from.col - hero.col).abs() == 1 {
        let dest = TilePos::new(from.col + (from.col - hero.col), from.row);
        if RAIL.iter().any(|s| s.at == dest) && ground(dest) {
            return Some(dest);
        }
    }
    body
}

pub(in crate::game) fn flee(t: &mut Tower, at: Location) -> Option<[Location; 2]> {
    if !inside(at) {
        return None;
    }
    let floor = t.floor(47);
    let (from, source) = body(floor)?;
    let to = after_arrival(Some(from), at.at, false, |p| floor.get(p).is_none())?;
    if from == to {
        return None;
    }
    let pair = [Location { at: from, ..at }, Location { at: to, ..at }];
    t.clear(pair[0]);
    t.set(pair[1], source);
    Some(pair)
}
