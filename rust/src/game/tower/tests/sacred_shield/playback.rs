//! The one-use Flyer admits the two battles; accepted hits use ordinary Field
//! playback. The two orders exercise both roles (first guard vs seal opener).
use super::*;
use crate::game::{TileChanged, TurnSound, melee::Playback, tower::tests::boss_playback::Trial};
use bevy::prelude::*;
use std::fs;

fn pending(first: bool, west_first: bool) -> (Trial, Value, Location) {
    let mut r = berth();
    // Multi-hit fixture on the existing earned board. These combat stats match
    // the native seven-strike profile; earlier progression is not under test.
    r.stats.attack = 407;
    r.stats.defense = 354;
    spend(&mut r);
    r.follow(if west_first { "D9 R3" } else { "D9 R5" });
    let (dir, key) = if first {
        (Up, KeyCode::ArrowUp)
    } else {
        r.follow(if west_first { "U R" } else { "U L" });
        if west_first {
            (Right, KeyCode::ArrowRight)
        } else {
            (Left, KeyCode::ArrowLeft)
        }
    };
    let hp = r.stats.health;
    let mut t = Trial::new(&save(&r));
    assert!(matches!(
        r.step(dir),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 318, gold_gained: 200 },
            opened_gate,
            dialogue: None,
            ..
        } if opened_gate == (!first).then_some(GateOpening::One(flyer::SEAL))
    ));
    assert!(t.frame(0, &[key]).is_empty());
    assert_eq!(t.display(), Some((hp, 180)));
    let world = t.app.world();
    let battle = world.resource::<Playback>().0.as_ref().unwrap();
    assert!(battle.ready());
    assert_eq!((battle.enemy, battle.landing), (r.hero, r.hero.at));
    assert!(changes(&mut t).is_empty());
    (t, save(&r), r.hero)
}

fn changes(t: &mut Trial) -> Vec<Location> {
    t.app
        .world_mut()
        .resource_mut::<Messages<TileChanged>>()
        .drain()
        .map(|m| m.0)
        .collect()
}

#[test]
fn both_orders_present_all_hits_and_only_the_last_opens_the_original_seal() {
    for west_first in [true, false] {
        for first in [true, false] {
            let (mut t, _, guard) = pending(first, west_first);
            let hp = t.display().unwrap().0;
            assert!(t.frame(239, &[]).is_empty());
            for (dt, loss, foe) in [
                (1, 0, 133),
                (160, 106, 133),
                (160, 106, 86),
                (160, 212, 86),
                (160, 212, 39),
                (160, 318, 39),
                (160, 318, 0),
            ] {
                assert_eq!(
                    t.frame(dt, &[KeyCode::ArrowUp]),
                    [TurnSound::PresentedStrike]
                );
                assert_eq!(t.display(), Some((hp - loss, foe)));
                assert!(changes(&mut t).is_empty());
            }
            assert!(t.frame(299, &[]).is_empty());
            assert!(changes(&mut t).is_empty());
            assert!(t.frame(1, &[]).is_empty());
            let mut dirty = vec![guard];
            if !first {
                dirty.push(flyer::SEAL);
            }
            assert_eq!(changes(&mut t), dirty);
            assert_eq!(t.display(), None);
            assert!(t.frame(1000, &[]).is_empty());
            assert!(changes(&mut t).is_empty());
        }
    }
}

#[test]
fn last_guard_save_skip_and_reload_do_not_publish_a_second_victory() {
    use KeyCode::*;
    for (key, malformed) in [(Enter, false), (F5, false), (F9, false), (F9, true)] {
        let (mut t, after, guard) = pending(false, true);
        assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
        let view = t.display();
        if malformed {
            fs::write(&t.path, b"invalid slot").unwrap();
        }
        assert!(t.frame(0, &[key, ArrowLeft]).is_empty());
        if key == F9 && !malformed {
            assert_eq!(t.display(), None);
            assert!(changes(&mut t).is_empty());
            assert_eq!(fs::read(&t.path).unwrap(), t.ready);
            continue;
        }
        if malformed {
            assert_eq!(t.display(), view);
            assert!(changes(&mut t).is_empty());
            assert_eq!(fs::read(&t.path).unwrap(), b"invalid slot");
            assert!(t.frame(0, &[Enter]).is_empty());
        }
        assert_eq!(t.display(), None);
        assert_eq!(changes(&mut t), [guard, flyer::SEAL]);
        assert!(t.frame(1000, &[]).is_empty());
        assert!(changes(&mut t).is_empty());
        if key == F5 && !cfg!(feature = "dev-tools") {
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&t.path).unwrap()).unwrap(),
                after
            );
            assert!(t.frame(0, &[F9]).is_empty());
            assert_eq!(t.display(), None);
        }
    }
}
