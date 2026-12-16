use super::*;

fn north() -> Run {
    let mut r = start();
    r.follow("D4 R2 U2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(47, 2, 7), 1992, 437)
    );
    r
}
fn pay(r: &mut Run) {
    let before = r.stats;
    assert!(matches!(
        r.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(r.hero, loc(47, 2, 7));
    assert_eq!(r.stats.yellow_keys, before.yellow_keys - 1);
    assert_eq!(r.stats.health, before.health);
    restore(r);
}
fn high(r: &Run, x: i32) -> bool {
    matches!(r.tower.floor(47).get([x,7].into()),Some(Tile::Enemy(e)) if e.id==27)
}
fn retreat(r: &mut Run, d: Direction, from: i32, to: i32) {
    let before = r.stats.health;
    assert!(
        matches!(r.step(d),ActionResult::WizardRetreated{hp_lost:200,changes}
        if changes==[loc(47,from,7),loc(47,to,7)])
    );
    assert_eq!(r.stats.health, before - 200);
    assert!(high(r, to));
    restore(r);
}
fn lower_return(r: &mut Run, hp: i32) {
    assert_eq!(r.hero, loc(47, 0, 9));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), hp));
    restore(r);
}
#[test]
fn genuine_second_yellow_reaches_the_same_four_rewards_without_a_blue_or_either_caster_kill() {
    let mut r = north();
    pay(&mut r);
    retreat(&mut r, Right, 4, 5);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    let fork = save(&r);
    r.follow("D D D R D L");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (ATTACK, 1492, 245, 254, 437, 1, 3)
    );
    assert!(matches!(r.tower.floor(47).get(APPRENTICE.at),Some(Tile::Enemy(e)) if e.id==26));
    assert!(high(&r, 5));
    assert!(matches!(
        r.tower.floor(47).get(BLUE.at),
        Some(Tile::Door(DoorColor::Blue))
    ));
    restore(&mut r);
    let rewards = save(&r);
    r.follow("U4 L2 D2 L2 U4");
    lower_return(&mut r, 892);
    let mut reverse = load(rewards).unwrap();
    reverse.step(Left);
    assert_eq!((reverse.hero, reverse.stats.blue_keys), (BLUE, 2));
    restore(&mut reverse);
    let mut kill = load(fork).unwrap();
    // Three physical strikes cost 129 HP. The surviving Apprentice adds a separate
    // 100-HP landing spell, not a fourth strike or a second victory.
    let mut beats = None;
    let result = crate::game::action::step_with_melee(
        &mut kill.tower,
        &mut kill.stats,
        &mut kill.hero,
        Right,
        TurnRules::STANDARD,
        |p, _| beats = Some(p),
    );
    assert!(matches!(
        result,
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 229,
                gold_gained: 90
            },
            ..
        }
    ));
    let p = beats.unwrap();
    assert_eq!(p.len(), 3);
    assert_eq!(p.strike(1).unwrap().damage, 129);
    assert!(!(2..=5).any(|x| high(&kill, x)));
    restore(&mut kill);
}

#[test]
fn opposing_blue_entry_keeps_the_real_paid_yellow_under_the_moving_high() {
    let mut r = north();
    pay(&mut r);
    r.follow("D4 R3 U3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (APPRENTICE, 1776, 517)
    );
    retreat(&mut r, Up, 4, 3);
    let over = save(&r);
    let cell = over["cells"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["site"] == json!(UPPER))
        .unwrap();
    assert_eq!(cell["value"], json!({"enemy":27}));
    retreat(&mut r, Left, 3, 2);
    assert!(r.tower.floor(47).get(UPPER.at).is_none());
    r.follow("D3 D L2 U2 L2 U4");
    assert_eq!(
        (r.stats.health, r.stats.yellow_keys, r.stats.blue_keys),
        (1376, 1, 2)
    );
    lower_return(&mut r, 1076);
    let mut reverse = load(over.clone()).unwrap();
    reverse.follow("D4 L3 U3");
    assert_eq!(reverse.hero, BAT);
    retreat(&mut reverse, Up, 3, 4);
    retreat(&mut reverse, Right, 4, 5);
    let mut fake = over.clone();
    drop_delta(&mut fake, HIGH);
    assert!(load(fake).is_err());
    let mut dup = over.clone();
    append(&mut dup, loc(47, 5, 7), "empty");
    for d in dup["cells"].as_array_mut().unwrap() {
        if d["site"] == json!(loc(47, 5, 7)) {
            d["value"] = json!({"enemy":27})
        }
    }
    assert!(load(dup).is_err());
    for epoch in ["tower-f01-f50-v44", "tower-f01-f50-v43"] {
        let mut old = over.clone();
        old["content"] = epoch.into();
        assert!(load(old).is_err());
    }
    let mut unearned = over;
    unearned["stats"]["yellow_keys"] = 2.into();
    assert!(load(unearned).is_err());
}

