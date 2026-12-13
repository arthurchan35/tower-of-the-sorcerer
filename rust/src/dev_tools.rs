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
                    .run_if(crate::render::hud::InventoryView::allows_tools)
                    .run_if(not(crate::game::handbook::modal))
                    .run_if(not(crate::game::melee::active))
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(Update, sync_badge.after(GameTurn));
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
        TextLayout::no_wrap(),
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

fn sync_badge(
    tools: Res<DevTools>,
    frame: Option<Res<crate::render::board_view::Frame>>,
    mut label: Query<(&mut Text, &mut TextFont, &mut Node), With<DevBadge>>,
) {
    if !tools.is_changed() && !frame.as_ref().is_some_and(|f| f.is_changed()) {
        return;
    }
    let Ok((mut text, mut font, mut node)) = label.single_mut() else {
        return;
    };
    let state = |enabled| if enabled { "ON" } else { "OFF" };
    let (inv, clip) = (state(tools.0.invulnerable), state(tools.0.no_clip));
    let tiny = frame.as_ref().is_some_and(|f| f.panes[0].height() < 30.);
    if let Some(f) = frame {
        node.left = px(f.footer.min.x);
        node.top = px(f.footer.max.y);
        node.bottom = Val::Auto;
        node.width = px(f.footer.width());
        // The longest toggle state must still end before the rail, even at its width threshold.
        let (cap, longest) = if tiny {
            (9.0_f32, "F6 Invul:OFF   F7 No-clip:OFF")
        } else {
            (12., "DEV  F6 Invulnerability: OFF   F7 No-clip: OFF")
        };
        font.font_size =
            FontSize::Px(cap.min((f.footer.width() - 2.) / (longest.len() as f32 * 0.62)));
    }
    **text = if tiny {
        format!("F6 Invul:{inv}   F7 No-clip:{clip}")
    } else {
        format!("DEV  F6 Invulnerability: {inv}   F7 No-clip: {clip}")
    };
}
