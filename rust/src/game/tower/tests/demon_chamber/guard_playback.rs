//! The court owns the board, not a separate combat loop. Compare scheduled
//! fights with the same turns in the ordinary rules-only chamber fixture.
use super::*;
use crate::{
    app_state::AppState,
    game::{Player, StatusMessage, TileChanged, TurnSound, tower::tests::boss_playback::Trial},
};
use bevy::prelude::*;
use std::fs;

fn changes(t: &mut Trial) -> Vec<Location> {
    t.app
        .world_mut()
        .resource_mut::<Messages<TileChanged>>()
        .drain()
        .map(|m| m.0)
        .collect()
}
fn checkpoint(t: &mut Trial) -> Value {
    let w = t.app.world_mut();
    let (at, stats) = w
        .query_filtered::<(&TilePos, &PlayerStats), With<Player>>()
        .single(w)
        .unwrap();
    json!(
        Checkpoint::capture(
            w.resource::<Tower>(),
            Location { floor: 49, at: *at },
            *stats
        )
        .unwrap()
    )
}
fn quiet_ready(slot: &Value, key: KeyCode) -> Trial {
    let mut t = Trial::new(slot);
    assert!(t.frame(0, &[key]).is_empty());
    assert_eq!(
        t.display(),
        Some((slot["stats"]["health"].as_i64().unwrap() as i32, 230))
    );
    assert!(changes(&mut t).is_empty());
    t
}
fn three_strikes(t: &mut Trial, hp: i32) {
    // In this chamber fixture the hero deals 145 and the guard counters for 143.
    assert!(t.frame(239, &[]).is_empty());
    for (delay, view) in [(1, (hp, 85)), (160, (hp - 143, 85)), (160, (hp - 143, 0))] {
        assert_eq!(
            t.frame(delay, &[KeyCode::ArrowDown]),
            [TurnSound::PresentedStrike]
        );
        assert_eq!(t.display(), Some(view));
        assert!(changes(t).is_empty());
    }
    assert!(t.frame(299, &[]).is_empty());
    assert!(changes(t).is_empty());
}

#[test]
fn court_field_guards_use_the_same_playback_for_cardinals_and_legal_corners() {
    for (mut r, route, dir, key) in [
        (battle(), "U", Up, KeyCode::ArrowUp), // first cardinal
        (battle(), "U2 D R2 U2", Left, KeyCode::ArrowLeft), // next cardinal
        (weak_court(), "", Up, KeyCode::ArrowUp), // optional corner after Weakness
    ] {
        r.follow(route);
        let hp = r.stats.health;
        let mut t = quiet_ready(&save(&r), key);
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    hp_lost: 143,
                    gold_gained: 100
                },
                dialogue: None,
                ..
            }
        ));
        assert_eq!(checkpoint(&mut t), save(&r)); // committed once before the first beat
        three_strikes(&mut t, hp);
        assert!(t.frame(1, &[]).is_empty());
        assert_eq!(changes(&mut t), [r.hero]);
        assert!(t.frame(1000, &[]).is_empty());
        assert_eq!((t.display(), t.state()), (None, AppState::Playing));
        assert_eq!(checkpoint(&mut t), save(&r));
    }
}

