use bevy::prelude::*;

use tower_of_the_sorcerer::{
    audio::TurnAudioPlugin,
    game::GamePlugin,
    input::InputPlugin,
    render::{MeleePresentationPlugin, RenderPlugin},
};

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Tower of the Sorcerer".into(),
                    // Make room for the HUD around the full-size 11×11 board.
                    resolution: (960u32, 880u32).into(),
                    ..default()
                }),
                ..default()
            }),
    )
    .add_plugins((
        GamePlugin,
        InputPlugin,
        RenderPlugin,
        MeleePresentationPlugin,
        TurnAudioPlugin,
    ));
    #[cfg(feature = "dev-tools")]
    app.add_plugins(tower_of_the_sorcerer::dev_tools::DevToolsPlugin);
    app.run();
}
