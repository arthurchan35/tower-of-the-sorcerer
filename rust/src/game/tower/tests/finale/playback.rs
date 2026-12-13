//! The domain already owns the credited win; only its presentation is pending.
use super::*;
use crate::{
    app_state::AppState,
    game::{Player, StatusMessage, TurnSound, tower::tests::boss_playback::Trial},
};
use bevy::prelude::*;
use std::fs;

const CREDITS: AppState = AppState::Dialogue(StoryBeat::Finale(ending::CREDITS));

impl Trial {
    fn finale() -> Self {
        let mut r = capable();
        r.step(Up);
        finish_speech(&mut r);
        Self::new(&save(&r))
    }
    fn start(&mut self) {
        assert!(self.frame(0, &[KeyCode::ArrowUp]).is_empty());
        assert_eq!(self.display(), Some((6893, 5000)));
        assert_eq!(self.state(), AppState::Playing);
        let w = self.app.world_mut();
        let tower = w.resource::<Tower>();
        assert_eq!(tower.finale.modal(), Some(ending::CREDITS));
        assert!(tower.finale.complete() && tower.floor(50).get(ending::ACTOR.at).is_none());
        let (at, s) = w
            .query_filtered::<(&TilePos, &PlayerStats), With<Player>>()
            .single(w)
            .unwrap();
        assert_eq!((*at, s.health, s.gold), (ending::ACTOR.at, 411, 741));
    }
    fn read_credit(&mut self) {
        // First applied frame ignores an edge, even if it agrees with the finishing key.
        self.frame(0, &[KeyCode::Enter]);
        self.frame(0, &[]);
        assert_eq!(self.state(), CREDITS);
        self.frame(0, &[KeyCode::Enter]);
        self.frame(0, &[]);
        assert_eq!(self.state(), AppState::CampaignComplete);
    }
}

#[test]
fn true_devil_shows_all_fifteen_beats_before_unread_credits() {
    let mut t = Trial::finale();
    t.start();
    assert!(t.frame(239, &[]).is_empty());
    for i in 0..15 {
        assert_eq!(
            t.frame(if i == 0 { 1 } else { 160 }, &[]),
            [TurnSound::PresentedStrike]
        );
        assert_eq!(
            t.display(),
            Some((
                6893 - 926 * ((i + 1) / 2),
                (5000_i32 - 660 * (i / 2 + 1)).max(0)
            ))
        );
        assert_eq!(t.state(), AppState::Playing);
    }
    // A bad load on the exact end deadline must not fall through to a credit, save or strike.
    fs::write(&t.path, b"bad slot").unwrap();
    assert!(
        t.frame(300, &[KeyCode::F9, KeyCode::F5, KeyCode::Enter])
            .is_empty()
    );
    assert_eq!(t.display(), Some((411, 0)));
    assert_eq!(fs::read(&t.path).unwrap(), b"bad slot");
    assert!(
        t.app
            .world()
            .resource::<StatusMessage>()
            .0
            .starts_with("Load failed:")
    );
    assert!(t.frame(0, &[]).is_empty());
    assert_eq!(t.display(), None);
    t.read_credit();
}

#[test]
fn final_skip_and_early_checkpoint_do_not_confirm_or_write_before_credits() {
    for skip in [KeyCode::Enter, KeyCode::F5] {
        let mut t = Trial::finale();
        t.start();
        assert!(t.frame(5, &[skip, KeyCode::ArrowDown]).is_empty());
        assert_eq!(t.display(), None);
        assert_eq!(fs::read(&t.path).unwrap(), t.ready);
        t.read_credit();
        t.frame(0, &[KeyCode::F5]);
        #[cfg(not(feature = "dev-tools"))]
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&t.path).unwrap()).unwrap()["finale"],
            "complete"
        );
        #[cfg(feature = "dev-tools")]
        assert_eq!(fs::read(&t.path).unwrap(), t.ready);
    }
}

#[test]
fn staged_f9_cancels_only_this_pending_credit_and_wins_over_f5_or_confirm() {
    let mut t = Trial::finale();
    t.start();
    assert_eq!(t.frame(240, &[]), [TurnSound::PresentedStrike]);
    assert!(
        t.frame(160, &[KeyCode::F9, KeyCode::F5, KeyCode::Enter])
            .is_empty()
    );
    assert_eq!(t.display(), None);
    assert_eq!(t.state(), AppState::Playing);
    assert_eq!(fs::read(&t.path).unwrap(), t.ready);
    assert_eq!(t.app.world().resource::<Tower>().finale.modal(), None);
    // The restored live boss really is back; no orphan credit/strike from the old battle.
    assert!(t.frame(1500, &[]).is_empty());
    t.start();
}

#[test]
fn the_checkpoint_exception_requires_the_actual_boss_site_and_pending_scene() {
    let mut t = Trial::finale();
    t.start();
    // A stale presentation from a different location is not permission to load.
    let w = t.app.world_mut();
    *w.query_filtered::<&mut TilePos, With<Player>>()
        .single_mut(w)
        .unwrap() = ending::ENTRY.at;
    assert!(t.frame(1, &[KeyCode::F9, KeyCode::F5]).is_empty());
    assert_eq!(t.display(), Some((6893, 5000)));
    assert_eq!(
        t.app.world().resource::<Tower>().finale.modal(),
        Some(ending::CREDITS)
    );
    assert_eq!(
        t.app.world().resource::<StatusMessage>().0,
        "Finish the current scene before saving or loading."
    );
    assert_eq!(fs::read(&t.path).unwrap(), t.ready);
}
