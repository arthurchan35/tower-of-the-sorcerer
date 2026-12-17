//! Same stock last-guard save and physical contacts as the native regression.
//! The arena advances the domain once; playback owns only what the player sees.
use super::*;
use crate::{
    app_state::AppState,
    game::{Player, StatusMessage, TileChanged, TurnSound, tower::tests::boss_playback::Trial},
};
use bevy::prelude::*;
use std::fs;

const VICTORY: AppState = AppState::Dialogue(StoryBeat::Captain(Victory));

fn last_guard() -> Trial {
    let data = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/f10-last-guard-v52.json"
    ));
    Trial::new(&serde_json::from_str(data).unwrap())
}

fn dirty(t: &mut Trial) -> Vec<Location> {
    t.app
        .world_mut()
        .resource_mut::<Messages<TileChanged>>()
        .drain()
        .map(|m| m.0)
        .collect()
}

fn body(t: &mut Trial) -> (TilePos, i32, i32) {
    let w = t.app.world_mut();
    let (at, s) = w
        .query_filtered::<(&TilePos, &PlayerStats), With<Player>>()
        .single(w)
        .unwrap();
    (*at, s.health, s.gold)
}

fn supplies(t: &Trial, released: bool) {
    let tower = t.app.world().resource::<Tower>();
    let floor = tower.floor(10);
    assert_eq!(
        floor.get([5, 4].into()),
        (!released).then_some(&Tile::Blocker(Blocker::MagicDoor))
    );
    assert_eq!(
        floor.get([5, 0].into()),
        released.then_some(&Tile::Stairs(Stair::Up))
    );
    for x in 0..3 {
        for (pos, item) in [
            ([x, 7], ItemKind::Potion(500)),
            ([x, 8], ItemKind::AttackGem(3)),
            ([x + 8, 7], ItemKind::YellowKey),
            ([x + 8, 8], ItemKind::DefenseGem(3)),
        ] {
            assert_eq!(
                floor.get(pos.into()).copied(),
                released.then_some(Tile::Item(item))
            );
        }
    }
    assert!(
        tower.landing(loc(10, 5, 0)).is_none(),
        "the thief still owns actual transport"
    );
}

fn start_guard(t: &mut Trial) {
    assert!(t.frame(0, &[KeyCode::ArrowLeft]).is_empty());
    assert_eq!(t.display(), Some((815, 50)));
    assert_eq!(body(t), (TilePos::new(4, 5), 777, 209));
    assert!(dirty(t).is_empty());
    supplies(t, false);
}

fn challenge_and_start_duel(t: &mut Trial) {
    use KeyCode::*;
    t.frame(0, &[ArrowRight]);
    for _ in 0..5 {
        t.frame(0, &[ArrowUp]);
    }
    t.frame(0, &[]);
    assert_eq!(t.state(), AppState::Dialogue(StoryBeat::Captain(Challenge)));
    t.frame(0, &[Enter]);
    t.frame(0, &[]);
    assert_eq!(t.state(), AppState::Playing);
    assert!(t.frame(0, &[ArrowUp]).is_empty());
    assert_eq!(t.display(), Some((777, 100)));
    assert_eq!(body(t), (TilePos::new(5, 10), 399, 239));
    assert!(dirty(t).is_empty());
    supplies(t, false);
}

fn duel() -> Trial {
    let mut t = last_guard();
    start_guard(&mut t);
    assert!(t.frame(0, &[KeyCode::Enter]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 4, 5), loc(10, 5, 8)]);
    challenge_and_start_duel(&mut t);
    t
}

fn read_victory(t: &mut Trial) {
    use KeyCode::*;
    // Even an Enter edge on the first applied frame must leave the panel readable.
    assert!(t.frame(0, &[Enter, ArrowDown]).is_empty());
    assert_eq!(t.state(), VICTORY);
    supplies(t, false);
    for key in [F5, F9] {
        assert!(t.frame(0, &[key, Enter, ArrowDown]).is_empty());
        assert_eq!(t.state(), VICTORY);
        assert_eq!(
            t.app.world().resource::<StatusMessage>().0,
            "Finish the current scene before saving or loading."
        );
        supplies(t, false);
    }
    assert!(t.frame(0, &[]).is_empty());
    assert!(t.frame(0, &[Enter]).is_empty());
    assert!(t.frame(0, &[]).is_empty());
    assert_eq!(t.state(), AppState::Playing);
    supplies(t, true);
    assert_eq!(body(t), (TilePos::new(5, 10), 399, 239));
}

