//! The Dragon's gate cue belongs to the same consuming boundary as its body and loose items.
use super::*;
use crate::game::{DragonGateOpened, TileChanged, TurnSound, tower::tests::boss_playback::Trial};
use bevy::prelude::*;
use std::fs;

fn funded(col: i32) -> Trial {
    let mut r = mouth();
    r.follow(match col {
        4 => "L",
        5 => "",
        6 => "R",
        _ => unreachable!(),
    });
    // Model the same penetrating hit with or without an earned Dagger.
    r.stats.attack = if r.stats.has_dragon_dagger { 501 } else { 752 };
    r.stats.health = 3241;
    r.stats.defense = 432;
    Trial::new(&save(&r))
}

fn projection(t: &mut Trial, won: bool) {
    let w = t.app.world_mut();
    let gates: Vec<_> = w
        .resource_mut::<Messages<DragonGateOpened>>()
        .drain()
        .map(|cue| cue.0)
        .collect();
    let dirty: Vec<_> = w
        .resource_mut::<Messages<TileChanged>>()
        .drain()
        .map(|cue| cue.0)
        .collect();
    if won {
        assert_eq!(gates, [SEAL]);
        assert_eq!(
            dirty,
            [CENTER].into_iter().chain(CHANGES).collect::<Vec<_>>()
        );
    } else {
        assert!(gates.is_empty() && dirty.is_empty());
    }
}

#[test]
fn each_south_contact_withholds_one_complete_projection_until_natural_enter_or_save() {
    use KeyCode::*;
    for col in 4..=6 {
        let mut t = funded(col);
        assert!(t.frame(0, &[ArrowUp]).is_empty());
        assert_eq!(t.display(), Some((3241, 1500)));
        projection(&mut t, false);
        assert!(t.frame(239, &[]).is_empty());
        for (i, pair) in [
            (3241, 998),
            (3073, 998),
            (3073, 496),
            (2905, 496),
            (2905, 0),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                t.frame(if i == 0 { 1 } else { 160 }, &[]),
                [TurnSound::PresentedStrike]
            );
            assert_eq!(t.display(), Some(pair));
            projection(&mut t, false);
        }
        assert!(t.frame(299, &[]).is_empty());
        projection(&mut t, false);
        let keys: &[KeyCode] = match col {
            4 => &[],
            5 => &[Enter, ArrowUp],
            _ => &[F5, Enter, ArrowUp],
        };
        assert!(t.frame(1, keys).is_empty());
        assert_eq!(t.display(), None);
        projection(&mut t, true);
        let w = t.app.world_mut();
        let landed = w
            .query_filtered::<&TilePos, With<crate::game::Player>>()
            .single(w)
            .unwrap();
        assert_eq!(*landed, TilePos::new(col, 4));
        if col == 6 {
            #[cfg(not(feature = "dev-tools"))]
            {
                let data: serde_json::Value =
                    serde_json::from_slice(&fs::read(&t.path).unwrap()).unwrap();
                assert_eq!(data["dragon"], json!({"claimed":0}));
                assert_eq!(data["hero"]["at"], json!([6, 4]));
                assert_eq!(data["stats"]["health"], 2905);
            }
            #[cfg(feature = "dev-tools")]
            assert_eq!(fs::read(&t.path).unwrap(), t.ready);
        }
        assert!(t.frame(2000, &[F5]).is_empty());
        projection(&mut t, false);
    }
}

#[test]
fn a_load_at_the_last_deadline_either_cuts_the_gate_or_preserves_the_one_pending_finish() {
    use KeyCode::*;
    for valid in [true, false] {
        let mut t = funded(4);
        t.frame(0, &[ArrowUp]);
        for ms in [240, 160, 160, 160, 160] {
            assert_eq!(t.frame(ms, &[]), [TurnSound::PresentedStrike]);
        }
        if !valid {
            fs::write(&t.path, b"bad slot").unwrap();
        }
        assert!(t.frame(300, &[F9, F5, Enter, ArrowUp]).is_empty());
        projection(&mut t, false);
        if valid {
            assert_eq!(t.display(), None);
            assert!(live(t.app.world().resource::<Tower>()).is_some());
            assert_eq!(fs::read(&t.path).unwrap(), t.ready);
        } else {
            assert_eq!(t.display(), Some((2905, 0)));
            assert_eq!(fs::read(&t.path).unwrap(), b"bad slot");
        }
        assert!(t.frame(1, &[]).is_empty());
        projection(&mut t, !valid);
        assert!(t.frame(2000, &[]).is_empty());
        projection(&mut t, false);
    }
}

#[test]
fn without_playback_the_same_victory_and_single_gate_cue_are_immediate() {
    let mut t = funded(4);
    t.app
        .world_mut()
        .remove_resource::<crate::game::melee::Playback>();
    assert_eq!(t.frame(0, &[KeyCode::ArrowUp]), [TurnSound::Melee]);
    projection(&mut t, true);
    assert!(t.frame(2000, &[]).is_empty());
    projection(&mut t, false);
}
