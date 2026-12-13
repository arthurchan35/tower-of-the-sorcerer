use super::{
    portal_corridor::ready_mouth,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    combat::CombatOutcome, finale as ending, stats::MAX_SAVED_STAT, story::StoryBeat,
};
use serde_json::json;
use std::time::Duration;

mod playback;
mod reveal;

// Follow the two thief lines and fifteen Devil lines, including their timed
// handoff; the next physical action, never a confirmation, enters combat.
fn finish_speech(r: &mut Run) {
    let mut beat = bump(r);
    for i in 0..17 {
        let c = crate::game::story::confirm(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            beat,
            TurnRules::STANDARD,
        )
        .unwrap();
        let next = c.next.or_else(|| {
            r.tower
                .finale
                .tick(Duration::from_secs(1))
                .map(StoryBeat::Finale)
        });
        if i < 16 {
            beat = next.unwrap();
        } else {
            assert_eq!(next, None);
        }
    }
}

fn bump(r: &mut Run) -> StoryBeat {
    match r.step(Up) {
        ActionResult::Dialogue(beat) => beat,
        result => panic!("expected scene: {result:?}"),
    }
}
fn capable() -> Run {
    let mut r = ready_mouth();
    // Combat boundaries in isolation; the native acceptance uses these exact
    // numbers from 64 receipts on the ordinary, unedited F12 training route.
    (
        r.stats.health,
        r.stats.attack,
        r.stats.defense,
        r.stats.gold,
    ) = (6893, 850, 654, 241);
    r
}

#[test]
fn one_way_admission_uses_exact_normal_fight_and_payable_reward() {
    let mut r = capable();
    let orig = r.stats;
    r.stats.health = 2485;
    r.stats.attack = 601;
    r.stats.defense = 432;
    let weak = save(&r);
    let cheat = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        r.step_with(Up, cheat),
        ActionResult::FinaleRefused {
            hp_needed: Some(11292)
        }
    ));
    assert_eq!(save(&r), weak);
    r.stats = orig;
    r.stats.health = 6482;
    assert!(matches!(
        r.step(Up),
        ActionResult::FinaleRefused { hp_needed: Some(1) }
    ));
    r.stats.health = 6483;
    r.stats.attack = 190;
    assert!(matches!(
        r.step(Up),
        ActionResult::FinaleRefused { hp_needed: None }
    ));
    r.stats.attack = 850;
    r.stats.gold = MAX_SAVED_STAT - 499;
    assert!(matches!(r.step(Up), ActionResult::FinaleRewardLimit));
    assert_eq!(r.hero, ending::MOUTH);
    r.stats.gold -= 1;
    assert!(matches!(r.step(Up),ActionResult::ChangedFloor{to} if to==ending::ENTRY));
    assert_eq!(r.tower.finale.phase, Some(ending::Phase::AwaitingThief));
    assert!(load(save(&r)).is_ok());
}

#[test]
fn source_morph_during_dialogue_then_separate_real_combat_once() {
    let mut r = capable();
    r.step(Up);
    let pristine = r.stats;
    let before = save(&r);
    let mut beat = bump(&mut r);
    for i in 0..17 {
        assert!(matches!(beat, StoryBeat::Finale(_)));
        assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(matches!(r.step(Left),ActionResult::Dialogue(blocked) if blocked==beat));
        assert_eq!(r.hero, ending::ENTRY);
        assert_eq!(r.stats, pristine);
        assert_eq!(
            matches!(r.tower.floor(50).get(ending::ACTOR.at),Some(Tile::Enemy(e)) if e.id==34),
            i >= 2
        );
        let c = crate::game::story::confirm(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            beat,
            TurnRules::STANDARD,
        )
        .unwrap();
        if i == 1 {
            assert_eq!(c.next, None);
            beat = StoryBeat::Finale(r.tower.finale.tick(Duration::from_secs(1)).unwrap());
        } else if i == 16 {
            assert_eq!(c.next, None);
        } else {
            beat = c.next.unwrap();
        }
    }
    let ready = save(&r);
    assert_eq!(ready["finale"], "boss_ready");
    assert_ne!(before, ready);
    // Even a changed future in-chamber wallet must not overflow the actual payout.
    r.stats.gold = MAX_SAVED_STAT - 499;
    assert!(matches!(r.step(Up), ActionResult::FinaleRewardLimit));
    assert_eq!((r.hero, r.stats.health), (ending::ENTRY, pristine.health));
    r = load(ready.clone()).unwrap();
    let cheat = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.step_with(Right, cheat);
    assert!(matches!(r.step_with(Right, cheat), ActionResult::Bumped));
    r.step(Left);
    assert!(matches!(
        r.step_with(Up, cheat),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 6482,
                gold_gained: 500
            },
            dialogue: Some(StoryBeat::Finale(ending::CREDITS)),
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (ending::ACTOR, 411, 741)
    );
    assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    r.confirm(StoryBeat::Finale(ending::CREDITS)).unwrap();
    let win = save(&r);
    assert_eq!(win["finale"], "complete");
    assert_eq!(win["cells"], ready["cells"]);
    r = load(win.clone()).unwrap();
    assert!(r.tower.finale.complete());
    assert!(matches!(r.step(Down), ActionResult::Bumped));
    assert!(r.confirm(StoryBeat::Finale(ending::CREDITS)).is_none());
    assert_eq!(save(&r), win);
}