#[test]
fn last_guard_and_captain_share_natural_beats_but_release_different_boundaries() {
    let mut t = last_guard();
    start_guard(&mut t);
    assert!(t.frame(239, &[]).is_empty());
    for i in 0..5 {
        assert_eq!(
            t.frame(if i == 0 { 1 } else { 160 }, &[]),
            [TurnSound::PresentedStrike]
        );
        assert_eq!(
            t.display(),
            Some((815 - 19 * ((i + 1) / 2), (50_i32 - 20 * (i / 2 + 1)).max(0)))
        );
        assert!(dirty(&mut t).is_empty());
    }
    assert!(t.frame(299, &[]).is_empty());
    assert!(dirty(&mut t).is_empty());
    assert!(t.frame(1, &[]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 4, 5), loc(10, 5, 8)]);
    assert_eq!(t.display(), None);
    challenge_and_start_duel(&mut t);
    assert!(t.frame(239, &[]).is_empty());
    for i in 0..19 {
        assert_eq!(
            t.frame(if i == 0 { 1 } else { 160 }, &[]),
            [TurnSound::PresentedStrike]
        );
        assert_eq!(
            t.display(),
            Some((
                777 - 42 * ((i + 1) / 2),
                (100_i32 - 11 * (i / 2 + 1)).max(0)
            ))
        );
        assert!(dirty(&mut t).is_empty());
    }
    assert!(t.frame(299, &[]).is_empty());
    assert_eq!(t.display(), Some((399, 0)));
    assert!(dirty(&mut t).is_empty());
    assert!(t.frame(1, &[]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 5, 10)]);
    assert_eq!(t.display(), None);
    read_victory(&mut t);
}

#[test]
fn f5_settles_a_guard_but_only_displays_an_unread_captain_victory() {
    use KeyCode::*;
    let mut t = last_guard();
    start_guard(&mut t);
    assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
    assert!(t.frame(1, &[F5, Enter, ArrowRight]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 4, 5), loc(10, 5, 8)]);
    let stable = fs::read(&t.path).unwrap();
    #[cfg(not(feature = "dev-tools"))]
    {
        let saved: serde_json::Value = serde_json::from_slice(&stable).unwrap();
        let run = super::super::upper_corridors::load(saved.clone()).unwrap();
        assert_eq!(
            (run.hero, run.stats.health, run.stats.gold),
            (loc(10, 4, 5), 777, 209)
        );
        assert_eq!(saved["captain"], "challenge");
    }
    #[cfg(feature = "dev-tools")]
    assert_eq!(stable, t.ready);
    challenge_and_start_duel(&mut t);
    assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
    assert!(t.frame(1, &[F5, Enter, ArrowDown]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 5, 10)]);
    assert_eq!(fs::read(&t.path).unwrap(), stable);
    read_victory(&mut t);
    assert_eq!(fs::read(&t.path).unwrap(), stable);
    assert!(t.frame(0, &[F5]).is_empty());
    #[cfg(not(feature = "dev-tools"))]
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&t.path).unwrap()).unwrap()["captain"],
        "outro"
    );
    #[cfg(feature = "dev-tools")]
    assert_eq!(fs::read(&t.path).unwrap(), stable);
}

#[test]
fn enter_skips_only_remaining_strikes_and_a_valid_load_supersedes_the_whole_win() {
    use KeyCode::*;
    let mut t = duel();
    assert!(t.frame(1, &[Enter, ArrowDown]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 5, 10)]);
    read_victory(&mut t);
    for cross_floor in [false, true] {
        let mut t = duel();
        if cross_floor {
            let fresh = super::super::upper_corridors::save(&Run::new());
            fs::write(&t.path, serde_json::to_vec(&fresh).unwrap()).unwrap();
        }
        let disk = fs::read(&t.path).unwrap();
        assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
        assert!(t.frame(160, &[F9, F5, Enter, ArrowDown]).is_empty());
        assert_eq!(t.display(), None);
        assert_eq!(fs::read(&t.path).unwrap(), disk);
        assert!(dirty(&mut t).is_empty());
        assert!(t.frame(2000, &[]).is_empty());
        assert_eq!(t.state(), AppState::Playing);
        assert_eq!(
            t.app.world().resource::<crate::game::CurrentFloor>().0,
            if cross_floor { 1 } else { 10 }
        );
        if !cross_floor {
            start_guard(&mut t);
        }
    }
}

#[test]
fn failed_load_does_not_reveal_or_advance_the_pending_victory() {
    use KeyCode::*;
    let mut t = duel();
    assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
    fs::write(&t.path, b"bad slot").unwrap();
    assert!(t.frame(160, &[F9, F5, Enter, ArrowDown]).is_empty());
    assert_eq!(t.display(), Some((777, 89)));
    assert!(dirty(&mut t).is_empty());
    assert_eq!(fs::read(&t.path).unwrap(), b"bad slot");
    assert_eq!(t.frame(0, &[]), [TurnSound::PresentedStrike]);
    assert_eq!(t.display(), Some((735, 89)));
    assert!(t.frame(0, &[Enter]).is_empty());
    assert_eq!(dirty(&mut t), [loc(10, 5, 10)]);
    read_victory(&mut t);
}
