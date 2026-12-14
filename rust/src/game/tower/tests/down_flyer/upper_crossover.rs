//! Verify genuine exterior and inside contacts; isolate the tight HP edges separately.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::{
    down_flyer::southeast::{self, GATES, LOWER, MOUTH, POTION, UPPER},
    wizard,
};

fn junction() -> Run {
    let mut r = earned();
    r.follow("D4 R4");
    assert_eq!(r.hero, loc(41, 9, 5));
    r
}

fn win(r: &mut Run, dir: Direction, at: Location) {
    let before = (r.stats.gold, r.stats.health);
    assert!(matches!(
        r.step(dir),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 50,
                hp_lost: 0
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.gold, r.stats.health),
        (at, before.0 + 50, before.1)
    );
}

#[test]
fn either_original_fight_opens_the_same_paid_stack_not_its_neighbor() {
    for upper_first in [true, false] {
        let mut r = junction();
        let (first, second) = if upper_first {
            (UPPER, LOWER)
        } else {
            (LOWER, UPPER)
        };
        assert!(!southeast::may_touch(
            &r.tower,
            MOUTH,
            first,
            TurnRules::STANDARD
        ));
        win(&mut r, if upper_first { Right } else { Down }, first);
        r.step(if upper_first { Down } else { Right });
        assert_eq!(r.hero, MOUTH);
        assert!(matches!(r.tower.floor(41).get(second.at), Some(Tile::Enemy(e)) if e.id==29));
        let keys = r.stats.yellow_keys;
        let hp = r.stats.health;
        r.follow("D");
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.health),
            (GATES[0], keys - 1, hp)
        );
        assert!(matches!(
            r.tower.floor(41).get(POTION.at),
            Some(Tile::Item(ItemKind::Potion(500)))
        ));
        restore(&mut r);
        let partial = save(&r);
        let mut old = partial.clone();
        old["content"] = json!("tower-f01-f50-v35");
        assert_eq!(load(old).is_ok(), !upper_first);
        r.follow("D3");
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.health),
            (POTION, keys - 3, hp + 500)
        );
        restore(&mut r);
        r.follow("U4");
        let direction = if upper_first { Left } else { Up };
        for (no_clip, invulnerable) in [(true, false), (false, true)] {
            assert!(matches!(
                r.step_with(
                    direction,
                    TurnRules {
                        no_clip,
                        invulnerable
                    }
                ),
                ActionResult::Bumped
            ));
            assert_eq!(r.hero, MOUTH);
        }
        win(&mut r, direction, second);
        restore(&mut r);
        r.follow(if upper_first {
            "R D4 U5 L5 U5"
        } else {
            "D5 U5 L5 U5"
        });
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.health),
            (event::F40, keys - 3, hp + 500)
        );
        restore(&mut r);
    }
}

#[test]
fn crossover_removes_only_the_second_apprentice_pulse_and_keeps_the_high() {
    let mut r = earned();
    west(&mut r, true); // Live concealed eastern High at (9,9), south already paid.
    r.follow("R4");
    let north = loc(41, 10, 6);
    let high = loc(41, 10, 10);
    assert_eq!(wizard::minimum_after(&r.tower, north, None), 201);
    assert_eq!(wizard::minimum_after(&r.tower, high, None), 401);
    r.stats.shield = None;
    let hp = r.stats.health;
    r.follow("U R");
    assert_eq!((r.hero, r.stats.health), (north, hp - 100));
    win(&mut r, Down, UPPER); // Third entrance from the still-open northern corridor.
    assert_eq!(wizard::minimum_after(&r.tower, north, None), 101);
    assert_eq!(wizard::minimum_after(&r.tower, high, None), 301);
    assert_eq!(wizard::minimum_after(&r.tower, loc(41, 9, 6), None), 101);
    r.follow("U D L5");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), hp - 200));
}

