use super::{
    east_approach::{CacheRoute, entrance},
    upper_corridors::{load, save},
    *,
};
use crate::game::{
    tower::f47_passage as pass,
    wizard::{self, high},
};
fn round(r: &mut Run) {
    *r = load(save(r)).unwrap();
}
fn original() -> Run {
    load(
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/f47-untouched-v7.json"
        ))
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn west_first_and_true_reverse_gates_leave_the_east_guard_alive() {
    let mut r = original();
    r.follow("L8 U L U2");
    assert_eq!(r.hero, loc(47, 0, 3));
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[0],
        Some([0, 5].into())
    );
    round(&mut r);
    r.follow("U6");
    assert_eq!(
        (r.hero, r.stats.gold, r.stats.yellow_keys),
        (pass::PRIMARY, 447, 1)
    );
    assert!(r.tower.floor(47).get(high::GATE.at).is_some());
    assert!(r.tower.floor(47).get(wizard::NW_BLUE.at).is_some());
    round(&mut r);
    r.follow("U");
    assert_eq!(r.hero, loc(48, 10, 1));
    round(&mut r);
    r.follow("D R U R R2");
    assert_eq!(r.hero, loc(47, 4, 10));
    assert!(matches!(
        r.step(Down),
        ActionResult::Dialogue(crate::game::story::StoryBeat::EarthquakeOffer)
    ));
    r.follow("R3");
    assert_eq!(r.hero, loc(47, 7, 10));
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[2],
        Some([7, 8].into())
    );
    assert!(r.tower.floor(47).get(high::GATE.at).is_some());
    round(&mut r);
}
#[test]
fn northeast_guard_is_a_normal_fight_before_the_eastern_high_dies() {
    let mut r = entrance(CacheRoute::CarryToJade);
    r.follow("L2 U3 R3 U3 L3 D U3");
    assert_eq!(r.hero, loc(47, 7, 8));
    let g = r.stats.gold;
    assert!(matches!(r.step(Right), ActionResult::Fought { .. }));
    assert_eq!(r.stats.gold, g + 40);
    r.follow("R2 U2");
    assert_eq!(r.hero, loc(47, 10, 10));
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[2],
        Some(high::PIN.at)
    );
    round(&mut r);
}
#[test]
fn a_live_west_at_the_primary_landing_persists_over_the_real_return() {
    let mut r = super::f47_treasury::start();
    let _ = crate::game::holy_water::drink(&mut r.stats);
    r.follow("R U R6 D4 R L D R3 D2 L3 D3 L6 U L U6");
    assert_eq!(r.hero, loc(47, 0, 7));
    assert_eq!(pass::return_pad(&r.tower), Some(pass::ALT));
    round(&mut r);
    r.follow("D6 R D R6 U3 R3 U3 L3 U4 L7");
    assert_eq!(r.hero, loc(48, 10, 1));
    round(&mut r);
    let old = r.stats;
    r.follow("D");
    assert_eq!(r.hero, pass::ALT);
    round(&mut r);
    r.follow("L D");
    assert_eq!((r.hero, r.stats), (pass::ALT, old));
}

#[test]
fn a_real_top_approach_can_push_east_back_over_its_paid_gate_and_sum_both_wards() {
    let mut r = original();
    r.follow("L8 U L U8 U");
    assert_eq!(r.hero, loc(48, 10, 1));
    assert!(crate::game::pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_some());
    r.follow("L3 R3 U9 L4 R4 D10");
    assert_eq!(r.hero, pass::PRIMARY);
    assert!(r.stats.attack == 242);
    assert!(crate::game::holy_water::drink(&mut r.stats).is_some());
    round(&mut r);
    r.follow("R U R6");
    assert_eq!(r.hero, loc(47, 7, 10));
    r.follow("R3 D2 U2 L9 D L D8 R D R2 U R2 D R2");
    assert_eq!(r.hero, loc(47, 7, 0));
    r.follow("U3 R3 U2 L3 U2");
    assert_eq!(r.hero, high::GATE);
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[2],
        Some(high::ANCHOR.at)
    );
    r.follow("D2 R3 D2 L3 D3 L6 U L U8 R U R6 D");
    assert_eq!(r.hero, high::ANCHOR);
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[2],
        Some(high::GATE.at)
    );
    round(&mut r); // The occupied gate is paid, not a second lock.
    r.follow("U L6 D L D8 R D R6 U3 R3 U2 L3");
    assert_eq!(r.hero, loc(47, 7, 5));
    let old = r.stats.health;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRetreated { hp_lost: 300, .. }
    ));
    assert_eq!(r.stats.health, old - 300);
    round(&mut r);
}
#[test]
fn both_occupied_return_berths_are_not_a_stair_even_with_immunity() {
    let mut t = Tower::bundled().unwrap();
    t.vampire = crate::game::vampire::Phase::Complete;
    let tile = *t.floor(47).get(pass::WEST.at).unwrap();
    t.clear(pass::WEST);
    t.set(pass::PRIMARY, tile);
    assert_eq!(pass::return_pad(&t), None);
    t.clear(wizard::NW_BLUE);
    assert_eq!(pass::return_pad(&t), Some(pass::ALT));
    t.clear(high::ANCHOR);
    t.set(pass::ALT, tile);
    assert_eq!(pass::return_pad(&t), None);
    let st = PlayerStats {
        health: 5000,
        shield: Some(crate::game::Shield::SacredShield),
        ..Default::default()
    };
    assert!(!wizard::can_retreat(&t, loc(48, 10, 1), &st));
    assert!(!wizard::can_retreat(&t, loc(49, 0, 1), &st));
    assert!(wizard::can_retreat(&t, loc(50, 5, 1), &st));
}

