//! The stat exchange sits on an ordinary F27 → F28 approach, even on older saves.
use super::{
    upper_corridors::{at_floor24, load, save},
    *,
};
use crate::game::{
    mysterious_merchant::{SITE, replay},
    story::StoryBeat::MysteriousTrade,
};

fn arrived() -> Run {
    let mut r = at_floor24();
    r.follow("U L U R9");
    assert_eq!(r.hero, loc(28, 9, 0));
    r.follow("U4 L2 U2");
    assert_eq!(r.hero, loc(28, 7, 6));
    assert_eq!(
        (r.stats.health, r.stats.attack, r.stats.defense),
        (1719, 84, 135)
    );
    r
}

#[test]
fn a_real_loss_round_trips_but_a_positive_attack_that_invalidates_earned_history_does_not() {
    let mut r = arrived();
    let old = save(&r);
    for rules in [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
    ] {
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(
            replay(&r.tower, r.hero, &mut r.stats, rules, || panic!(
                "ineligible roll"
            ))
            .is_none()
        );
    }
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(MysteriousTrade)
    ));
    assert_eq!(save(&r), old);
    let rolled = |r: &mut Run, buckets| {
        replay(&r.tower, r.hero, &mut r.stats, TurnRules::STANDARD, || {
            Some(buckets)
        })
        .unwrap()
    };
    assert_eq!(
        replay(&r.tower, r.hero, &mut r.stats, TurnRules::STANDARD, || None)
            .unwrap()
            .status,
        "No roll available. Stats unchanged."
    );
    assert_eq!(
        rolled(&mut r, [0, 0, 34, 67]).status,
        "Trade: -0 ATK, +0 DEF."
    );
    assert_eq!(save(&r), old);
    // A83 is a genuine reduction, not a rerolled/padded positive result.
    let result = rolled(&mut r, [1, 0, 34, 0]);
    assert_eq!(result.status, "Trade: -1 ATK, +0 HP.");
    assert!(result.changes.is_empty() && result.next.is_none());
    let mut lower = old.clone();
    lower["stats"]["attack"] = 83.into();
    assert_eq!(save(&r), lower);
    r = load(lower.clone()).unwrap();
    assert_eq!(save(&r), lower);
    assert_eq!(
        rolled(&mut r, [99, 83, 34, 34]).status,
        "Trade: -83 ATK, +83 ATK."
    );
    assert_eq!(
        save(&r),
        lower,
        "same-stat clipping retains the two real amounts"
    );
    let impossible = PlayerStats {
        health: r.stats.health + 100,
        attack: 1,
        ..r.stats
    };
    let snapshot = checkpoint::Checkpoint::capture(&r.tower, r.hero, impossible).unwrap();
    let reason = snapshot
        .stage()
        .err()
        .expect("the old fight/equipment proof must fail");
    assert_eq!(reason.to_string(), "undamageable chamber guard");
    assert_eq!(
        rolled(&mut r, [82, 10, 34, 0]).status,
        "Unsafe trade refused. Stats unchanged."
    );
    assert_eq!(
        save(&r),
        lower,
        "no partial HP gain, ATK debit, or floor change"
    );
    assert_eq!(
        r.tower.floor(SITE.floor).get(SITE.at),
        Some(&Tile::Story(MysteriousTrade))
    );
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(MysteriousTrade)
    ));
    r.follow("D2 R2 D4 R");
    assert_eq!(r.hero, loc(27, 9, 0));
}

#[test]
fn a_legal_defense_loss_can_reach_zero_without_spending_gold_or_erasing_equipment() {
    let mut r = arrived();
    let mut expected = save(&r);
    for (remaining, lost) in [(36, 99), (0, 36)] {
        let receipt = replay(&r.tower, r.hero, &mut r.stats, TurnRules::STANDARD, || {
            Some([99, 0, 67, 0])
        })
        .unwrap();
        assert_eq!(receipt.status, format!("Trade: -{lost} DEF, +0 HP."));
        expected["stats"]["defense"] = remaining.into();
        assert_eq!(save(&r), expected);
        r = load(expected.clone()).unwrap();
    }
}

#[test]
fn stale_remote_occupied_or_unrooted_consent_cannot_roll() {
    fn no_draw(r: &mut Run, hero: Location) {
        assert!(
            replay(
                &r.tower,
                hero,
                &mut r.stats,
                TurnRules::STANDARD,
                || panic!("unreachable roll")
            )
            .is_none()
        );
    }
    let mut r = arrived();
    let hero = r.hero;
    no_draw(&mut r, loc(28, 6, 6));
    no_draw(&mut r, loc(27, 7, 6));
    no_draw(&mut Run::new(), hero);
    r.tower.set(hero, Tile::Wall);
    no_draw(&mut r, hero);
    r.tower.clear(hero);
    r.tower.clear(SITE);
    no_draw(&mut r, hero);
    r.tower.set(SITE, Tile::Story(MysteriousTrade));
    r.tower.clear(loc(27, 10, 0));
    assert!(r.tower.ordinary_berths(SITE).next().is_none());
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    no_draw(&mut r, hero);
}
