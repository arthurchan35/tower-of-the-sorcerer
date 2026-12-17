//! Both physical fights come from one ordinary stock campaign checkpoint.
//! The west victory conceals the east actor; only its separate defeat cuts the room.
use super::*;
use crate::{
    app_state::AppState,
    game::{Player, TileChanged, TurnSound, melee::Playback, tower::tests::boss_playback::Trial},
};
use bevy::prelude::*;
use std::fs;

struct Fight {
    before: Value,
    after: Value,
    key: KeyCode,
    sites: Vec<Location>,
    hp: i32,
}

fn encounters() -> [Fight; 2] {
    let mut r = load(
        serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/f41-west-high-v52.json"
        )))
        .unwrap(),
    )
    .unwrap();
    let fight = |r: &mut Run, dir, key, sites: Vec<Location>, phase, hp, gold| {
        assert_eq!((r.stats.health, r.stats.gold), (hp, gold));
        let before = save(r);
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    hp_lost: 144,
                    gold_gained: 90
                },
                dialogue: None,
                ..
            }
        ));
        assert_eq!((r.hero, r.tower.down_flyer), (sites[0], Some(phase)));
        Fight {
            before,
            after: save(r),
            key,
            sites,
            hp,
        }
    };
    use KeyCode::*;
    let west = fight(
        &mut r,
        Left,
        ArrowLeft,
        vec![event::WEST, event::EAST],
        Phase::Hidden,
        1135,
        3076,
    );
    // The Blue is picked up separately. Enter from the inner Yellow; all three
    // outer Yellows stay shut, so the concealed High cannot retreat to (10,9).
    r.follow("R2 U D L D4 R3 R3 U4");
    assert_eq!(r.hero, loc(41, 8, 9));
    assert!(matches!(
        r.step(Right),
        ActionResult::RevealedPassage { .. }
    ));
    assert_eq!(r.tower.down_flyer, Some(Phase::Exposed));
    let east = fight(
        &mut r,
        Right,
        ArrowRight,
        vec![event::EAST, event::CUT, event::DROP],
        Phase::Ground,
        557,
        3246,
    );
    assert_eq!(
        r.tower.floor(41).get(event::DROP.at),
        Some(&Tile::Item(ItemKind::DownFlyer))
    );
    [west, east]
}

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
    let hero = Location { floor: 41, at: *at };
    json!(
        super::super::super::checkpoint::Checkpoint::capture(w.resource::<Tower>(), hero, *stats)
            .unwrap()
    )
}

impl Fight {
    fn start(&self) -> Trial {
        let mut t = Trial::new(&self.before);
        assert!(t.frame(0, &[self.key]).is_empty());
        assert_eq!(t.display(), Some((self.hp, 200)));
        let playback = t.app.world().resource::<Playback>().0.as_ref().unwrap();
        assert!(playback.ready());
        assert_eq!(
            (playback.enemy, playback.landing),
            (self.sites[0], self.sites[0].at)
        );
        assert_eq!(checkpoint(&mut t), self.after); // exactly one committed domain turn
        assert!(changes(&mut t).is_empty()); // no premature sprite/loot update
        t
    }
    fn finished(&self, t: &mut Trial) {
        assert_eq!(t.display(), None);
        assert_eq!(changes(t), self.sites);
        assert!(t.frame(1000, &[]).is_empty());
        assert!(changes(t).is_empty());
        assert_eq!(t.state(), AppState::Playing);
        assert_eq!(checkpoint(t), self.after);
    }
}

#[test]
fn both_highs_play_each_strike_before_publishing_their_own_tiles() {
    for f in encounters() {
        let mut t = f.start();
        assert!(t.frame(239, &[]).is_empty());
        assert_eq!(t.display(), Some((f.hp, 200)));
        for (ms, pair) in [
            (1, (f.hp, 82)),
            (160, (f.hp - 144, 82)),
            (160, (f.hp - 144, 0)),
        ] {
            assert_eq!(
                t.frame(ms, &[KeyCode::ArrowDown]),
                [TurnSound::PresentedStrike]
            );
            assert_eq!(t.display(), Some(pair));
            assert!(changes(&mut t).is_empty());
        }
        assert!(t.frame(299, &[]).is_empty());
        assert!(changes(&mut t).is_empty());
        assert!(t.frame(1, &[]).is_empty());
        f.finished(&mut t);
    }
}

#[test]
fn enter_and_f5_finish_once_without_reading_a_scene_or_collecting_the_flyer() {
    use KeyCode::*;
    for f in encounters() {
        for key in [Enter, F5] {
            let mut t = f.start();
            assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
            assert!(t.frame(1, &[key, ArrowDown]).is_empty());
            f.finished(&mut t);
            let disk = fs::read(&t.path).unwrap();
            if key == F5 && !cfg!(feature = "dev-tools") {
                assert_eq!(serde_json::from_slice::<Value>(&disk).unwrap(), f.after);
                assert!(t.frame(0, &[F9]).is_empty());
                assert_eq!(checkpoint(&mut t), f.after);
            } else {
                assert_eq!(disk, t.ready);
            }
        }
    }
}

#[test]
fn f9_supersedes_the_pending_projection_only_when_the_slot_is_valid() {
    use KeyCode::*;
    for f in encounters() {
        for valid in [true, false] {
            let mut t = f.start();
            assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
            if !valid {
                fs::write(&t.path, b"bad slot").unwrap();
            }
            assert!(t.frame(160, &[F9, F5, Enter, ArrowDown]).is_empty());
            assert!(changes(&mut t).is_empty());
            if valid {
                assert!(t.frame(1000, &[]).is_empty());
                assert_eq!(t.display(), None);
                assert!(changes(&mut t).is_empty());
                assert_eq!(fs::read(&t.path).unwrap(), t.ready);
                assert_eq!(checkpoint(&mut t), f.before);
            } else {
                assert_eq!(t.display(), Some((f.hp, 82)));
                assert_eq!(fs::read(&t.path).unwrap(), b"bad slot");
                assert_eq!(t.frame(0, &[]), [TurnSound::PresentedStrike]);
                assert_eq!(t.display(), Some((f.hp - 144, 82)));
                assert!(t.frame(1, &[Enter]).is_empty());
                f.finished(&mut t);
            }
        }
    }
}
