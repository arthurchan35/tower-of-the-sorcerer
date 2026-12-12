//! Reproduce the elders and the pad by walking from F1, never from a manufactured award.
use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    notepad::{self, Elder, ITEM},
    story::{self, StoryBeat},
};
use serde_json::json;

mod blue_merchant;
mod guard_doors;
mod hidden_floor;
mod slow_down;
mod symmetry;
mod west_elder;
mod yellow_merchant;

const ELDER: Location = Elder::MerchantAdvice.site();
const MERCHANT: StoryBeat = StoryBeat::NotepadClue(Elder::MerchantAdvice);
const CLUE: &str = Elder::MerchantAdvice.line();

fn approach() -> Run {
    let mut r = super::sword::after_first_bat(false);
    // Take the spare keys on F4, then clear the ordinary west approach on F5.
    r.follow("U2 D9 L5 U3 R3 D3 R D L2 R U4 L3 D4");
    r.follow("R4 U10 L2 D4 L3 D R D3 L R2");
    assert_eq!(r.hero, loc(5, 2, 2), "F5 approach: {:?}", r.stats);
    r
}
fn elder(r: &mut Run) {
    r.follow("L U3 L U R3 U2 L3 U2");
    assert_eq!(r.hero, loc(6, 0, 9), "{:?}", r.stats);
    r.follow("D4 R5 D5 L5 U2 R3");
    assert_eq!(r.hero, loc(6, 3, 2), "{:?}", r.stats);
}
fn collect(r: &mut Run) {
    let stats = r.stats;
    assert!(matches!(
        r.step(Right),
        ActionResult::PickedUp {
            item: ItemKind::Notepad,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats), (ITEM, stats));
    assert!(r.tower.has_notepad());
}
fn hear(r: &mut Run) {
    let before = (r.hero, r.stats);
    let before_save = save(r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(MERCHANT)));
    assert_eq!(save(r), before_save, "bumping is not confirmation");
    assert_eq!(r.confirm(MERCHANT), Some(vec![ELDER]));
    assert!(r.confirm(MERCHANT).is_none());
    assert_eq!((r.hero, r.stats), before);
}
#[test]
fn the_five_ordinary_ownership_departure_and_recording_states_round_trip() {
    for pickup_first in [true, false] {
        let mut r = approach();
        restore(&mut r); // neither
        assert!(!r.tower.has_notepad());
        if pickup_first {
            collect(&mut r);
            restore(&mut r); // pad only
            assert!(r.tower.notepad_entries().next().is_none());
            r.step(Left);
        }
        elder(&mut r);
        hear(&mut r);
        restore(&mut r); // both+recorded, or departure only
        assert_eq!(
            r.tower.notepad_entries().next(),
            pickup_first.then_some(CLUE)
        );
        assert_eq!(r.tower.has_notepad(), pickup_first);
        assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
        r.step(Down);
        r.follow("L3 D2 R5 U5 L5 U5 D R3 D2 L3 D R D3 L R2");
        assert_eq!(r.hero, loc(5, 2, 2));
        if !pickup_first {
            collect(&mut r);
        }
        assert!(r.tower.has_notepad());
        restore(&mut r); // both+missed is distinct from both+recorded, forever.
        assert_eq!(
            r.tower.notepad_entries().next(),
            pickup_first.then_some(CLUE)
        );
        let data = save(&r);
        assert_eq!(
            data.get("journal"),
            pickup_first.then_some(&json!(["f6_elder_trading"]))
        );
    }
}

#[test]
fn checkpoint_proves_both_landmarks_without_declaring_every_departure_a_note() {
    let mut r = approach();
    let mut old = save(&r);
    for version in ["tower-f01-f50-v8", "tower-f01-f50-v9", "tower-f01-f50-v10"] {
        old["content"] = json!(version);
        assert!(load(old.clone()).is_ok());
        for (item, elder, note) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let mut bad = old.clone();
            if item {
                append(&mut bad, ITEM, "empty");
            }
            if elder {
                append(&mut bad, ELDER, "empty");
            }
            if note {
                bad["f6_merchant_note"] = json!(true);
            }
            assert!(load(bad).is_err());
        }
    }
    let before = save(&r);
    for (site, value) in [
        (ITEM, "early_blue_key_tip"),
        (ELDER, "tunnel"),
        (loc(4, 5, 10), "empty"), // the Clay Jar never leaves
    ] {
        let mut bad = before.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    collect(&mut r);
    r.step(Left);
    elder(&mut r);
    let before = save(&r);
    hear(&mut r);
    let both = save(&r);
    for site in [
        ITEM,
        ELDER,
        loc(3, 4, 2),
        loc(2, 2, 4),
        loc(5, 1, 4),
        loc(6, 0, 1),
    ] {
        let mut bad = both.clone();
        let cells = bad["cells"].as_array_mut().unwrap();
        let n = cells.len();
        cells.retain(|c| c["site"] != json!(site));
        assert_eq!(cells.len() + 1, n, "missing test scar {site:?}");
        assert!(load(bad).is_err(), "forged without {site:?}");
    }
    let mut bad = before;
    bad["journal"] = json!(["f6_elder_trading"]);
    assert!(load(bad).is_err());
    for site in [ITEM, ELDER] {
        let mut bad = save(&Run::new());
        append(&mut bad, site, "empty");
        assert!(load(bad).is_err(), "receipt before prison");
    }
    let mut bad = both;
    bad["f6_merchant_note"] = json!("free text");
    assert!(load(bad).is_err());
}

