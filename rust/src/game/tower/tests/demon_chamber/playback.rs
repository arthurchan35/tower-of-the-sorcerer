//! The physical win commits once, but only two visible story confirmations
//! may release the seal and put the eleven original prizes on the board.
use super::*;
use crate::{
    app_state::AppState,
    game::{Player, StatusMessage, TurnSound, tower::tests::boss_playback::Trial},
};
use bevy::prelude::*;
use std::fs;

fn start() -> (Trial, PlayerStats) {
    let r = weak_court();
    let initial = r.stats;
    let mut t = Trial::new(&save(&r));
    assert!(t.frame(0, &[KeyCode::ArrowRight]).is_empty());
    assert_eq!(t.display(), Some((initial.health, 800)));
    let w = t.app.world_mut();
    let (at, stats) = w
        .query_filtered::<(&TilePos, &PlayerStats), With<Player>>()
        .single(w)
        .unwrap();
    assert_eq!(
        (*at, stats.health, stats.gold),
        (BOSS.at, initial.health - 965, initial.gold + 500)
    );
    assert_eq!(w.resource::<Tower>().demon.modal(), Some(Demon(Cue::Laugh)));
    (t, initial)
}
fn sealed(t: &Trial) {
    let floor = t.app.world().resource::<Tower>().floor(49);
    assert_eq!(
        floor.get(F49_UPPER.at),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    assert!(matches!(floor.get([4, 9].into()), Some(Tile::Enemy(e)) if e.id == 31));
    assert_ne!(
        floor.get([6, 9].into()),
        Some(&Tile::Item(ItemKind::DragonDagger))
    );
}
fn refused(t: &mut Trial, ms: u64, key: KeyCode) {
    let before = t.display();
    assert!(
        t.frame(ms, &[key, KeyCode::Enter, KeyCode::ArrowUp])
            .is_empty()
    );
    assert_eq!(t.display(), before);
    assert_eq!(
        fs::read(&t.path).unwrap(),
        b"invalid; do not read or replace"
    );
    assert_eq!(
        t.app.world().resource::<StatusMessage>().0,
        "Finish the current scene before saving or loading."
    );
    sealed(t);
}
fn read_lines(t: &mut Trial) {
    for cue in [Cue::Laugh, Cue::Farewell] {
        // A new edge on the first applied frame is still too early to read this line.
        assert!(t.frame(0, &[KeyCode::Enter]).is_empty());
        assert_eq!(t.state(), AppState::Dialogue(Demon(cue)));
        t.frame(0, &[]);
        for k in [KeyCode::F5, KeyCode::F9] {
            refused(t, 0, k);
            assert_eq!(
                t.app.world().resource::<Tower>().demon.modal(),
                Some(Demon(cue))
            );
        }
        t.frame(0, &[KeyCode::Enter]);
    }
    t.frame(0, &[]);
    assert_eq!(t.state(), AppState::Playing);
    let tower = t.app.world().resource::<Tower>();
    assert_eq!(tower.demon.modal(), None);
    assert_eq!(tower.floor(49).get(F49_UPPER.at), None);
    assert_eq!(
        tower.floor(49).get([4, 9].into()),
        Some(&Tile::Item(ItemKind::RedKey))
    );
    assert_eq!(
        tower.floor(49).get([6, 9].into()),
        Some(&Tile::Item(ItemKind::DragonDagger))
    );
}
#[test]
fn weakened_king_has_eleven_individual_strikes_then_two_fresh_lines() {
    let (mut t, s) = start();
    fs::write(&t.path, b"invalid; do not read or replace").unwrap();
    assert!(t.frame(239, &[]).is_empty());
    refused(&mut t, 1, KeyCode::F5);
    for i in 0..11 {
        assert_eq!(
            t.frame(if i == 0 { 0 } else { 160 }, &[]),
            [TurnSound::PresentedStrike]
        );
        assert_eq!(
            t.display(),
            Some((
                s.health - 193 * ((i + 1) / 2),
                (800 - 145 * (i / 2 + 1)).max(0)
            ))
        );
        assert_eq!(t.state(), AppState::Playing);
        sealed(&t);
    }
    refused(&mut t, 300, KeyCode::F9);
    assert!(t.frame(0, &[]).is_empty());
    assert_eq!(t.display(), None);
    read_lines(&mut t);
}
#[test]
fn skipping_the_weak_king_neither_confirms_the_laugh_nor_releases_loot() {
    let (mut t, _) = start();
    fs::write(&t.path, b"invalid; do not read or replace").unwrap();
    assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
    assert!(t.frame(1, &[KeyCode::Enter, KeyCode::ArrowDown]).is_empty());
    assert_eq!(t.display(), None);
    sealed(&t);
    read_lines(&mut t);
}
