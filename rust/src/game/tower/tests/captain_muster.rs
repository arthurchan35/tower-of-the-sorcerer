//! Admission is a safety check, not a different fight or an alternate exit.
use super::*;
use crate::game::{captain::CaptainBeat, tower::checkpoint::Checkpoint};

const MUSTER: StoryBeat = StoryBeat::Captain(CaptainBeat::Muster);

fn weak_arrival() -> Run {
    let mut r = super::red_key::after_red_key();
    // Keep the small east potion; intentionally leave the large west one.
    r.follow("R D U2 L2");
    r.follow("R D7 L3 U4 L U3 D3 R D6 L6");
    r.follow("U4 R L D2 R2 D3 R3 U5");
    assert_eq!(r.hero, loc(10, 5, 5));
    assert_eq!(
        (
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold
        ),
        (611, 26, 23, 144)
    );
    assert_eq!(
        (r.stats.yellow_keys, r.stats.blue_keys, r.stats.red_keys),
        (0, 0, 0)
    );
    r
}

fn saved(r: &Run) -> Vec<u8> {
    serde_json::to_vec(&Checkpoint::capture(&r.tower, r.hero, r.stats).unwrap()).unwrap()
}

#[test]
fn ordinary_shortfall_preserves_paid_red_door_and_route_to_recovery() {
    let mut r = weak_arrival();
    let before = saved(&r);
    for rules in [
        TurnRules::STANDARD,
        TurnRules {
            invulnerable: true,
            no_clip: true,
        },
    ] {
        assert!(matches!(
            r.step_with(Up, rules),
            ActionResult::CaptainRefused {
                hp_needed: Some(170)
            }
        ));
        assert!(r.confirm(MUSTER).is_none());
        assert_eq!(saved(&r), before);
    }
    super::checkpoints::restore(&mut r);
    r.follow("D5 L3 U3 L2 D3");
    assert_eq!(r.hero, loc(9, 0, 1)); // Leave the paid door behind, without another fight or key.
    r.follow("R");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(9, 1, 1), 811, 144)
    );
    r.follow("L D U2 R2 D3 R3 U5");
    assert!(matches!(r.step(Up), ActionResult::Dialogue(beat) if beat == MUSTER));
    r.confirm(MUSTER).unwrap();
    r.follow("L U R R D D L L R U5");
    r.confirm(StoryBeat::Captain(CaptainBeat::Challenge))
        .unwrap();
    r.step(Up);
    r.confirm(StoryBeat::Captain(CaptainBeat::Victory)).unwrap();
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(10, 5, 10), 31, 226)
    );
}

#[test]
fn whole_live_roster_costs_exactly_780_and_is_rechecked_on_confirmation() {
    let mut r = weak_arrival();
    r.stats.health = 780;
    assert!(matches!(
        r.step(Up),
        ActionResult::CaptainRefused { hp_needed: Some(1) }
    ));
    r.stats.health += 1;
    assert!(matches!(r.step(Up), ActionResult::Dialogue(beat) if beat == MUSTER));
    // Stale/direct confirmation cannot seal an inadmissible party into the room.
    r.stats.health = 780;
    assert!(r.confirm(MUSTER).is_none());
    assert!(r.tower.floor(10).get([5, 4].into()).is_none());
    assert!(matches!(r.tower.floor(10).get([5, 7].into()), Some(Tile::Enemy(e)) if e.id == 8));
    r.stats.health += 1;
    r.confirm(MUSTER).unwrap();
}

#[test]
fn precleared_guard_is_not_required_but_the_captain_and_coin_headroom_are() {
    let mut r = weak_arrival();
    r.tower.clear(loc(10, 0, 8)); // One original Skeleton; not its future cell.
    r.stats.health = 742;
    assert!(matches!(
        r.step(Up),
        ActionResult::CaptainRefused { hp_needed: Some(1) }
    ));
    r.stats.health += 1;
    r.stats.attack = 0;
    assert!(matches!(
        r.step(Up),
        ActionResult::CaptainRefused { hp_needed: None }
    ));
    r.stats.attack = 26;
    // Seven guards and the Captain pay 76 base gold after this Skeleton is gone.
    r.stats.has_lucky_coin = true;
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 151;
    assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
    r.stats.gold -= 1;
    assert!(matches!(r.step(Up), ActionResult::Dialogue(beat) if beat == MUSTER));
    r.confirm(MUSTER).unwrap();
    assert!(r.tower.floor(10).get([4, 7].into()).is_none());
}
