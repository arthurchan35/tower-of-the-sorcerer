use bevy::prelude::*;

use crate::{
    app_state::AppState,
    game::{Direction, save_slot::CheckpointInput},
};

#[derive(Clone, Copy, Debug, Message)]
pub enum TurnIntent {
    Move(Direction),
    UseMirror,
    UseEarthquake,
    UseUpFlyer,
    UsePickaxe,
    UseFreezeCharm,
    UseBomb,
    DrinkHolyWater,
    Confirm,
    Decline,
    NewGame,
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<TurnIntent>()
            .add_systems(Update, keyboard_input.before(CheckpointInput));
    }
}

fn keyboard_input(
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut writer: MessageWriter<TurnIntent>,
) {
    match state.get() {
        AppState::Dialogue(beat) => {
            if beat.is_offer() && keys.just_pressed(KeyCode::Escape) {
                writer.write(TurnIntent::Decline);
            } else if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
                writer.write(TurnIntent::Confirm);
            }
            return;
        }
        AppState::CampaignComplete => {
            if keys.just_pressed(KeyCode::KeyN) {
                writer.write(TurnIntent::NewGame);
            }
            return;
        }
        AppState::GauntletCharge | AppState::GameOver => return,
        AppState::Playing => {}
    }
    if keys.just_pressed(KeyCode::KeyM) {
        writer.write(TurnIntent::UseMirror);
        return;
    }
    if keys.just_pressed(KeyCode::KeyU) {
        writer.write(TurnIntent::UseUpFlyer);
        return;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        writer.write(TurnIntent::UseEarthquake);
        return;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        writer.write(TurnIntent::UseFreezeCharm);
        return;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        writer.write(TurnIntent::DrinkHolyWater);
        return;
    }
    if keys.just_pressed(KeyCode::KeyP) {
        writer.write(TurnIntent::UsePickaxe);
        return;
    }
    if keys.just_pressed(KeyCode::KeyB) {
        writer.write(TurnIntent::UseBomb);
        return;
    }
    let dir = if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
        Direction::Up
    } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
        Direction::Down
    } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        Direction::Left
    } else if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        Direction::Right
    } else {
        return;
    };
    writer.write(TurnIntent::Move(dir));
}