#[test]
fn no_assist_or_wall_contact_can_take_the_pad_or_retire_the_elder() {
    let mut r = approach();
    let rules =
        [(true, false), (false, true), (true, true)].map(|(invulnerable, no_clip)| TurnRules {
            invulnerable,
            no_clip,
        });
    let before = save(&r);
    for mode in rules {
        assert!(matches!(r.step_with(Right, mode), ActionResult::Bumped));
    }
    assert_eq!(save(&r), before);
    assert!(!notepad::can_touch(
        &r.tower,
        loc(5, 3, 1),
        ITEM,
        TurnRules::STANDARD
    ));
    assert!(!notepad::can_touch(
        &r.tower,
        ITEM,
        ITEM,
        TurnRules::STANDARD
    ));
    assert!(r.confirm(MERCHANT).is_none());
    elder(&mut r);
    let before = save(&r);
    for mode in rules {
        assert!(matches!(r.step_with(Up, mode), ActionResult::Bumped));
        assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, MERCHANT, mode).is_none());
    }
    assert!(!notepad::can_touch(
        &r.tower,
        loc(6, 4, 3),
        ELDER,
        TurnRules::STANDARD
    ));
    assert!(!notepad::can_touch(
        &r.tower,
        loc(6, 1, 2),
        ELDER,
        TurnRules::STANDARD
    ));
    assert_eq!(save(&r), before);
}

#[test]
fn reading_is_not_a_turn_and_its_open_and_close_frames_own_the_keys() {
    use crate::{
        app_state::AppState,
        game::{CurrentFloor, GamePlugin, Player, StatusMessage, save_slot::SaveSlot},
        input::{InputPlugin, TurnIntent},
        render::RenderPlugin,
    };
    use KeyCode::*;
    use bevy::{prelude::*, state::app::StatesPlugin, window::PrimaryWindow};
    let mut r = approach();
    collect(&mut r);
    let (pos, stats) = (r.hero.at, r.stats);
    // A private existing slot is an observable witness for save/load leakage.
    let path =
        std::env::temp_dir().join(format!("tower-notepad-modal-{}.json", std::process::id()));
    std::fs::write(&path, b"untouched").unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin))
        .insert_resource(SaveSlot::at(path.clone()));
    #[cfg(feature = "dev-tools")]
    app.add_plugins(crate::dev_tools::DevToolsPlugin);
    app.update();
    app.insert_resource(r.tower)
        .insert_resource(CurrentFloor(5));
    let world = app.world_mut();
    let hero = world
        .query_filtered::<Entity, With<Player>>()
        .single(world)
        .unwrap();
    world.entity_mut(hero).insert((pos, stats));
    let window = world.spawn((Window::default(), PrimaryWindow)).id();
    let status = world.resource::<StatusMessage>().0.clone();
    let press = |app: &mut App, keys: &[KeyCode]| {
        for &key in keys {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    let text = |app: &mut App| {
        let world = app.world_mut();
        world
            .query::<&Text>()
            .iter(world)
            .find(|t| t.starts_with("NOTEPAD"))
            .map(|t| t.0.clone())
    };
    for close in [KeyN, Escape] {
        app.world_mut()
            .write_message(TurnIntent::Move(crate::game::Direction::Left));
        press(&mut app, &[KeyN, F5, F6, F7, ArrowLeft]);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Notepad
        );
        let expect = text(&mut app).expect("journal visible");
        assert!(expect.contains("No notes yet.") && expect.contains("[N/Esc] Close"));
        for (w, h) in [(320., 240.), (180., 120.)] {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .resolution
                .set(w, h);
            app.world_mut()
                .write_message(TurnIntent::Move(crate::game::Direction::Right));
            press(
                &mut app,
                &[ArrowRight, KeyK, PageDown, KeyF, KeyM, Enter, F9, F6, F7],
            );
            assert_eq!(text(&mut app).as_ref(), Some(&expect));
        }
        app.world_mut()
            .write_message(TurnIntent::Move(crate::game::Direction::Up));
        press(&mut app, &[close, F5, F9, F6, F7, ArrowLeft]);
        assert!(text(&mut app).is_none());
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        assert_eq!(app.world().get::<TilePos>(hero), Some(&pos));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
        assert_eq!(app.world().resource::<StatusMessage>().0, status);
        assert_eq!(std::fs::read(&path).unwrap(), b"untouched");
        #[cfg(feature = "dev-tools")]
        {
            let rules = app.world().resource::<crate::dev_tools::DevTools>().0;
            assert!(!rules.invulnerable && !rules.no_clip);
        }
    }
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::CampaignComplete);
    app.update();
    press(&mut app, &[KeyN]);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 1);
    assert!(text(&mut app).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), b"untouched");
    std::fs::remove_file(path).unwrap();
}
