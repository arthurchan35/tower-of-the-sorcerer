//! Normal approaches use the existing earned F42 routes; only named boundary
//! and rejection cases alter HP, gear, or a copy of a receipt.
use super::{
    super::f43_high::{ANCHOR, GATE, NORTH, SOUTH},
    checkpoints::restore,
    east_approach::first_f43_funded as entrance,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield, action::step_with_melee, melee::Ending, stats::MAX_SAVED_STAT,
};
use serde_json::json;

fn actor(r: &Run, site: Location) -> bool {
    matches!(r.tower.floor(43).get(site.at),Some(Tile::Enemy(e)) if e.id == 27)
}
fn relocated(r: &mut Run, d: Direction, pos: Location) {
    let hp = r.stats.health;
    assert!(
        matches!(r.step(d),ActionResult::WizardRetreated{ hp_lost:200,changes } if changes==[ANCHOR,pos])
    );
    assert_eq!(r.stats.health, hp - 200);
    assert!(actor(r, pos));
    restore(r);
}
fn north_paid() -> Run {
    let mut r = entrance();
    let before = r.stats;
    r.follow("D R");
    assert!(
        matches!(r.step(Right),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 1, 8),
            PlayerStats {
                yellow_keys: before.yellow_keys - 1,
                ..before
            }
        )
    );
    assert!(actor(&r, ANCHOR));
    restore(&mut r);
    r.step(Right);
    r
}
fn defeated(r: &mut Run, d: Direction, to: Location) {
    let hp = r.stats.health;
    let g = r.stats.gold;
    let mut plan = None;
    let win = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        d,
        TurnRules::STANDARD,
        |p, e| {
            assert!(e == Ending::Field);
            plan = Some(p)
        },
    );
    assert!(matches!(
        win,
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 90,
                ..
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    let p = plan.unwrap();
    assert_eq!(p.initial_hp(), (hp, 200));
    assert_eq!(r.stats.gold, g + 90);
    assert_eq!(r.hero, to);
    restore(r);
}
#[test]
fn paid_north_route_fights_normally_leaves_the_blue_closed_and_walks_back() {
    let mut r = north_paid();
    let before = r.stats;
    relocated(&mut r, Right, SOUTH);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    defeated(&mut r, Down, SOUTH);
    r.follow("L3 D6");
    assert_eq!(r.hero, loc(45, 1, 10));
    assert_eq!(
        (r.stats.gold, r.stats.yellow_keys, r.stats.blue_keys),
        (before.gold + 130, before.yellow_keys - 1, before.blue_keys)
    );
    assert_eq!(
        r.tower.floor(43).get([0, 7].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
    restore(&mut r);
    let end = r.stats;
    r.follow("L U5 R3 U2 L3 U2");
    assert_eq!((r.hero, r.stats), (loc(42, 0, 9), end));
    restore(&mut r);
}
#[test]
fn south_contact_moves_north_and_the_western_approach_pins_it_against_masonry() {
    let mut r = entrance();
    r.follow("D3 R2");
    relocated(&mut r, Right, NORTH);
    let hp = r.stats.health;
    let y = r.stats.yellow_keys;
    r.follow("L3 U2 R R");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(43, 1, 8), hp, y - 1)
    );
    restore(&mut r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert!(actor(&r, NORTH));
    restore(&mut r);
    defeated(&mut r, Right, NORTH);
    r.follow("D2 L3 U4");
    assert_eq!(r.hero, loc(42, 0, 9));
    restore(&mut r);
}
#[test]
fn south_pin_charges_the_old_center_and_preflights_the_first_payment_before_spending() {
    let mut r = north_paid();
    relocated(&mut r, Right, SOUTH);
    r.follow("L3 D2 R");
    assert_eq!(r.hero, loc(43, 1, 6));
    let hp = r.stats.health;
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!(r.stats.health, hp - 200);
    assert!(actor(&r, SOUTH));
    let y = r.stats.yellow_keys;
    r.stats.health = 200;
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(43, 2, 6), y));
    r.stats.health = 201;
    r.follow("D2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(43, 2, 4), 201, y - 1)
    );
    restore(&mut r);
    let mut bad = save(&r);
    bad["stats"]["health"] = 200.into();
    assert!(load(bad).is_err());
    r.follow("U2");
    assert_eq!((r.hero, r.stats.health), (loc(43, 2, 6), 1));
    r.follow("L2 U4");
    assert_eq!(r.hero, loc(42, 0, 9));
    restore(&mut r);
}
#[test]
fn real_weak_and_legacy_stance_do_not_borrow_loot_or_replay_an_arrival() {
    let mut r = super::west_aisle::previous(true);
    r.follow("L D R3 R D");
    assert_eq!((r.hero, r.stats.health), (ANCHOR, 6));
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 2426 },
            ..
        }
    ));
    restore(&mut r);
    r.follow("U L3 U2");
    assert_eq!((r.hero, r.stats.health), (loc(42, 0, 9), 6));
    restore(&mut r);
    let mut r = super::west_aisle::previous(true);
    r.follow("L D3 R2");
    let mut old = save(&r);
    old["content"] = "tower-f01-f50-v41".into();
    old["hero"] = json!(SOUTH);
    let mut r = load(old).unwrap();
    assert_eq!(r.stats.health, 172);
    assert!(actor(&r, ANCHOR));
    restore(&mut r);
    r.step(Left);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 29 }
    ));
    assert!(actor(&r, ANCHOR));
    r.follow("L2 U4");
    assert_eq!((r.hero, r.stats.health), (loc(42, 0, 9), 172));
}
#[test]
fn exact_displacement_era_and_independent_prepayment_roots_are_required() {
    let mut r = north_paid();
    relocated(&mut r, Right, SOUTH);
    let ok = save(&r);
    let convert = |s: Location, p: &mut serde_json::Value, v: serde_json::Value| {
        append(p, s, "empty");
        let a = p["cells"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["site"] == json!(s))
            .unwrap();
        a["value"] = v;
    };
    for pos in [NORTH, ANCHOR, GATE, SOUTH] {
        let mut v = ok.clone();
        v["content"] = "tower-f01-f50-v41".into();
        v["hero"] = json!(pos);
        assert!(load(v).is_err());
    }
    let mut v = ok.clone();
    drop_delta(&mut v, ANCHOR);
    assert!(load(v).is_err());
    let mut v = ok.clone();
    convert(NORTH, &mut v, json!({"enemy":27}));
    assert!(load(v).is_err());
    let mut v = ok.clone();
    drop_delta(&mut v, SOUTH);
    convert(SOUTH, &mut v, json!({"enemy":26}));
    assert!(load(v).is_err());
    let mut v = ok.clone();
    drop_delta(&mut v, SOUTH);
    convert(NORTH, &mut v, json!({"enemy":27}));
    v["hero"] = json!(loc(43, 0, 9));
    assert!(load(v).is_err());
    let mut v = ok.clone();
    drop_delta(&mut v, GATE);
    v["stats"]["yellow_keys"] = (r.stats.yellow_keys + 1).into();
    v["hero"] = json!(loc(43, 0, 9));
    assert!(load(v).is_err());
    let mut v = ok.clone();
    v["hero"] = json!(SOUTH);
    assert!(load(v).is_err());
    let mut v = ok;
    drop_delta(&mut v, SOUTH);
    append(&mut v, SOUTH, "empty");
    assert!(load(v).is_err());
}
#[test]
fn golden_reward_limits_and_sacred_immunity_do_not_displace_a_caster() {
    let mut r = north_paid();
    r.stats.shield = Some(Shield::SacredShield);
    let hp = r.stats.health;
    r.step(Right);
    assert_eq!((r.hero, r.stats.health), (NORTH, hp));
    assert!(actor(&r, ANCHOR));
    for (coin, reward) in [(false, 90), (true, 180)] {
        r.stats.has_lucky_coin = coin;
        r.stats.gold = MAX_SAVED_STAT - reward + 1;
        assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
        assert!(actor(&r, ANCHOR));
        assert_eq!(r.hero, NORTH);
    }
    r.stats.gold = MAX_SAVED_STAT - 180;
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 180,
                ..
            },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.gold), (ANCHOR, MAX_SAVED_STAT));
}

