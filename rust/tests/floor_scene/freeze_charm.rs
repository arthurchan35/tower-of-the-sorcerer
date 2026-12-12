use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, Tile, Weapon, story::StoryBeat},
    render::{TILE_PX, sprite_catalog::SpriteCatalog},
};

fn keys(app: &mut App, codes: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    for &k in codes {
        input.press(k);
    }
    app.update();
}

/// Check the entire rendered material set, including the absence of stale tiles after a thaw.
fn assert_lava_art(app: &mut App, count: usize) {
    use std::{collections::HashSet, path::Path};

    let tiles = tile_entities(app.world_mut());
    let w = app.world();
    let source = w
        .resource::<SpriteCatalog>()
        .make_sprite("lava", TILE_PX)
        .unwrap();
    assert_eq!(
        source.image.path().unwrap().path(),
        Path::new("sprites/Lava-Terrain.png")
    );
    let floor = w.resource::<CurrentFloor>().0;
    let expected: HashSet<_> = w
        .resource::<Tower>()
        .floor(floor)
        .iter()
        .filter_map(|(at, tile)| (*tile == Tile::Lava).then_some(at))
        .collect();
    assert_eq!(expected.len(), count);
    let mut drawn = HashSet::new();
    for (at, entity) in tiles {
        let sprite = w.get::<Sprite>(entity).unwrap();
        if sprite.image != source.image {
            continue;
        }
        assert_eq!(sprite.texture_atlas, source.texture_atlas);
        assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, 0);
        assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE_PX)));
        assert_eq!(
            w.get::<Transform>(entity).unwrap().translation,
            tile_to_world(at)
        );
        assert!(w.get::<SpriteAnimation>(entity).is_none());
        drawn.insert(at);
    }
    assert_eq!(drawn, expected);
}

#[test]
fn only_the_lake_and_moat_receive_the_static_lava_material() {
    let mut app = game();
    for (floor, count) in [(13, 80), (26, 19), (50, 0)] {
        // Starscape is not lava.
        app.insert_resource(CurrentFloor(floor));
        app.update();
        assert_lava_art(&mut app, count);
    }
}

#[test]
fn freeze_uses_one_playing_intent_and_reconciles_only_its_own_tiles() {
    use KeyCode::{ArrowUp, KeyF};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    // Stage the two encounters, not a fictitious inventory bit: bump the
    // ordinary Dragon, then step onto the separately exposed center charm.
    app.insert_resource(CurrentFloor(35));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 3),
        PlayerStats {
            attack: 400,
            defense: 600,
            yellow_keys: 1,
            ..default()
        },
    ));
    keys(&mut app, &[ArrowUp]);
    keys(&mut app, &[ArrowUp]);
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Freeze Charm [F]")
    );

    app.insert_resource(CurrentFloor(13));
    app.world_mut().entity_mut(hero).insert(TilePos::new(5, 0));
    keys(&mut app, &[ArrowUp]);
    let before = tile_entities(app.world_mut());
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    let set_state = |app: &mut App, state| {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        keys(app, &[]);
    };
    set_state(&mut app, AppState::Dialogue(StoryBeat::HolyWaterGift));
    app.world_mut().write_message(TurnIntent::UseFreezeCharm);
    keys(&mut app, &[KeyF, ArrowUp]);
    assert_eq!(tile_entities(app.world_mut()), before);
    set_state(&mut app, AppState::Playing);
    keys(&mut app, &[KeyF, ArrowUp]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 1)));
    assert_lava_art(&mut app, 79);
    let after = tile_entities(app.world_mut());
    assert_eq!(before.len() - after.len(), 1);
    assert!(!after.contains_key(&[5, 2].into()));
    assert!(after.iter().all(|(p, id)| before.get(p) == Some(id)));
    keys(&mut app, &[ArrowUp]);
    keys(&mut app, &[KeyF]);
    assert_lava_art(&mut app, 76);
    let second = tile_entities(app.world_mut());
    assert_eq!(after.len() - second.len(), 3);
    for at in [[4, 2], [5, 3], [6, 2]] {
        assert!(!second.contains_key(&at.into()));
    }
    assert!(second.iter().all(|(p, id)| after.get(p) == Some(id)));
    for key in [ArrowUp, KeyF, ArrowUp, KeyF, ArrowUp] {
        keys(&mut app, &[key]);
    }
    let at_sword = tile_entities(app.world_mut());
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    assert!(at_sword.contains_key(&[5, 6].into()));
    keys(&mut app, &[ArrowUp]);
    assert!(!tile_entities(app.world_mut()).contains_key(&[5, 6].into()));
    assert_eq!(
        app.world().get::<PlayerStats>(hero),
        Some(&PlayerStats {
            attack: stats.attack + 100,
            weapon: Some(Weapon::SacredSword),
            ..stats
        })
    );
    let label = app.world().get::<Text>(gear).unwrap();
    assert!(label.contains("Sacred Sword") && label.contains("Freeze Charm [F]"));
}