#[test]
fn outside_history_and_inside_pose_are_proved_independently() {
    let mut r = capable();
    let mut v21 = save(&r);
    v21["content"] = json!("tower-f01-f49-v21");
    assert_eq!(load(v21.clone()).unwrap().hero, ending::MOUTH);
    r.step(Up);
    let arrived = save(&r);
    let bad = |v| assert!(load(v).is_err());
    for (k, v) in [
        ("content", json!("tower-f01-f49-v21")),
        ("hero", json!(ending::MOUTH)),
        ("hero", json!(loc(50, 3, 5))),
        ("hero", json!(loc(50, i32::MIN, 5))),
        ("hero", json!(loc(50, i32::MAX, i32::MIN))),
        ("hero", json!(ending::ACTOR)),
        ("finale", json!("complete")),
        ("plot18", json!("puppet_revealed")),
        ("finale", json!("interlude")),
    ] {
        let mut copy = arrived.clone();
        copy[k] = v;
        bad(copy);
    }
    for at in [[5, 6], [5, 7], [10, 10]] {
        let mut copy = arrived.clone();
        append(&mut copy, loc(50, at[0], at[1]), "empty");
        bad(copy);
    }
    let mut copy = arrived.clone();
    copy["stats"]["health"] = json!(6482);
    bad(copy);
    let mut copy = arrived.clone();
    copy["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(crate::game::portal_corridor::DOOR));
    copy["stats"]["red_keys"] = json!(1);
    bad(copy);
    let mut lost_phase = arrived;
    lost_phase.as_object_mut().unwrap().remove("finale");
    bad(lost_phase);
    v21["finale"] = json!("awaiting_thief");
    bad(v21);
}

#[test]
fn source_chamber_and_true_boss_are_not_a_stair_or_the_f49_fight() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows = data::filter_floor(&map, 50);
    let props = properties();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_]| {
        read_floor(
            50,
            rows,
            &stats,
            &props,
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, at) = build(&rows).unwrap();
    assert_eq!(at, ending::ENTRY.at);
    assert_eq!(rows.len(), 114);
    assert_eq!(
        floor
            .iter()
            .filter(|(_, t)| **t == Tile::Blocker(Blocker::Starscape))
            .count(),
        96
    );
    assert_eq!(floor.iter().filter(|(_, t)| **t == Tile::Wall).count(), 16);
    assert_eq!(floor.get(ending::ACTOR.at), Some(&ending::THIEF_TILE));
    assert_eq!(floor.iter().count(), 113);
    assert_eq!(
        stats[&34],
        EnemyStats {
            health: 5000,
            attack: 1580,
            defense: 190,
            gold: 500
        }
    );
    for i in 0..rows.len() {
        let mut bad = rows.clone();
        bad.remove(i);
        assert!(build(&bad).is_err());
        let mut bad = rows.clone();
        bad[i].point.x += 0.5;
        assert!(build(&bad).is_err());
    }
    let mut bad = rows.clone();
    bad.iter_mut().find(|m| m.id == 46).unwrap().id = 34;
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad.push(rows[0]);
    assert!(build(&bad).is_err());
}