#[test]
fn a_genuine_center_link_can_price_the_east_ward_instead_of_the_south_high() {
    // A geometry-only reserve boundary: the south pin is real; no potion,
    // key or combat is counted as a pending source of relief.
    let mut r = north_paid();
    relocated(&mut r, Right, SOUTH);
    r.follow("L3 D2 R2 D2");
    let cost = |t: &Tower| super::super::f43_link::return_cost(t, [2, 4].into(), None, None, false);
    assert_eq!(cost(&r.tower), Some(200));
    // Open only center and its old link: from the east side a returning
    // traveler now owes BOTH real wards. A loose potion is never priced in.
    r.tower.clear(loc(43, 4, 4));
    r.tower.clear(loc(43, 7, 5));
    assert_eq!(
        super::super::f43_link::return_cost(&r.tower, [9, 5].into(), None, None, false),
        Some(300)
    );
    // Independent old rim payments and clearance supply the cheaper exit.
    for at in [[10, 6], [2, 10], [4, 10], [6, 10], [7, 10], [8, 10]] {
        r.tower.clear(loc(43, at[0], at[1]));
    }
    assert_eq!(cost(&r.tower), Some(100));
    let raw =
        |x, y| super::super::f43_link::return_cost(&r.tower, [x, y].into(), None, None, false);
    assert_eq!(raw(8, 5), Some(0)); // already on the existing eastern ward
    r.tower.clear(loc(43, 8, 4));
    assert_eq!(cost(&r.tower), Some(0));
}

