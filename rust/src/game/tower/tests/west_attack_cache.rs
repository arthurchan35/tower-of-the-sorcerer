//! The upper shelf has one entrance and two distinct purchases on the way in.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    west_defense_cache::mouth,
    *,
};
use crate::game::{
    Shield,
    stats::MAX_SAVED_STAT,
    wizard::{
        self, WEST_DEFENSE_GATE,
        west_attack::{self, GATE, GEMS},
    },
};
use serde_json::json;

fn berth() -> Run {
    let mut r = mouth();
    r.follow("U U");
    assert_eq!(r.hero, loc(45, 0, 6));
    restore(&mut r);
    r
}

#[test]
fn paid_only_then_two_separate_attack_gems_persist_and_do_not_change_the_exit() {
    let mut r = berth();
    let before = r.stats;
    let mut want = save(&r);
    assert_eq!(r.tower.ordinary_berths(GATE).collect::<Vec<_>>(), [r.hero]);
    assert!(
        matches!(r.step(Up), ActionResult::OpenedDoor { at, color: DoorColor::Blue } if at==GATE.at)
    );
    append(&mut want, GATE, "empty");
    want["hero"] = json!(GATE);
    want["stats"]["blue_keys"] = json!(before.blue_keys - 1);
    assert_eq!(save(&r), want);
    restore(&mut r);
    for s in GEMS {
        assert_eq!(
            r.tower.floor(45).get(s.at),
            Some(&Tile::Item(ItemKind::AttackGem(3)))
        );
    }
    // Leave without either gem, then use the paid gate again without spending.
    let paid = save(&r);
    r.follow("D3 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(43, 0, 1), before.health - 100, before.attack)
    );
    restore(&mut r);
    let mut r = load(paid).unwrap();
    for (i, (site, dir)) in GEMS.into_iter().zip([Up, Right]).enumerate() {
        assert!(
            matches!(r.step(dir),ActionResult::PickedUp{at,item:ItemKind::AttackGem(3)} if at==site.at)
        );
        append(&mut want, site, "empty");
        want["hero"] = json!(site);
        want["stats"]["attack"] = json!(before.attack + 3 * (i + 1) as i32);
        assert_eq!(save(&r), want);
        restore(&mut r);
    }
    r.follow("R");
    let old = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(30)
        }
    ));
    assert_eq!(save(&r), old);
    r.follow("L2 D4 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 0, 1),
            PlayerStats {
                health: before.health - 100,
                attack: before.attack + 6,
                blue_keys: before.blue_keys - 1,
                ..before
            }
        )
    );
    restore(&mut r);
}

#[test]
fn spending_the_other_blue_at_f46_permanently_leaves_the_upper_shelf_unpaid() {
    let mut r = berth();
    assert_eq!(r.stats.blue_keys, 1);
    let before = r.stats;
    r.follow("D2 R5 U6 R5 L U L");
    assert_eq!(r.hero, crate::game::jar::GOLDEN_GATE);
    r.follow("R2 L4 D6 L5 U2");
    assert_eq!(r.hero, loc(45, 0, 6));
    assert_eq!(r.stats.blue_keys, 0);
    let old = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), old);
    restore(&mut r);
    r.follow("D2 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(43, 0, 1), before.health - 300, before.gold)
    );
    assert_eq!(
        r.tower.floor(45).get(GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    restore(&mut r);
}

#[test]
fn only_the_four_new_cells_owe_exactly_the_existing_live_center_return() {
    let casters = [(4, 8, 100), (6, 8, 200), (4, 6, 200), (6, 6, 100)];
    for mask in 0..16 {
        let mut r = Run::new();
        let mut need = 1;
        for (i, (x, y, h)) in casters.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                r.tower.clear(loc(45, x, y));
            } else {
                need += h;
            }
        }
        for y in 0..11 {
            for x in 0..11 {
                let s = loc(45, x, y);
                assert_eq!(
                    west_attack::inside(s),
                    [(0, 7), (0, 8), (1, 8), (2, 8)].contains(&(x, y))
                );
                if !west_attack::inside(s) {
                    continue;
                }
                assert_eq!(wizard::minimum_after(&r.tower, s, None), need);
                r.stats.health = need;
                r.stats.shield = None;
                assert_eq!(wizard::arrival(&r.tower, s, &r.stats, 0, Some(s.at)), Ok(0));
                r.stats.health = need - 1;
                assert!(!wizard::can_retreat(&r.tower, s, &r.stats));
                r.stats.health = 1;
                r.stats.shield = Some(Shield::SacredShield);
                assert!(wizard::can_retreat(&r.tower, s, &r.stats));
            }
        }
    }
    let mut r = berth();
    r.stats.health = 100;
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(45).get(GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.stats.health = 101;
    r.follow("U D3 R5 U6 L5");
    assert_eq!((r.hero, r.stats.health), (loc(43, 0, 1), 1));
    restore(&mut r);
}