#[test]
fn completing_the_real_turn_is_a_terminal_input_state_not_a_save_or_a_title() {
    use crate::{
        app_state::AppState,
        game::{CurrentFloor, GamePlugin, Player, save_slot::SaveSlot},
        input::InputPlugin,
    };
    use bevy::{
        prelude::{App, ButtonInput, KeyCode, MinimalPlugins, State, With},
        state::app::StatesPlugin,
    };
    use std::fs;
    let mut r = capable();
    r.step(Up);
    finish_speech(&mut r);
    let ready = serde_json::to_vec(&save(&r)).unwrap();
    let path = std::env::temp_dir().join(format!(
        "tower-f50-result-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&path, &ready).unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(SaveSlot::at(path.clone()));
    app.update();
    let press = |a: &mut App, key| {
        a.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        a.update();
        a.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        a.update();
    };
    let state = |a: &App| *a.world().resource::<State<AppState>>().get();
    let hero = |a: &mut App| {
        let f = a.world().resource::<CurrentFloor>().0;
        let w = a.world_mut();
        let (at, s) = w
            .query_filtered::<(&TilePos, &PlayerStats), With<Player>>()
            .single(w)
            .unwrap();
        (Location { floor: f, at: *at }, *s)
    };
    use KeyCode::{ArrowLeft, ArrowUp, Enter, F5, F9, KeyH, KeyN};
    press(&mut app, F9);
    press(&mut app, ArrowUp);
    assert_eq!(
        state(&app),
        AppState::Dialogue(StoryBeat::Finale(ending::CREDITS))
    );
    for key in [F5, F9] {
        press(&mut app, key);
    }
    assert_eq!(fs::read(&path).unwrap(), ready);
    press(&mut app, Enter);
    assert_eq!(state(&app), AppState::CampaignComplete);
    for key in [ArrowLeft, KeyH, Enter] {
        press(&mut app, key);
    }
    let (pos, stats) = hero(&mut app);
    assert_eq!((pos, stats.health, stats.gold), (ending::ACTOR, 411, 741));
    assert_eq!(fs::read(&path).unwrap(), ready);
    // Before explicitly saving, F9 can still return to the old fight.
    press(&mut app, F9);
    assert_eq!(state(&app), AppState::Playing);
    assert_eq!(hero(&mut app).0, ending::ENTRY);
    press(&mut app, ArrowUp);
    press(&mut app, Enter);
    press(&mut app, F5);
    let disk = fs::read(&path).unwrap();
    #[cfg(not(feature = "dev-tools"))]
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&disk).unwrap()["finale"],
        "complete"
    );
    #[cfg(feature = "dev-tools")]
    assert_eq!(disk, ready); // Never writes a normal save.
    press(&mut app, KeyN);
    assert_eq!(state(&app), AppState::Playing);
    assert_eq!(hero(&mut app), (loc(1, 5, 0), PlayerStats::default()));
    assert_eq!(fs::read(&path).unwrap(), disk);
    press(&mut app, F9);
    #[cfg(not(feature = "dev-tools"))]
    assert_eq!(
        (state(&app), hero(&mut app).0),
        (AppState::CampaignComplete, ending::ACTOR)
    );
    #[cfg(feature = "dev-tools")]
    assert_eq!(
        (state(&app), hero(&mut app).0),
        (AppState::Playing, ending::ENTRY)
    );
    fs::remove_file(path).unwrap();
}

#[test]
fn coin_finale_reserves_and_pays_the_same_thousand_gold() {
    let mut r = capable();
    r.stats.has_lucky_coin = true; // Boundary test independent of the F0 replay.
    r.stats.gold = MAX_SAVED_STAT - 999;
    assert!(matches!(r.step(Up), ActionResult::FinaleRewardLimit));
    assert_eq!(r.hero, ending::MOUTH);
    r.stats.gold -= 1;
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor { .. }));
    finish_speech(&mut r);
    r.stats.gold += 1;
    assert!(matches!(r.step(Up), ActionResult::FinaleRewardLimit));
    r.stats.gold -= 1;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 1000,
                hp_lost: 6482
            },
            ..
        }
    ));
    assert_eq!(r.stats.gold, MAX_SAVED_STAT);
    r.stats.gold = 999;
    assert!(ending::restore(&mut r.tower, ending::Phase::Complete, r.hero, &r.stats).is_err());
    r.stats.gold = 1000;
    assert!(ending::restore(&mut r.tower, ending::Phase::Complete, r.hero, &r.stats).is_ok());
}