#[test]
fn field_guard_slot_controls_never_replay_the_defeat() {
    use KeyCode::*;
    let mut r = battle();
    r.follow("U");
    let before = save(&r);
    r.step(Up);
    let after = save(&r);
    for (key, malformed) in [(Enter, false), (F5, false), (F9, false), (F9, true)] {
        let mut t = quiet_ready(&before, ArrowUp);
        assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
        if malformed {
            fs::write(&t.path, b"bad court slot").unwrap();
        }
        assert!(t.frame(0, &[key, ArrowDown]).is_empty());
        if key == F9 && !malformed {
            assert_eq!(t.display(), None);
            assert!(changes(&mut t).is_empty());
            assert_eq!(checkpoint(&mut t), before);
            continue;
        }
        if malformed {
            assert_eq!(t.display(), Some((r.stats.health + 143, 85)));
            assert!(changes(&mut t).is_empty());
            assert_eq!(fs::read(&t.path).unwrap(), b"bad court slot");
            assert!(t.frame(0, &[Enter]).is_empty());
        }
        assert_eq!(t.display(), None);
        assert_eq!(changes(&mut t), [r.hero]);
        assert_eq!(checkpoint(&mut t), after);
        if key == F5 && !cfg!(feature = "dev-tools") {
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&t.path).unwrap()).unwrap(),
                after
            );
            assert!(t.frame(0, &[F9]).is_empty());
            assert_eq!(checkpoint(&mut t), after);
        }
    }
}

fn king_hp(t: &Trial) -> i32 {
    match t.app.world().resource::<Tower>().floor(49).get(BOSS.at) {
        Some(Tile::Enemy(e)) => e.stats.health,
        _ => panic!("missing court King"),
    }
}
fn hard_slot(t: &mut Trial, key: KeyCode, disk: &[u8]) {
    let before = t.display();
    assert!(
        t.frame(0, &[key, KeyCode::Enter, KeyCode::ArrowUp])
            .is_empty()
    );
    assert_eq!(t.display(), before);
    assert_eq!(fs::read(&t.path).unwrap(), disk);
    assert_eq!(
        t.app.world().resource::<StatusMessage>().0,
        "Finish the current scene before saving or loading."
    );
    assert_eq!(king_hp(t), 8000);
}

#[test]
fn last_cardinal_keeps_slots_locked_until_one_fresh_weakness_confirmation() {
    use KeyCode::*;
    let mut r = battle();
    r.follow("U2 D R2 U2 L R U2 L2 D U L2 D2");
    let before = save(&r);
    let hp = r.stats.health;
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            dialogue: Some(Demon(Cue::Weakness)),
            ..
        }
    ));
    assert_eq!(r.confirm(Demon(Cue::Weakness)), Some(vec![BOSS]));
    let after = save(&r);
    for skip in [false, true] {
        let mut t = quiet_ready(&before, ArrowRight);
        let disk = if skip {
            b"invalid; keep the pending court".to_vec()
        } else {
            t.ready.clone()
        };
        fs::write(&t.path, &disk).unwrap();
        assert_eq!(
            t.app.world().resource::<Tower>().demon.modal(),
            Some(Demon(Cue::Weakness))
        );
        hard_slot(&mut t, F5, &disk);
        hard_slot(&mut t, F9, &disk);
        if skip {
            assert!(t.frame(0, &[Enter, ArrowRight]).is_empty());
        } else {
            three_strikes(&mut t, hp);
            hard_slot(&mut t, F9, &disk);
            assert!(t.frame(1, &[]).is_empty());
        }
        assert_eq!(changes(&mut t), [r.hero]);
        assert!(t.frame(0, &[Enter]).is_empty()); // first applied frame is unread
        assert_eq!(t.state(), AppState::Dialogue(Demon(Cue::Weakness)));
        hard_slot(&mut t, F9, &disk);
        hard_slot(&mut t, F5, &disk);
        assert!(t.frame(0, &[]).is_empty());
        assert!(t.frame(0, &[Enter]).is_empty());
        assert_eq!(changes(&mut t), [BOSS]);
        assert!(t.frame(0, &[]).is_empty());
        assert_eq!(t.state(), AppState::Playing);
        assert_eq!(king_hp(&t), 800);
        assert_eq!(checkpoint(&mut t), after);
        assert!(t.frame(0, &[F5]).is_empty());
        if !cfg!(feature = "dev-tools") {
            assert_eq!(
                serde_json::from_slice::<Value>(&fs::read(&t.path).unwrap()).unwrap(),
                after
            );
        } else {
            assert_eq!(fs::read(&t.path).unwrap(), disk);
        }
    }
}
