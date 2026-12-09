// Headless presentation test: actual Bevy schedules and entities, no GPU/window required.
use std::{collections::HashMap, time::Duration};

use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin};
use tower_of_the_sorcerer::{
    game::{CurrentFloor, Direction, GamePlugin, Player, TilePos, Tower},
    input::{InputPlugin, MoveIntent},
    render::{
        RenderPlugin,
        animation::{SpriteAnimation, TileTransition},
        hud::{StatsLabel, StatusLabel},
        tiles::{TileSprite, tile_to_world},
    },
};

fn tile_entities(world: &mut World) -> HashMap<TilePos, Entity> {
    let mut by_pos = HashMap::new();
    for (id, &pos) in world
        .query_filtered::<(Entity, &TilePos), With<TileSprite>>()
        .iter(world)
    {
        assert!(
            by_pos.insert(pos, id).is_none(),
            "duplicate tile sprite at {pos:?}"
        );
    }
    by_pos
}

fn singleton<F: bevy::ecs::query::QueryFilter>(world: &mut World) -> Entity {
    world.query_filtered::<Entity, F>().single(world).unwrap()
}

#[test]
fn floor_change_replaces_only_tiles_snaps_an_in_flight_walk_and_discards_queued_input() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(16),
        ))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin));
    app.update();
    let fixed = |world: &mut World| {
        [
            singleton::<With<Player>>(world),
            singleton::<With<Camera2d>>(world),
            singleton::<(With<Sprite>, Without<Player>, Without<TileSprite>)>(world),
            singleton::<With<StatsLabel>>(world),
            singleton::<With<StatusLabel>>(world),
        ]
    };
    let scene = fixed(app.world_mut());
    let hero = scene[0];
    let first_tiles = tile_entities(app.world_mut());
    app.world_mut().write_message(MoveIntent(Direction::Up));
    app.update();
    app.world_mut().write_message(MoveIntent(Direction::Left));
    app.update();
    let after_key = tile_entities(app.world_mut());
    assert!(!after_key.contains_key(&TilePos::new(4, 1)));
    assert_eq!(after_key.len() + 1, first_tiles.len());
    assert!(
        after_key
            .iter()
            .all(|(pos, id)| Some(id) == first_tiles.get(pos))
    );

    // Put the hero just before the stair and start a slide in the old scene.
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 10));
    app.update();
    assert!(app.world().get::<TileTransition>(hero).is_some());
    app.world_mut().write_message(MoveIntent(Direction::Left));
    app.world_mut().write_message(MoveIntent(Direction::Down));
    app.update();

    for (floor, landing) in [(2, TilePos::new(0, 9)), (1, TilePos::new(1, 10))] {
        assert_eq!(app.world().resource::<CurrentFloor>().0, floor);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
        assert_eq!(
            app.world().get::<Transform>(hero).unwrap().translation,
            tile_to_world(landing).with_z(1.0)
        );
        assert!(app.world().get::<TileTransition>(hero).is_none());
        assert!(app.world().get::<SpriteAnimation>(hero).is_none());
        assert_eq!(fixed(app.world_mut()), scene);
        let tiles = tile_entities(app.world_mut());
        let map = app.world().resource::<Tower>().floor(floor);
        assert_eq!(tiles.len(), map.iter().count());
        assert!(map.iter().all(|(at, _)| tiles.contains_key(&at)));
        assert!(
            tiles
                .values()
                .all(|id| !first_tiles.values().any(|old| old == id))
        );
        app.update();
        assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
        if floor == 2 {
            app.world_mut().write_message(MoveIntent(Direction::Up));
            app.update();
        }
    }
}
