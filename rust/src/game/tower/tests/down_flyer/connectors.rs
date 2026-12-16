//! The examples use ordinary prior campaign helpers. The relaxed geometry
//! oracle and marginal HP checks below are explicit bounds, not save seeds.
use super::*;
use crate::game::{down_flyer::wing::CONNECTORS, tower::master_key};
use std::collections::HashSet;

fn one_blue() -> Run {
    let mut r = super::super::master_key::held();
    r.follow("D R2 U3 L4 D5 R9 U R U9");
    // The genuine spent v50 returns from F46(10,9): Right is outside
    // the board; Up reaches the original down stair at (10,10).
    assert_eq!(r.hero, loc(45, 9, 10));
    r.follow("R R");
    assert_eq!(r.hero, loc(46, 10, 9));
    r.step(Up);
    assert_eq!(r.hero, loc(45, 9, 10));
    r.follow("L9 U9 R2 D3 R3 D6");
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.stats.yellow_keys),
        (event::SOUTH, 1, 1)
    );
    r
}
#[test]
fn one_real_blue_can_pay_east_refund_then_west_while_west_high_and_rim_remain() {
    let mut r = one_blue();
    let hp = r.stats.health;
    r.follow("U4 R3 U4");
    assert_eq!(r.hero, loc(41, 8, 9));
    assert_eq!((r.stats.blue_keys, r.stats.yellow_keys), (0, 0));
    assert_eq!(r.stats.health, hp - 219);
    restore(&mut r);
    r.follow("U L");
    assert_eq!((r.hero, r.stats.blue_keys), (event::EAST_KEY, 1));
    let provenance =
        event::history::evidence(&r.tower, &Tower::bundled().unwrap(), r.stats.attack, false);
    assert_eq!(provenance.east_alone, vec![1]); // exactly the actual (8,7) Yellow
    assert!(provenance.west_key.is_empty() && provenance.west_fight.is_empty());
    // The same changed cells are not an independently priced refund when
    // the pre-acquisition attack could not have cleared their real guard.
    assert!(
        event::history::evidence(&r.tower, &Tower::bundled().unwrap(), 0, false)
            .east_alone
            .is_empty()
    );

    assert_eq!(r.tower.down_flyer, None);
    assert!(matches!(r.tower.floor(41).get(event::WEST.at),Some(Tile::Enemy(e)) if e.id==27));
    for y in 7..=9 {
        assert_eq!(
            r.tower.floor(41).get([10, y].into()),
            Some(&Tile::Door(DoorColor::Yellow))
        );
    }
    restore(&mut r);
    r.follow("R D5 L4");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(41, 4, 5), 0));
    assert_eq!(
        r.tower.floor(41).get(event::WEST_KEY.at),
        Some(&Tile::Item(ItemKind::BlueKey))
    );
    let current = save(&r);
    assert_eq!(save(&load(current.clone()).unwrap()), current);
    let mut wrong = current.clone();
    wrong["content"] = json!("tower-f01-f50-v50");
    assert!(load(wrong).is_err());
    let mut fake = current;
    fake["wing_body"] = json!([2, 10]); // in relaxed envelope, unreachable through these closed West gates
    assert!(load(fake).is_err());
}

