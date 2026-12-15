//! From the genuine v2 no-Flyer run: two separate payments, two separate seals,
//! then (and only then) the same loose Flyer and original one-visit F44.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield,
    action::step_with_melee,
    flyer::{self, Flyer},
    melee::Ending,
    stats::MAX_SAVED_STAT,
    wizard::{
        self, east_seal as east, west_attack,
        west_seal::{self, GUARDS, SEAL},
    },
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn approach() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::sacred_shield::previous();
            r.follow("R4 D6 R5 D3 L3 U D2 U L3");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.red_keys
                ),
                (loc(45, 4, 1), 796, 221, 0, 2)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn fight(r: &mut Run, d: Direction, last: bool) {
    let (s, mut shown) = (r.stats, false);
    let site = Location {
        at: r.hero.at.step(d),
        ..r.hero
    };
    let result = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        d,
        TurnRules::STANDARD,
        |p, end| {
            assert!(matches!(end, Ending::Field));
            assert_eq!((p.initial_hp(), p.len()), ((s.health, 180), 1));
            let hit = p.strike(0).unwrap();
            assert!(hit.hero_attacks && hit.damage == 180);
            shown = true;
        },
    );
    assert!(
        shown
            && matches!(result,ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:0,gold_gained:120},opened_gate,dialogue:None,..} if opened_gate==last.then_some(GateOpening::One(SEAL)))
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            site,
            PlayerStats {
                gold: s.gold + 120,
                ..s
            }
        )
    );
    assert_eq!(r.tower.floor(45).get(SEAL.at).is_none(), last);
    assert_eq!(
        r.tower.floor(45).get(flyer::ITEM.at),
        Some(&Tile::Item(ItemKind::UpFlyer))
    );
    restore(r);
}
fn open(first: Direction, second: Direction) -> Run {
    let mut r = approach();
    fight(&mut r, first, false);
    r.step(second);
    fight(&mut r, second, true);
    r.step(first);
    assert_eq!(
        west_seal::ingress(&r.tower),
        Some(west_seal::Ingress::ClearedSeals)
    );
    r
}
#[test]
fn two_orders_one_loose_flyer_and_no_red_cost_all_the_way_through_sacred_return() {
    for (d, op) in [(Up, Down), (Down, Up)] {
        let mut r = open(d, op);
        r.follow("L3");
        restore(&mut r);
        assert_eq!((r.hero, r.tower.flyer), (flyer::ITEM, Some(Flyer::Held)));
        r.follow("R9 U3 L5 U6 L5");
        restore(&mut r);
        assert_eq!(r.hero, flyer::RETURN);
        flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD).unwrap();
        assert_eq!(r.hero, flyer::ENTRY);
        r.follow("D9 R3 U D R2 U D L U4 U D L R2 L D4 L5 U9");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold,
                r.stats.red_keys,
                r.stats.shield
            ),
            (
                loc(45, 1, 10),
                1596,
                601,
                532,
                861,
                2,
                Some(Shield::SacredShield)
            )
        );
        assert_eq!(r.tower.flyer, Some(Flyer::Spent));
        for door in [flyer::YELLOW, flyer::RED] {
            assert!(matches!(
                r.tower.floor(45).get(door.at),
                Some(Tile::Door(_))
            ));
        }
        restore(&mut r);
    }
}
#[test]
fn actual_reverse_red_without_yellow_or_fake_shelf_then_ordinary_exit() {
    let mut r = open(Up, Down);
    r.follow("L3 U");
    let s = r.stats;
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    assert_eq!(
        r.stats,
        PlayerStats {
            red_keys: s.red_keys - 1,
            ..s
        }
    );
    restore(&mut r);
    let paid = save(&r);
    r.follow("U R");
    let before = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    assert!(
        [wizard::WEST_DEFENSE_GATE, west_attack::GATE]
            .iter()
            .all(|s| r.tower.floor(45).get(s.at).is_some())
    );
    r.follow("L D3 R9 U3 L5 U6 L5");
    assert_eq!((r.hero, r.stats.red_keys), (flyer::RETURN, 1));
    restore(&mut r);
    for old in ["tower-f01-f50-v39", "tower-f01-f50-v38"] {
        let mut bad = paid.clone();
        bad["content"] = json!(old);
        assert!(load(bad).is_err());
    }
}
#[test]
fn west_receipts_require_their_own_roles_rosters_ancestry_damage_and_actual_item() {
    let r = open(Up, Down);
    let won = save(&r);
    for s in [
        wizard::SOUTHEAST_GATE,
        east::YELLOW,
        east::GUARDS[0],
        east::SEAL,
        GUARDS[0],
        SEAL,
    ] {
        let mut bad = won.clone();
        drop_delta(&mut bad, s);
        assert!(load(bad).is_err(), "{s:?}");
    }
    for s in [GUARDS[0], GUARDS[1], SEAL] {
        let mut bad = won.clone();
        drop_delta(&mut bad, s);
        append(&mut bad, s, "hidden_wall");
        assert!(load(bad).is_err());
        let mut bad = won.clone();
        append(&mut bad, s, "empty");
        assert!(load(bad).is_err());
    }
    let mut no_item = won.clone();
    no_item["flyer"] = json!("held");
    assert!(load(no_item).is_err());
    let mut old = save(&approach());
    old["content"] = json!("tower-f01-f50-v39");
    assert!(load(old.clone()).is_ok());
    old["hero"] = json!(GUARDS[0]);
    assert!(load(old).is_err());
    let mut wrong = won.clone();
    wrong["stats"]["attack"] = json!(210);
    assert!(load(wrong).is_err());
    let mut forged = save(&approach());
    append(&mut forged, flyer::RED, "empty");
    assert!(load(forged).is_err());
    let mut forged = save(&approach());
    append(&mut forged, flyer::ITEM, "empty");
    forged["flyer"] = json!("held");
    assert!(load(forged).is_err());
}
#[test]
fn independent_diagonal_berths_caps_powers_and_zero_red_flyer() {
    for (guard, from) in [(GUARDS[0], loc(45, 5, 0)), (GUARDS[1], loc(45, 5, 2))] {
        let mut r = approach();
        r.follow(if guard == GUARDS[0] { "R D" } else { "R U" });
        assert_eq!(r.hero, from);
        assert!(west_seal::may_touch(
            &r.tower,
            from,
            guard,
            TurnRules::STANDARD
        ));
        for flags in [(true, false), (false, true), (true, true)] {
            let rules = TurnRules {
                invulnerable: flags.0,
                no_clip: flags.1,
            };
            assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        }
        for coin in [false, true] {
            r.stats.has_lucky_coin = coin;
            let reward = if coin { 240 } else { 120 };
            r.stats.gold = MAX_SAVED_STAT - reward + 1;
            let s = (r.hero, r.stats);
            assert!(matches!(r.step(Left), ActionResult::CombatRewardLimit));
            assert_eq!((r.hero, r.stats), s);
            assert!(r.tower.floor(45).get(guard.at).is_some());
        }
        r.stats.gold = MAX_SAVED_STAT - 240;
        assert!(matches!(
            r.step(Left),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    gold_gained: 240,
                    ..
                },
                opened_gate: None,
                ..
            }
        ));
    }
    let mut r = open(Up, Down);
    r.stats.red_keys = 0;
    r.follow("L3 R9 U3 L5 U6 L5");
    assert!(flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD).is_ok());
    assert_eq!((r.hero, r.stats.red_keys), (flyer::ENTRY, 0));
}
#[test]
fn prospective_last_fight_and_reverse_paid_shelves_price_only_real_exits() {
    // Explicit local reserve boundaries, independent of spent-key accounting.
    let mut r = approach();
    let b = Tower::bundled().unwrap();
    for s in [loc(45, 9, 3), loc(45, 4, 8)] {
        r.tower.set(s, *b.floor(45).get(s.at).unwrap());
    }
    let spell = |p| wizard::pulse(r.tower.floor(45), p, None);
    let c = spell([5, 8].into()) + spell([5, 6].into());
    let e = spell([10, 3].into()) + spell([9, 4].into());
    assert!(c > 0 && e > 0);
    r.stats.health = c + e;
    let before = (r.stats, r.hero);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.stats, r.hero), before);
    r.stats.health += 1;
    r.step(Up);
    r.step(Down);
    assert_eq!(
        wizard::minimum_after(&r.tower, GUARDS[0], Some(GUARDS[0].at)),
        c + e + 1
    );
    // A surviving Knight still cuts off the cheap route until this exact
    // prospective victory opens its own seal; an existing keyed route is real.
    for d in [flyer::YELLOW, flyer::RED] {
        r.tower.clear(d);
    }
    assert_eq!(wizard::minimum_after(&r.tower, GUARDS[0], None), c + e + 1);
    assert_eq!(
        wizard::minimum_after(&r.tower, GUARDS[0], Some(GUARDS[0].at)),
        c + 1
    );
    for d in [flyer::YELLOW, flyer::RED] {
        r.tower.set(d, *b.floor(45).get(d.at).unwrap());
    }
    r.step(Down);
    r.step(Up);
    r.follow("L3 U2");
    assert_eq!(r.hero, flyer::RED);
    for s in [
        flyer::ITEM,
        flyer::RED,
        loc(45, 0, 4),
        wizard::WEST_DEFENSE_GATE,
        west_attack::GATE,
        west_attack::KNIGHT,
        west_attack::LOWER_KNIGHT,
    ] {
        assert_eq!(wizard::minimum_after(&r.tower, s, None), c + e + 1, "{s:?}");
    }
    // The alternative lower fight owes both actual east wards until the west
    // Yellow is open. Neither its gold nor the shelf's future defense buys HP.
    let mut budget = r.stats;
    budget.health = 850 + c + e;
    let lower = west_attack::LOWER_KNIGHT;
    assert!(matches!(
        wizard::admit(&r.tower, lower, &budget, 850, Some(lower.at)),
        Err(ActionResult::WizardRefused { hp_needed: 1 })
    ));
    budget.health += 1;
    assert!(matches!(
        wizard::admit(&r.tower, lower, &budget, 850, Some(lower.at)),
        Ok(0)
    ));
    r.follow("U L");
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    r.stats.blue_keys = 2;
    r.step(Up);
    r.follow("U U U R");
    assert_eq!(r.hero, west_attack::GEMS[1]);
    let mut budget = r.stats;
    budget.health = c + e;
    assert!(!wizard::can_retreat(&r.tower, r.hero, &budget));
    budget.health += 1;
    assert!(wizard::can_retreat(&r.tower, r.hero, &budget));
    r.tower.clear(flyer::YELLOW);
    assert_eq!(wizard::minimum_after(&r.tower, r.hero, None), c + 1);
    assert_eq!(
        west_seal::ingress(&r.tower),
        Some(west_seal::Ingress::KeyedWest)
    );
}
#[test]
fn upper_attack_gems_cannot_fund_their_own_west_knights() {
    for (paid, claimed, stop) in [
        (false, 0, 210),
        (false, 1, 213),
        (false, 2, 216),
        (true, 2, 210),
    ] {
        for (attack, ok) in [(stop, false), (stop + 1, true)] {
            let mut r = approach();
            let taken = |s| {
                GUARDS.contains(&s)
                    || s == SEAL
                    || (paid && s == flyer::YELLOW)
                    || west_attack::GEMS[..claimed].contains(&s)
            };
            assert_eq!(west_seal::restore(&mut r.tower, &taken, attack).is_ok(), ok);
        }
    }
}

