use bevy::prelude::*;

use tower_of_the_sorcerer::{game::GamePlugin, input::InputPlugin, render::RenderPlugin};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Tower of the Sorcerer".into(),
                        resolution: (800u32, 800u32).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin))
        .run();
}
