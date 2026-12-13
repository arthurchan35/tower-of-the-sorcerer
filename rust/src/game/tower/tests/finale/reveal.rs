use super::*;
use crate::{
    app_state::AppState,
    game::{CurrentFloor, GamePlugin, Player, save_slot::SaveSlot},
    input::{InputPlugin, TurnIntent},
    render::{
        RenderPlugin,
        hud::{DialogueLabel, StatusLabel},
        sprite_catalog::SpriteCatalog,
        tiles::{TileSprite, tile_to_world},
    },
};
use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};

#[test]
fn disguise_uses_the_donor_curve_and_neither_poses_nor_saves_advance_the_hold() {
    let mut r = capable();
    r.step(Up);
    // An ordinary alternative speaking position east of the thief, looking left.
    r.step(Right);
    r.step(Up);
    let pos = r.hero;
    let stats = r.stats;
    assert_eq!(pos, loc(50, 6, 6));
    let ActionResult::Dialogue(first) = r.step(Left) else {
        panic!("no thief")
    };
    let next = crate::game::story::confirm(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        first,
        TurnRules::STANDARD,
    )
    .unwrap()
    .next
    .unwrap();
    assert!(r.confirm(next).is_some());
    assert_eq!(r.tower.finale.phase, Some(ending::Phase::BossReady));
    assert_eq!(
        r.tower.floor(50).get(ending::ACTOR.at),
        Some(&Tile::Enemy(r.tower.finale.boss))
    );
    for (ms, alpha) in [
        (0, Some(1.)),
        (125, Some(0.84375)),
        (125, Some(0.5)),
        (125, Some(0.15625)),
        (125, None),
        (499, None),
    ] {
        assert_eq!(r.tower.finale.tick(Duration::from_millis(ms)), None);
        assert_eq!(
            ending::thief_overlay(&r.tower, 50),
            alpha.map(|a| (ending::ACTOR.at, a))
        );
        assert_eq!(ending::thief_overlay(&r.tower, 49), None);
        assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(!ending::may_fight(&r.tower, r.hero));
        let dev = TurnRules {
            invulnerable: true,
            no_clip: true,
        };
        for action in [Left, Down, Right, Up] {
            assert!(matches!(r.step_with(action, dev), ActionResult::Bumped));
        }
        for stale in [
            first,
            next,
            StoryBeat::Finale(ending::REACTION),
            StoryBeat::KnightCharge,
        ] {
            assert!(r.confirm(stale).is_none());
        }
        assert_eq!((r.hero, r.stats), (pos, stats));
    }
    assert_eq!(
        r.tower.finale.tick(Duration::from_millis(1)),
        Some(ending::REACTION)
    );
    assert_eq!(r.tower.finale.tick(Duration::MAX), None);
    assert_eq!(r.tower.finale.modal(), Some(ending::REACTION));
    assert_eq!(ending::thief_overlay(&r.tower, 50), None);
    assert!(!ending::may_fight(&r.tower, r.hero));
}

fn frame(app: &mut App, millis: u64, inputs: &[TurnIntent]) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        millis,
    )));
    for &intent in inputs {
        app.world_mut().write_message(intent);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
}

fn key(app: &mut App, code: KeyCode, down: bool) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    if down {
        keys.press(code);
    } else {
        keys.release(code);
    }
}

fn entity<T: Component>(app: &mut App) -> Entity {
    let w = app.world_mut();
    w.query_filtered::<Entity, With<T>>().single(w).unwrap()
}

fn text(app: &App, id: Entity) -> &str {
    app.world().get::<Text>(id).unwrap()
}

fn visibility(app: &App, id: Entity) -> Visibility {
    *app.world().get::<Visibility>(id).unwrap()
}

fn state(app: &App) -> AppState {
    *app.world().resource::<State<AppState>>().get()
}

fn actor_visuals(app: &mut App) -> (usize, Vec<f32>) {
    let w = app.world_mut();
    let origin = tile_to_world(ending::ACTOR.at);
    let sheet = |key| {
        w.resource::<SpriteCatalog>()
            .make_sprite(key, crate::render::TILE_PX)
            .unwrap()
            .image
    };
    let (thief, devil) = (sheet("late_thief"), sheet("vampire"));
    let mut bosses = 0;
    let mut overlays = vec![];
    for (s, t, tile) in w
        .query::<(&Sprite, &Transform, Option<&TileSprite>)>()
        .iter(w)
    {
        if t.translation == origin && tile.is_some() && s.image == devil {
            bosses += 1;
        } else if t.translation == origin.with_z(0.5) && tile.is_none() {
            assert_eq!(s.image, thief);
            overlays.push(s.color.alpha());
        }
    }
    (bosses, overlays)
}

