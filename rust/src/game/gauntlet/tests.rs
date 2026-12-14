//! The clock is deliberately slow. One update may present one blow, not a queued charge.
use super::*;
use crate::{
    app_state::AppState,
    game::{
        ChargeClock, CurrentFloor, GamePlugin, Player, TileChanged, melee::Playback,
        sound::TurnSound,
    },
    input::{InputPlugin, TurnIntent},
    render::{
        MeleePresentationPlugin, RenderPlugin,
        tiles::{TileSprite, tile_to_world},
    },
};
use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

fn run(skip: bool) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            400,
        )))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((
            GamePlugin,
            InputPlugin,
            RenderPlugin,
            MeleePresentationPlugin,
        ));
    app.update();
    app.insert_resource(CurrentFloor(40));
    let w = app.world_mut();
    let hero = w
        .query_filtered::<Entity, With<Player>>()
        .single(w)
        .unwrap();
    w.entity_mut(hero).insert((
        TilePos::new(5, 2),
        PlayerStats {
            health: 2626,
            attack: 136,
            defense: 181,
            gold: 1499,
            red_keys: 1,
            ..default()
        },
    ));
    let advance = |app: &mut App, edge: TurnIntent| {
        app.world_mut().write_message(edge);
        app.update();
    };
    advance(&mut app, TurnIntent::Move(crate::game::Direction::Up)); // the paid door
    advance(&mut app, TurnIntent::Move(crate::game::Direction::Up)); // the plate
    app.update();
    let w = app.world_mut();
    let actors: Vec<_> = ROSTER
        .iter()
        .map(|(s, _)| {
            w.query_filtered::<(Entity, &TilePos), With<TileSprite>>()
                .iter(w)
                .find(|(_, p)| **p == s.at)
                .unwrap()
                .0
        })
        .collect();
    let mut sounds = w.resource::<Messages<TurnSound>>().get_cursor_current();
    let mut tiles = w.resource::<Messages<TileChanged>>().get_cursor_current();
    let mut h = 2626;
    let mut n = 0;
    let cues = [
        Cue::Ghosts,
        Cue::Warriors,
        Cue::Swordsmen,
        Cue::Knights,
        Cue::Captain,
        Cue::Victory,
    ];
    for (i, &actor) in actors.iter().enumerate() {
        let wave = i / 3;
        if i % 3 == 0 {
            assert_eq!(
                **app.world().resource::<State<AppState>>(),
                AppState::Dialogue(StoryBeat::Gauntlet(cues[wave]))
            );
            advance(&mut app, TurnIntent::Confirm);
        }
        for _ in 0..15 {
            if app.world().resource::<Playback>().0.is_some() {
                break;
            }
            // Even Enter during charge is not a pending skip or wave launch.
            advance(&mut app, TurnIntent::Confirm);
        }
        let (mut f, blows): (i32, &[i32]) = match wave {
            0 => (220, &[106, 0, 106, 0, 8]),
            1 => (210, &[71, 19, 71, 19, 68]),
            2 => (100, &[86, 499, 14]),
            3 => (160, &[31, 49, 31, 49, 31, 49, 31, 49, 31, 49, 5]),
            _ => (120, &[86, 0, 34]),
        };
        let skip_here = skip && (i == 0 || i == 12);
        let steps = if skip_here { 0 } else { blows.len() };
        assert!(
            app.world()
                .resource::<Playback>()
                .0
                .as_ref()
                .unwrap()
                .ready()
        );
        assert_eq!(sounds.read(app.world().resource()).count(), 0);
        let frames = std::iter::once(None).chain(blows[..steps].iter().copied().map(Some));
        for (beat, damage) in frames.enumerate() {
            if let Some(damage) = damage {
                app.update();
                let w = app.world();
                assert_eq!(
                    sounds.read(w.resource()).copied().collect::<Vec<_>>(),
                    [TurnSound::PresentedStrike]
                );
                let strike = w
                    .resource::<Playback>()
                    .0
                    .as_ref()
                    .unwrap()
                    .strike()
                    .unwrap();
                assert_eq!(
                    (strike.hero_attacks, strike.damage),
                    (beat % 2 == 1, damage)
                );
                if strike.hero_attacks {
                    f -= strike.damage
                } else {
                    h -= strike.damage
                }
                n += 1;
            }
            let w = app.world();
            let battle = w.resource::<Playback>().0.as_ref().unwrap();
            assert_eq!((battle.enemy, battle.landing), (ROSTER[i].0, PLATE.at));
            assert_eq!(battle.displayed_hp(), (h, f));
            assert_eq!(
                w.get::<Transform>(actor).unwrap().translation,
                tile_to_world(PLATE.at).with_z(2.)
            );
            assert_eq!(w.get::<TilePos>(hero), Some(&PLATE.at));
            assert_eq!(
                w.get::<Visibility>(hero) == Some(&Visibility::Inherited),
                beat % 2 == 1
            );
            assert_eq!(
                w.get::<Visibility>(actor) == Some(&Visibility::Inherited),
                beat % 2 == 0
            );
            assert!(
                w.resource::<Tower>()
                    .floor(40)
                    .get(ROSTER[i].0.at)
                    .is_none()
            );
            assert_eq!(w.resource::<ChargeClock>().0, 0.);
            for (j, &next) in actors.iter().enumerate().skip(i + 1) {
                assert_eq!(
                    w.get::<Transform>(next).unwrap().translation,
                    tile_to_world(ROSTER[j].0.at)
                );
            }
            assert_eq!(tiles.read(w.resource()).count(), 0);
        }
        if skip_here {
            advance(&mut app, TurnIntent::Confirm);
        } else {
            app.update();
        }
        let w = app.world();
        assert!(w.resource::<Playback>().0.is_none());
        assert_eq!(w.resource::<ChargeClock>().0, 0.);
        assert_eq!(
            tiles.read(w.resource()).map(|t| t.0).collect::<Vec<_>>(),
            [ROSTER[i].0]
        );
        assert_eq!(sounds.read(w.resource()).count(), 0);
        assert!(w.get_entity(actor).is_err());
        if i % 3 == 2 || i == 12 {
            // Already consumed terminal Enter and a duplicate at the first applied cue
            // must not launch the next wave (or Captain's retreat).
            advance(&mut app, TurnIntent::Confirm);
            assert_eq!(
                **app.world().resource::<State<AppState>>(),
                AppState::Dialogue(StoryBeat::Gauntlet(cues[wave + 1]))
            );
        }
    }
    assert_eq!(n, if skip { 67 } else { 75 });
    assert_eq!(h, 280);
    let w = app.world();
    assert_eq!(w.get::<PlayerStats>(hero).unwrap().gold, 2199);
    assert!(
        ROSTER
            .iter()
            .all(|(s, _)| w.resource::<Tower>().floor(40).get(s.at).is_none())
    );
    advance(&mut app, TurnIntent::Confirm);
    assert_eq!(
        app.world().resource::<Tower>().gauntlet,
        Some(Active::Retreating)
    );
    assert!(!complete(app.world().resource()));
}
#[test]
fn all_thirteen_roster_actors_share_the_plate_and_emit_exactly_seventy_five_strikes() {
    run(false);
}
#[test]
fn skipping_a_contact_or_the_final_duel_does_not_launch_a_wave_or_the_retreat() {
    run(true);
}