#[test]
fn true_key_releases_only_three_yellows_on_f41_and_old_catalogues_never_do() {
    let mut r = one_blue();
    r.follow("U4");
    let old = (r.hero, r.stats);
    assert_eq!(
        master_key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD).ok(),
        Some(CONNECTORS.to_vec())
    );
    assert_eq!((r.hero, r.stats), old);
    assert_eq!(r.tower.down_flyer, None);
    let used = save(&r);
    assert_eq!(used["master_key"]["catalogue"], json!("v51"));
    assert_eq!(save(&load(used.clone()).unwrap()), used);
    for cat in ["v48", "v49", "v50"] {
        let mut bad = used.clone();
        bad["master_key"]["catalogue"] = json!(cat);
        assert!(load(bad).is_err());
    }
    // The artifact does not move a High, grant either Blue entrance or loot.
    for x in [4, 6] {
        assert_eq!(
            r.tower.floor(41).get([x, 5].into()),
            Some(&Tile::Door(DoorColor::Blue))
        );
    }
    r.follow("R3 U5 L");
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.stats.yellow_keys),
        (event::EAST_KEY, 1, 1)
    );
    restore(&mut r);
}
#[test]
fn west_second_approach_opens_the_old_leaf_before_high_victory() {
    let mut r = earned();
    r.follow("D4 L5 U4");
    assert_eq!(r.hero, event::northwest::GATE);
    assert!(r.tower.down_flyer.is_none());
    assert_eq!(
        r.tower.floor(41).get([2, 7].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    let hp = r.stats.health;
    restore(&mut r);
    r.follow("U");
    assert_eq!(
        (r.hero, r.stats.health),
        (event::northwest::POTION, hp + 200)
    );
    assert_eq!(r.tower.down_flyer, None);
    restore(&mut r);
    r.follow("D R");
    assert_eq!(r.tower.down_flyer, Some(Phase::Hidden)); // equipped Sacred suppressed all pushes
    r.follow("R2 U");
    assert_eq!(r.hero, event::WEST_KEY);
    restore(&mut r);
}

#[test]
fn generous_masonry_envelope_is_not_a_saved_pose_allowlist() {
    let t = Tower::bundled().unwrap();
    for (west, root, actor, n, expected) in [
        (
            true,
            event::NORTH,
            event::WEST,
            458,
            [[0, 9], [1, 9], [2, 9], [3, 9], [0, 10], [2, 10]],
        ),
        (
            false,
            event::SOUTH,
            event::EAST,
            464,
            [[7, 9], [8, 9], [9, 9], [10, 9], [8, 10], [10, 10]],
        ),
    ] {
        let free = |p: TilePos| {
            p.in_bounds()
                && (!west && p == event::EAST.at
                    || !matches!(t.floor(41).get(p), Some(Tile::Wall | Tile::Stairs(_))))
        };
        let mut seen = HashSet::from([(root.at, actor.at)]);
        let mut q = vec![(root.at, actor.at)];
        while let Some((h, c)) = q.pop() {
            for d in [Up, Down, Left, Right] {
                let p = h.step(d);
                if !free(p) || p == c {
                    continue;
                }
                let (x, y) = (c.col - p.col, c.row - p.row);
                let away = TilePos::new(c.col + x, c.row + y);
                for b in [
                    Some(c),
                    (x.abs() + y.abs() == 1 && free(away)).then_some(away),
                ]
                .into_iter()
                .flatten()
                {
                    if seen.insert((p, b)) {
                        q.push((p, b))
                    }
                }
            }
        }
        assert_eq!(seen.len(), n);
        assert_eq!(
            seen.into_iter().map(|(_, b)| b).collect::<HashSet<_>>(),
            expected.map(TilePos::from).into_iter().collect()
        );
    }
}

#[test]
fn genuine_west_refund_can_still_buy_east_but_whole_batch_cannot_fund_its_own_key() {
    let mut r = one_blue();
    r.follow("U4");
    assert!(master_key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD).is_ok());
    r.follow("L5 U4 R3 U");
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.stats.yellow_keys),
        (event::WEST_KEY, 1, 0)
    );
    assert!(matches!(r.tower.floor(41).get([2,6].into()),Some(Tile::Enemy(e)) if e.id==26));
    assert_eq!(
        r.tower.floor(41).get([2, 7].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    restore(&mut r);
    r.follow("D L3 D3 R D R5");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(41, 6, 5), 0));
    let mut post = load(save(&r)).unwrap();
    let base = Tower::bundled().unwrap();
    assert_eq!(
        event::history::evidence(&post.tower, &base, post.stats.attack, false).west_key,
        vec![8]
    );
    // The production pre-use projection, not an invented save: all three
    // doors close together before proving the Key's earlier F46 acquisition.
    let receipt = post.tower.master_key.take().unwrap();
    let pre = receipt.before(&mut post.tower, |before| {
        assert!(
            CONNECTORS
                .iter()
                .all(|p| before.floor(41).get(p.at) == Some(&Tile::Door(DoorColor::Yellow)))
        );
        event::history::evidence(before, &base, post.stats.attack, false)
    });
    assert!(pre.west_key.is_empty() && pre.west_fight.is_empty());
    post.tower.master_key = Some(receipt);
    assert_eq!(save(&post), save(&r));
}