#[test]
fn the_treasury_refund_can_pay_the_later_blue_but_never_its_own_only_entrance() {
    let mut r = original();
    r.follow("L8 U L U8 D4 R2 D2 R2 U");
    assert_eq!(r.hero, crate::game::tower::f47_treasury::BLUE_KEY);
    let base = Tower::bundled().unwrap();
    let goal = pass::Goal::read(&r.tower, &base, r.hero, &r.stats, false, false);
    assert!(!goal.possible((3, 0), None)); // final 0 + 1 rebate − 1 debit balances, but not the first contact
    assert!(goal.possible((3, 1), None));
    round(&mut r);
    r.follow("D L2 U2 L2 U4 R U R");
    assert_eq!(r.hero, wizard::NW_BLUE);
    let goal = pass::Goal::read(&r.tower, &base, r.hero, &r.stats, false, false);
    assert!(goal.possible((3, 1), None));
    assert!(r.tower.floor(47).get(high::GATE.at).is_some());
    round(&mut r);
}

#[test]
fn the_new_bulk_batch_does_not_rewrite_a_genuine_earlier_catalogue() {
    use crate::game::tower::master_key as key;
    let mut r = super::master_key::held();
    r.follow("D R2 U3 L4 D5 R9 U R U9 R D9");
    assert_eq!(r.hero, pass::ENTRY);
    assert_eq!(
        key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD).ok(),
        Some(vec![pass::WEST_Y, pass::SOUTH_Y])
    );
    round(&mut r);
    let j = save(&r);
    assert_eq!(j["master_key"]["catalogue"], "v52");
    for cat in ["v48", "v49", "v50", "v51"] {
        let mut bad = j.clone();
        bad["master_key"]["catalogue"] = cat.into();
        assert!(load(bad).is_err());
    }
    round(&mut r);
    assert_eq!(save(&r), j);
}
#[test]
fn original_masonry_bounds_each_identifiable_high_without_a_runtime_rail_table() {
    use std::collections::{HashSet, VecDeque};
    let t = Tower::bundled().unwrap();
    let floor = t.floor(47);
    for (i, anchor) in pass::Bodies::ANCHORS.iter().enumerate() {
        let clear = |q| !matches!(floor.get(q), Some(Tile::Wall | Tile::Stairs(_)));
        let start = (pass::ENTRY.at, anchor.at);
        let mut reached = HashSet::from([start]);
        let mut q = VecDeque::from([start]);
        while let Some((p, b)) = q.pop_front() {
            for n in pass::neighbors(p).filter(|&n| n != b && clear(n)) {
                for next in [
                    Some(b),
                    wizard::after_high_arrival(Some(b), n, false, clear),
                ]
                .into_iter()
                .flatten()
                {
                    if reached.insert((n, next)) {
                        q.push_back((n, next));
                    }
                }
            }
        }
        let body = reached.iter().map(|&(_, b)| b).collect::<HashSet<_>>();
        let expected: HashSet<_> = match i {
            0 => (0..10).map(|y| TilePos::new(0, y)).collect(),
            1 => (2..=5).map(|x| TilePos::new(x, 7)).collect(),
            _ => (5..10)
                .map(|y| TilePos::new(7, y))
                .chain((1..=10).map(|x| TilePos::new(x, 10)))
                .collect(),
        };
        assert_eq!(body, expected);
        assert_eq!(reached.len(), [762, 312, 1170][i]);
    }
}

#[test]
fn west_first_entry_can_pay_the_ordinary_f48_northwest_blue_before_f47_east_dies() {
    use crate::game::{
        holy_water, pickaxe_cache,
        tower::f48_chamber::{DOOR, MOUTH},
    };
    let mut r = original();
    r.follow("L8 U L U8 U");
    assert_eq!(r.hero, loc(48, 10, 1));
    assert!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_some());
    r.follow("L3 R3");
    assert!(holy_water::drink(&mut r.stats).is_some());
    r.follow("U9 L4 R4 D3 L4 D U L2 D L3");
    assert_eq!(r.hero, MOUTH);
    let before = r.stats;
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(r.hero, MOUTH);
    assert_eq!(r.stats.blue_keys + 1, before.blue_keys);
    assert!(r.tower.floor(48).get(DOOR.at).is_none());
    assert!(r.tower.floor(47).get(high::ANCHOR.at).is_some());
    assert!(r.tower.floor(47).get(wizard::NW_BLUE.at).is_some());
    round(&mut r);
}