#[test]
fn first_applied_frame_is_time_zero_and_only_a_fresh_visible_reaction_can_advance() {
    let mut r = capable();
    r.step(Up);
    let path = std::env::temp_dir().join(format!(
        "tower-f50-reveal-{}-{:?}.json",
        std::process::id(),
        std::thread::current().id()
    ));
    let prior = serde_json::to_vec(&save(&r)).unwrap();
    std::fs::write(&path, &prior).unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin))
        .insert_resource(SaveSlot::at(path.clone()));
    frame(&mut app, 16, &[]);
    key(&mut app, KeyCode::F9, true);
    frame(&mut app, 16, &[]);
    let hero = entity::<Player>(&mut app);
    let label = entity::<DialogueLabel>(&mut app);
    let prompt = entity::<StatusLabel>(&mut app);
    frame(&mut app, 16, &[TurnIntent::Move(Up)]);
    frame(&mut app, 16, &[]);
    frame(&mut app, 16, &[TurnIntent::Confirm]);
    frame(&mut app, 16, &[]);
    assert!(text(&app, label).contains("The reason is"));
    let batch = [
        TurnIntent::Confirm,
        TurnIntent::Move(Up),
        TurnIntent::NewGame,
    ];
    frame(&mut app, 2000, &batch);
    // The old line still owns the screen on its own confirmation update.
    assert_eq!(actor_visuals(&mut app), (0, vec![]));
    frame(&mut app, 2000, &batch);
    assert_eq!(state(&app), AppState::FinaleReveal);
    assert_eq!(visibility(&app, label), Visibility::Hidden);
    assert_eq!(actor_visuals(&mut app), (1, vec![1.]));
    key(&mut app, KeyCode::Enter, true);
    key(&mut app, KeyCode::F5, true);
    frame(&mut app, 250, &batch);
    assert_eq!(actor_visuals(&mut app), (1, vec![0.5]));
    assert_eq!(visibility(&app, prompt), Visibility::Hidden);
    assert_eq!(text(&app, prompt), "Press Enter to continue.");
    key(&mut app, KeyCode::F9, false);
    key(&mut app, KeyCode::F9, true);
    frame(&mut app, 250, &batch);
    assert_eq!(actor_visuals(&mut app), (1, vec![]));
    assert_eq!(visibility(&app, prompt), Visibility::Hidden);
    assert_eq!(text(&app, prompt), "Press Enter to continue.");
    frame(&mut app, 499, &batch);
    assert_eq!(visibility(&app, label), Visibility::Hidden);
    // Real time, independent of virtual-time clamping; only one new cue even
    // after a very long frame. No queued confirm on the next applied frame.
    frame(&mut app, 1500, &batch);
    frame(&mut app, 16, &batch);
    assert_eq!(actor_visuals(&mut app), (1, vec![]));
    assert!(text(&app, label).contains("You're the Demon King?"));
    assert_eq!(visibility(&app, label), Visibility::Visible);
    // Only the spoken footer owns the prompt; the old status must not show through.
    assert_eq!(visibility(&app, prompt), Visibility::Hidden);
    assert_eq!(*app.world().get::<TilePos>(hero).unwrap(), ending::ENTRY.at);
    assert_eq!(*app.world().get::<PlayerStats>(hero).unwrap(), r.stats);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 50);
    assert_eq!(std::fs::read(&path).unwrap(), prior);
    frame(&mut app, 500, &[]);
    assert_eq!(
        state(&app),
        AppState::Dialogue(StoryBeat::Finale(ending::REACTION))
    );
    key(&mut app, KeyCode::Enter, false);
    frame(&mut app, 16, &[]);
    key(&mut app, KeyCode::Enter, true);
    frame(&mut app, 16, &[]);
    frame(&mut app, 16, &[]);
    assert!(text(&app, label).contains("I cannot die."));
    std::fs::remove_file(path).unwrap();
}