#[test]
fn caster_entry_exact_reserve_and_shield_or_dev_do_not_fake_arrivals_or_keys() {
    let mut r = north();
    let before = save(&r);
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert!(high(&r, 4));
    r = load(before).unwrap();
    pay(&mut r);
    let paid = save(&r);
    for (no_clip, invulnerable) in [(true, false), (false, true)] {
        let rules = TurnRules {
            no_clip,
            invulnerable,
        };
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), paid);
    }
    r.stats.health = 500;
    let checkpoint = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), checkpoint);
    r.stats.health = 501;
    retreat(&mut r, Right, 4, 5);
    assert_eq!(r.stats.health, 301);
    let mut low = save(&r);
    low["stats"]["health"] = 300.into();
    assert!(load(low).is_err());
    let mut s = load(paid).unwrap();
    s.stats.shield = Some(Shield::SacredShield);
    s.stats.health = 1;
    assert!(matches!(s.step(Right), ActionResult::Moved { .. }));
    assert!(high(&s, 4));
    assert_eq!(s.stats.health, 1);
}

#[test]
fn unpaid_upper_stops_a_true_west_shift_and_legacy_poses_do_not_recast_on_restore() {
    let mut r = start();
    blue(&mut r);
    r.follow("R2 U3");
    assert_eq!(r.hero, APPRENTICE);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert!(high(&r, 4));
    assert_eq!(r.hero, loc(47, 5, 7));
    for p in [loc(47, 5, 7), loc(47, 4, 6)] {
        if p != r.hero {
            r.follow("D L");
        }
        assert_eq!(r.hero, p);
        let current = save(&r);
        let mut old = current.clone();
        old["content"] = "tower-f01-f50-v44".into();
        let migrated = load(old).unwrap();
        assert_eq!(migrated.hero, p);
        assert_eq!(save(&migrated), current);
    }
}

#[test]
fn solved_clock_cannot_fund_a_missing_earlier_yellow_in_the_treasury() {
    use crate::game::{clock, tower::checkpoint::YellowFunding};
    // Normal puzzle inputs, including both actual hand payments.
    let mut puzzle = super::super::clock_mirror::entrance();
    puzzle.follow("U R U5 R D R2 D L2");
    restore(&mut puzzle);
    assert_eq!(save(&puzzle)["clock"], json!({"paid":34,"mirror":"held"}));
    assert!(
        clock::FACE
            .iter()
            .all(|s| puzzle.tower.floor(s.floor).get(s.at).is_none())
    );

    // Normal outside approach, two Yellow contacts, then the inaccessible-until-later refund.
    let mut r = north();
    pay(&mut r);
    r.follow("R R D3 R D L");
    restore(&mut r); // Complete board, real paid prefix, reachable pose.
    assert_eq!(r.hero, ATTACK);
    assert!(high(&r, 5));
    assert!(r.tower.floor(47).get(YELLOW_KEY.at).is_none());
    assert_eq!(
        r.tower.floor(47).get(BLUE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    let pristine = Tower::bundled().unwrap();
    let power = r.stats.attack - 3;
    let goal = Goal::new(&pristine, &r.tower, r.hero, false, false, power);

    // Model ONLY the funding boundary; do not present this as a whole playable slot.
    // West Blue is paid: 12 Yellow before the room plus the two local doors.
    // The loose key inside counts in the final wallet, not as its own payer.
    let west = loc(43, 0, 7);
    assert!(r.tower.floor(43).get(west.at).is_none());
    assert_eq!(no_blue_crossing(&r.tower, &pristine, power - 50), None);
    for (external, expected) in [(14, true), (13, false)] {
        // Hold the two pre-treasury Blues fixed. Three F41 refunds can be
        // collected with the later F47 Blue but cannot fund the way to that Blue.
        let earned = external + 3 + 1;
        let paid = 12 + 2 + 2 + 1; // prefix, treasury, clock hands, inner F41 gate
        let wallet = (earned - paid) as u32;
        let f = YellowFunding::from_projection(
            (earned, paid + 7),
            (0, 0),
            0,
            puzzle.tower.clock,
            Some(3),
            true,
            wallet,
        )
        .unwrap(); // The exact final-wallet equation passes in BOTH cases.
        let credit = Credit {
            independent_y: f.independent,
            inner_y: f.f41_inner,
            independent_b: 2, // NW Blue and F43 west Blue; no local Blue door.
            prison_blue: false,
        };
        assert_eq!(
            witness(&r.tower, &pristine, credit, power, power - 50, &goal),
            expected,
            "earlier F47 route at {external} independent Yellow"
        );
    }
}
