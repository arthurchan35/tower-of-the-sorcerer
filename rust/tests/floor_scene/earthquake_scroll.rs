//! Bound keys, a genuine old slot, and per-tile reconciliation in the real Bevy schedule.
use super::*;
use tower_of_the_sorcerer::game::{PlayerStats, Tile, save_slot::SaveSlot};

#[test]
fn from_a_real_merchant_sale_e_removes_only_the_f37_wall_sprites() {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, F9, KeyE};
    let mut app = game();
    let slot = manual::Slot::new("earthquake-scene");
    std::fs::write(&slot.0, include_bytes!("../fixtures/f47-scroll-v22.json")).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let press = |app: &mut App, key| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    for key in [F9, ArrowLeft, ArrowDown, Escape, ArrowDown, Enter] {
        press(&mut app, key);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 21);
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Earthquake [E]")
    );
    press(&mut app, KeyE);
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Earthquake [E]")
    );
    for token in "L3 D L R U R6 D5 R3 D2 L3 D3 R3 U9 L9 U9 R2 D3 R3 D6 U9 D9 R5 U4 R U2 L U4 R L9"
        .split_whitespace()
    {
        let (direction, n) = token.split_at(1);
        let key = match direction {
            "L" => ArrowLeft,
            "R" => ArrowRight,
            "U" => ArrowUp,
            "D" => ArrowDown,
            _ => unreachable!(),
        };
        for _ in 0..n.parse().unwrap_or(1) {
            press(&mut app, key);
        }
    }
    assert_eq!(app.world().resource::<CurrentFloor>().0, 37);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 10].into()));
    let before = tile_entities(app.world_mut());
    let walls: std::collections::HashSet<_> = app
        .world()
        .resource::<Tower>()
        .floor(37)
        .iter()
        .filter_map(|(s, t)| (*t == Tile::Wall).then_some(s))
        .collect();
    assert_eq!(walls.len(), 45);
    press(&mut app, KeyE);
    let after = tile_entities(app.world_mut());
    assert_eq!(before.len() - after.len(), 45);
    assert!(before.iter().all(|(site, id)| if walls.contains(site) {
        !after.contains_key(site)
    } else {
        after.get(site) == Some(id)
    }));
    assert!(
        !app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Earthquake")
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 10].into()));
    press(&mut app, KeyE);
    assert_eq!(tile_entities(app.world_mut()), after);
}