#[test]
fn no_borrowed_kill_or_potion_100_101_and_last_half_101_102() {
    for south in [true, false] {
        let mut r = junction();
        let original = Tower::bundled().unwrap();
        for x in [4, 6] {
            let g = loc(41, x, 7);
            r.tower.set(g, *original.floor(41).get(g.at).unwrap());
        }
        for y in 2..=4 {
            let g = loc(41, 5, y);
            if south {
                r.tower.clear(g)
            } else {
                r.tower.set(g, *original.floor(41).get(g.at).unwrap())
            }
        }
        r.stats.shield = None;
        let north = loc(41, 10, 6);
        let need = if south { 101 } else { 102 };
        // Do not borrow the unearned kill from the existing north route.
        assert_eq!(wizard::minimum_after(&r.tower, north, None), 201);
        assert_eq!(wizard::minimum_after(&r.tower, UPPER, Some(UPPER.at)), need);
        r.stats.health = need - 1;
        assert!(matches!(
            r.step(Right),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats.health), (loc(41, 9, 5), need - 1));
        r.stats.health = need;
        win(&mut r, Right, UPPER);
        assert_eq!(wizard::minimum_after(&r.tower, north, None), need);
        r.step(Up);
        assert_eq!(r.hero, north);
        r.stats.health -= 1;
        assert!(!wizard::can_retreat(&r.tower, north, &r.stats));
        r.stats.health += 1;
        r.follow("D L5");
        assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), need - 100));
        r.follow(if south { "D5" } else { "U5" });
        assert_eq!(
            (r.hero, r.stats.health),
            (if south { event::F42 } else { event::F40 }, 1)
        );
    }
}

#[test]
fn cannot_root_a_guard_in_the_cache_or_an_unpaid_or_uncertified_entrance() {
    let mut r = junction();
    let funded = save(&r);
    win(&mut r, Right, UPPER);
    r.follow("D D");
    let mut partial = save(&r);
    partial["hero"] = json!(event::NORTH); // Do not let an innocent remote pose authenticate the claim.
    assert!(load(partial.clone()).is_ok());
    for s in [UPPER, loc(41, 6, 5)] {
        let mut bad = partial.clone();
        drop_delta(&mut bad, s);
        if s != UPPER {
            bad["stats"]["blue_keys"] = json!(r.stats.blue_keys + 1);
        }
        assert!(load(bad).is_err());
    }
    for v in ["tower-f01-f50-v34", "tower-f01-f50-v35"] {
        let mut bad = partial.clone();
        bad["content"] = json!(v);
        assert!(load(bad).is_err());
        let mut at = funded.clone();
        at["content"] = json!(v);
        at["hero"] = json!(UPPER);
        assert!(load(at).is_err());
    }
    for (s, cell) in [(MOUTH, "empty"), (UPPER, "empty"), (UPPER, "wall")] {
        let mut bad = partial.clone();
        if cell == "wall" {
            drop_delta(&mut bad, s);
        }
        append(&mut bad, s, cell);
        assert!(load(bad).is_err());
    }
    let mut split = earned();
    west(&mut split, true);
    wall(&mut split);
    split.step(Left);
    split.follow("R D3 L D");
    assert_eq!(
        (split.tower.down_flyer, split.hero),
        (Some(Phase::Ground), loc(41, 9, 5))
    );
    win(&mut split, Right, UPPER);
    let mut visit = save(&split);
    assert!(load(visit.clone()).is_ok());
    visit["visited_f42"] = json!(false);
    assert!(load(visit).is_err());
}

#[test]
fn the_second_bat_checks_gold_cap_for_ordinary_and_lucky_coin_wins() {
    for (lucky, payout) in [(false, 50), (true, 100)] {
        let mut r = junction();
        r.stats.has_lucky_coin = lucky;
        r.stats.gold = MAX_SAVED_STAT - payout + 1;
        let before = r.stats;
        assert!(matches!(r.step(Right), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats), (loc(41, 9, 5), before));
        r.stats.gold -= 1;
        assert!(
            matches!(r.step(Right), ActionResult::Fought{outcome:CombatOutcome::PlayerWins{gold_gained,..},..} if gold_gained==payout)
        );
        assert_eq!((r.hero, r.stats.gold), (UPPER, MAX_SAVED_STAT));
        assert!(matches!(r.tower.floor(41).get(LOWER.at),Some(Tile::Enemy(e)) if e.id==29));
    }
}

#[test]
fn projecting_one_earned_win_never_creates_the_other_guards_exterior_witness() {
    let mut r = junction();
    // Isolated staging adversary: the upper's two external contacts are blocked.
    // Only prematurely projecting the lower win would make the inside mouth reachable.
    for at in [loc(41, 9, 5), loc(41, 10, 6)] {
        r.tower.set(at, Tile::Wall);
    }
    assert!(southeast::may_touch(
        &r.tower,
        loc(41, 8, 4),
        LOWER,
        TurnRules::STANDARD
    ));
    assert!(
        southeast::restore(
            &mut r.tower,
            |s| [LOWER, UPPER].contains(&s),
            r.stats.attack
        )
        .is_err()
    );
    for s in [LOWER, UPPER] {
        assert!(matches!(r.tower.floor(41).get(s.at),Some(Tile::Enemy(e)) if e.id==29));
    }
}