#[test]
fn each_attack_gem_preflights_the_full_bonus_without_consuming_an_overflow() {
    let mut r = berth();
    r.follow("U");
    r.stats.attack = MAX_SAVED_STAT - 2;
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.stats.attack = MAX_SAVED_STAT - 3;
    r.follow("U");
    assert_eq!(r.stats.attack, MAX_SAVED_STAT);
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.follow("D D3 R5 U6 L5");
    assert_eq!(r.hero, loc(43, 0, 1));
    restore(&mut r);
}

#[test]
fn both_independent_blue_payments_and_an_ordinary_prefix_are_required_on_restore() {
    let mut r = berth();
    let prior = save(&r);
    let mut v37 = prior.clone();
    v37["content"] = json!("tower-f01-f50-v37");
    assert_eq!(save(&load(v37.clone()).unwrap()), prior);
    r.follow("U");
    let paid = save(&r);
    r.follow("U R");
    let both = save(&r);
    for s in [GATE, GEMS[0], GEMS[1], loc(45, 2, 8)] {
        let mut old = v37.clone();
        old["hero"] = json!(s);
        assert!(load(old).is_err());
        let mut no_gate = prior.clone();
        no_gate["hero"] = json!(s);
        assert!(load(no_gate).is_err());
    }
    let mut old = both.clone();
    old["content"] = json!("tower-f01-f50-v37");
    old["hero"] = json!(loc(43, 0, 1));
    assert!(load(old).is_err());
    for upstream in [loc(45, 3, 4), WEST_DEFENSE_GATE, GATE] {
        let mut bad = both.clone();
        drop_delta(&mut bad, upstream);
        let wallet = if upstream == loc(45, 3, 4) {
            "yellow_keys"
        } else {
            "blue_keys"
        };
        bad["stats"][wallet] = json!(bad["stats"][wallet].as_u64().unwrap() + 1);
        bad["hero"] = json!(loc(43, 0, 1));
        assert!(load(bad).is_err());
    }
    let mut skip = both.clone();
    drop_delta(&mut skip, GEMS[0]);
    skip["hero"] = json!(loc(43, 0, 1));
    assert!(load(skip).is_err());
    let mut minted = paid.clone();
    minted["stats"]["blue_keys"] = prior["stats"]["blue_keys"].clone();
    assert!(load(minted).is_err());
    for (site, value) in [
        (loc(45, 2, 8), "empty"),
        (GATE, "empty"),
        (GEMS[0], "yellow_key_tip"),
    ] {
        let mut bad = paid.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    let mut deep = paid.clone();
    deep["hero"] = json!(loc(45, 2, 8));
    assert!(load(deep).is_err());
    let mut weak = paid;
    weak["stats"]["health"] = json!(100);
    assert!(load(weak).is_err());
}

#[test]
fn assisted_contacts_cannot_pay_or_collect_but_can_leave_already_paid_ground() {
    let mut r = berth();
    for rules in [
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
    ] {
        let before = save(&r);
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    r.follow("U");
    for (dir, s) in [(Up, GEMS[0]), (Right, GEMS[1])] {
        for rules in [
            TurnRules {
                invulnerable: true,
                ..TurnRules::STANDARD
            },
            TurnRules {
                no_clip: true,
                ..TurnRules::STANDARD
            },
        ] {
            let before = save(&r);
            assert!(matches!(r.step_with(dir, rules), ActionResult::Bumped));
            assert_eq!(save(&r), before);
        }
        r.step(dir);
        assert_eq!(r.hero, s);
    }
    let phase = TurnRules {
        no_clip: true,
        ..TurnRules::STANDARD
    };
    assert!(matches!(
        r.step_with(Left, phase),
        ActionResult::Moved { .. }
    ));
    assert!(matches!(
        r.step_with(Down, phase),
        ActionResult::Moved { .. }
    ));
    assert_eq!(r.hero, GATE);
}