#[test]
fn only_the_two_authored_members_count_and_no_west_or_return_pose_is_an_entrance() {
    let mut r = approach();
    for (guard, wrong_id) in [
        (GUARDS[0], east::ID),
        (loc(45, 2, 7), 30),
        (loc(45, 2, 5), 30),
    ] {
        assert_eq!(
            r.tower
                .guard_gates
                .f45_west
                .record_victory(&mut r.tower.floors, guard, wrong_id),
            None
        );
    }
    assert!(!west_seal::may_touch(
        &r.tower,
        loc(45, 3, 0),
        GUARDS[0],
        TurnRules::STANDARD
    ));
    assert!(!west_seal::may_touch(
        &r.tower,
        loc(44, 1, 10),
        GUARDS[1],
        TurnRules::STANDARD
    ));
    assert!(!west_seal::may_touch(
        &r.tower,
        loc(45, 4, 4),
        loc(45, 2, 5),
        TurnRules::STANDARD
    ));
    let b = Tower::bundled().unwrap();
    for s in [
        wizard::SOUTHEAST_GATE,
        east::YELLOW,
        east::GUARDS[0],
        east::SEAL,
    ] {
        let tile = *b.floor(45).get(s.at).unwrap();
        r.tower.set(s, tile);
        assert!(!west_seal::may_touch(
            &r.tower,
            loc(45, 4, 1),
            GUARDS[1],
            TurnRules::STANDARD
        ));
        r.tower.clear(s);
    }
    let data: Value =
        serde_json::from_str(include_str!("../../../../assets/data/guard_gates.json")).unwrap();
    serde_json::from_value::<GuardGates>(data.clone())
        .unwrap()
        .validate(&b.floors)
        .unwrap();
    for k in 0..5 {
        let mut d = data.clone();
        let g = &mut d["f45_west"];
        match k {
            0 => g["door"]["at"] = json!([6, 1]),
            1 => g["guards"][0]["at"] = json!([2, 7]),
            2 => g["guards"][1]["enemy_id"] = json!(31),
            3 => {
                g["guards"].as_array_mut().unwrap().pop();
            }
            _ => g["guards"][1] = g["guards"][0].clone(),
        }
        assert!(
            serde_json::from_value::<GuardGates>(d)
                .unwrap()
                .validate(&b.floors)
                .is_err()
        );
    }
}
