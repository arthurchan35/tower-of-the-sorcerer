use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage},
};

#[test]
fn a_guard_pulse_is_one_turn_not_one_per_animation_frame_and_can_end_the_run() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(41));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 8),
        PlayerStats {
            health: 3,
            ..Default::default()
        },
    ));
    app.update();
    let send = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    send(&mut app, Direction::Down);
    assert!(app.world().resource::<StatusMessage>().0.contains("-2 HP"));
    for _ in 0..32 {
        app.update();
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 1);
    send(&mut app, Direction::Up);
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Down));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Down));
    app.update();
    app.update();
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 0);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 7)));
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::GameOver
    );
}