#[test]
fn scoped_displacement_payment_and_fight_are_not_assisted_actions() {
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
    ] {
        let mut r = entrance();
        r.follow("D R");
        let before = r.stats;
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!((r.hero, r.stats), (loc(43, 1, 8), before));
        r.step(Right);
        r.step(Right);
        let before = r.stats;
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!((r.hero, r.stats), (GATE, before));
        assert!(actor(&r, ANCHOR));
        relocated(&mut r, Right, SOUTH);
        r.step(Down);
        let before = r.stats;
        assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
        assert_eq!((r.hero, r.stats), (ANCHOR, before));
        assert!(actor(&r, SOUTH));
        assert!(matches!(r.step_with(Up, rules), ActionResult::Moved { .. })); // safe old ground is not fenced
    }
}
#[test]
fn south_first_can_pay_yellow_from_inside_only_after_real_ground_is_earned() {
    let mut r = entrance();
    r.follow("D3 R2");
    relocated(&mut r, Right, NORTH);
    r.step(Up);
    defeated(&mut r, Up, NORTH);
    let before = r.stats;
    assert!(
        matches!(r.step(Left),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            NORTH,
            PlayerStats {
                yellow_keys: before.yellow_keys - 1,
                ..before
            }
        )
    );
    restore(&mut r);
    r.follow("L3 U2");
    assert_eq!(r.hero, loc(42, 0, 9));
    restore(&mut r);
}
#[test]
fn rail_and_old_link_cannot_mutually_prove_prior_south_but_a_later_west_payer_can() {
    let mut r = north_paid();
    relocated(&mut r, Right, SOUTH);
    r.step(Down);
    defeated(&mut r, Down, SOUTH);
    r.follow("L D2 R4 U R");
    assert_eq!(r.hero, super::super::f43_link::LINK);
    restore(&mut r);
    let earned = save(&r);
    // Only the north crossing grounded this old west-first link. Refund
    // that payment and claim instead that the High was approached from the
    // south: the link cannot supply the absent earlier Yellow/Blue approach.
    let mut fake = earned;
    drop_delta(&mut fake, GATE);
    fake["stats"]["yellow_keys"] = (r.stats.yellow_keys + 1).into();
    fake["hero"] = json!(loc(43, 0, 9));
    assert!(load(fake).is_err());
}

#[test]
fn an_old_anchor_berth_can_be_loaded_at_one_hp_or_fight_directly_without_retrocasting() {
    let mut r = entrance();
    r.follow("D3 R2");
    let mut old = save(&r);
    old["content"] = "tower-f01-f50-v41".into();
    old["hero"] = json!(SOUTH);
    let mut one = old.clone();
    one["stats"]["health"] = 1.into();
    let mut one = load(one).unwrap();
    one.follow("L3 U4");
    assert_eq!((one.hero, one.stats.health), (loc(42, 0, 9), 1));
    restore(&mut one);
    let mut normal = load(old).unwrap();
    assert!(actor(&normal, ANCHOR));
    let before = normal.stats;
    let e = match normal.tower.floor(43).get(ANCHOR.at) {
        Some(Tile::Enemy(e)) => *e,
        _ => unreachable!(),
    };
    let CombatOutcome::PlayerWins {
        hp_lost,
        gold_gained,
    } = crate::game::resolve_combat(&before, &e, TurnRules::STANDARD)
    else {
        panic!("expected a funded legacy fight")
    };
    assert!(
        matches!(normal.step(Up),ActionResult::Fought{outcome: CombatOutcome::PlayerWins{hp_lost:h,gold_gained:g},..} if (h,g)==(hp_lost,gold_gained))
    );
    restore(&mut normal);
}