#[test]
fn sacred_at_a_rooted_new_mouth_can_bomb_the_anchored_east_only() {
    use crate::game::{Shield, flyer, jar, pickaxe_cache as pc, story::StoryBeat::GoldenJarOffer};
    let mut r = original();
    r.follow("R U8 L U L3");
    assert_eq!(r.hero, loc(46, 6, 10));
    // Legitimate deterministic category/amount pairs through the original paid
    // Golden Jar, not a granted stat or credit. Every purchase has a live berth.
    for (c, n) in [
        (91, 713),
        (96, 703),
        (91, 660),
        (97, 722),
        (94, 731),
        (11, 1441),
        (12, 1397),
        (22, 1326),
        (13, 1445),
        (54, 73),
        (44, 71),
        (33, 74),
        (88, 76),
        (75, 71),
        (65, 75),
    ] {
        assert!(matches!(
            r.step(Left),
            ActionResult::Dialogue(GoldenJarOffer)
        ));
        jar::replay_draw(&jar::GOLDEN, &mut r.stats, c, n);
    }
    round(&mut r);
    r.follow("R4 L9 U9 R2 D3 R3 D6 U9 D8 R D R4 U4 R U2 L U2 R U2 L9 D L D3");
    assert_eq!(r.hero, pc::NORTHWEST.approach);
    assert_eq!(
        pc::use_pickaxe(&mut r.tower, &mut r.stats, r.hero),
        Some(pc::NORTHWEST.wall)
    );
    r.follow("R4 U2 L D L D L2");
    assert!(r.stats.has_bomb);
    r.follow("U4 R9 L D3 R D2 L D2 R D2 L4 U10 D9 U R U5 L3 U3 L2 U D9");
    assert_eq!(r.hero, loc(45, 1, 10));
    r.follow("R4 D2 L R2 L D2 L R2 L D2 R5 D U D D2 L3 U D2 U L3 U D2 U L3");
    assert_eq!(r.hero, flyer::ITEM);
    assert_eq!(r.tower.flyer, Some(flyer::Flyer::Held));
    r.follow("R9 U3 L5 U6 L5");
    assert_eq!(r.hero, flyer::RETURN);
    flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD).unwrap();
    r.follow("D9 R3 U D R2 U D L U4");
    assert!(
        r.stats.shield == Some(Shield::SacredShield),
        "{:?} {:?}",
        r.hero,
        r.stats
    );
    r.follow("D4 L5 U9");
    assert_eq!(r.hero, loc(45, 1, 10));
    r.follow("R9 D9");
    assert_eq!(r.hero, pass::ENTRY);
    round(&mut r);
    r.follow("L8 U L");
    assert_eq!(r.hero, loc(47, 0, 1));
    let before = save(&r);
    // The real West is the next square. The other two probe sites are only
    // negative targeting controls, not asserted hero travel.
    for hero in [r.hero, loc(47, 4, 7), loc(47, 9, 8)] {
        assert!(!high::use_bomb(&mut r.tower, &mut r.stats, hero));
        assert_eq!(save(&r), before);
    }
    r.follow("U8");
    assert_eq!(r.hero, pass::PRIMARY);
    r.follow("R U R6");
    assert_eq!(r.hero, high::PIN);
    assert_eq!(
        pass::Bodies::read(r.tower.floor(47)).0[2],
        Some(high::ANCHOR.at)
    );
    round(&mut r);
    let before = save(&r);
    for (no_clip, invulnerable) in [(true, false), (false, true)] {
        assert_eq!(
            high::detonate(
                &mut r.tower,
                &mut r.stats,
                r.hero,
                TurnRules {
                    no_clip,
                    invulnerable
                }
            ),
            None
        );
        assert_eq!(save(&r), before);
    }
    let stats = r.stats;
    assert_eq!(
        high::detonate(&mut r.tower, &mut r.stats, r.hero, TurnRules::STANDARD),
        Some(high::ANCHOR)
    );
    assert_eq!(
        r.stats,
        PlayerStats {
            has_bomb: false,
            ..stats
        }
    );
    assert!(r.tower.floor(47).get(high::GATE.at).is_some());
    round(&mut r);
    let done = save(&r);
    assert!(!high::use_bomb(&mut r.tower, &mut r.stats, r.hero));
    assert_eq!(save(&r), done);
}
