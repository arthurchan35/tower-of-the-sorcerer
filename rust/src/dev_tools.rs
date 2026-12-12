//! Optional local playtesting controls. Never serialized into game state.
use bevy::prelude::*;

use crate::{
    app_state::AppState,
    game::{CurrentFloor, GameTurn, Player, StatusMessage, Tile, TilePos, Tower, TurnRules},
};

#[derive(Default, Resource)]
pub(crate) struct DevTools(pub(crate) TurnRules);

#[derive(Component)]
struct DevBadge;

pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DevTools>()
            .add_systems(Startup, spawn_badge)
            .add_systems(
                Update,
                toggle_tools
                    .after(crate::game::handbook::ReadingControls)
                    .before(crate::game::save_slot::CheckpointInput)
                    .run_if(not(crate::game::handbook::modal))
                    .run_if(not(crate::game::melee::active))
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(
                Update,
                sync_badge
                    .after(GameTurn)
                    .run_if(resource_changed::<DevTools>),
            );
    }
}

fn toggle_tools(
    keys: Res<ButtonInput<KeyCode>>,
    mut tools: ResMut<DevTools>,
    tower: Res<Tower>,
    current: Res<CurrentFloor>,
    player: Query<&TilePos, With<Player>>,
    mut status: ResMut<StatusMessage>,
) {
    if keys.just_pressed(KeyCode::F6) {
        tools.0.invulnerable = !tools.0.invulnerable;
    }
    if keys.just_pressed(KeyCode::F7) {
        let Ok(&at) = player.single() else { return };
        if tools.0.no_clip
            && tower
                .floor(current.0)
                .get(at)
                .is_some_and(Tile::can_phase_through)
        {
            status.0 = "Step onto open ground first.".into();
        } else {
            tools.0.no_clip = !tools.0.no_clip;
        }
    }
}

fn spawn_badge(mut commands: Commands) {
    commands.spawn((
        DevBadge,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.87, 0.38)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(8.0),
            bottom: Val::Px(8.0),
            ..default()
        },
    ));
}

fn sync_badge(tools: Res<DevTools>, mut label: Query<&mut Text, With<DevBadge>>) {
    let Ok(mut text) = label.single_mut() else {
        return;
    };
    let state = |enabled: bool| if enabled { "ON" } else { "OFF" };
    **text = format!(
        "DEV  F6 Invulnerability: {}   F7 No-clip: {}",
        state(tools.0.invulnerable),
        state(tools.0.no_clip)
    );
}
