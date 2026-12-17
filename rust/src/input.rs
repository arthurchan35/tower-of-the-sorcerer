use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    app_state::AppState,
    game::{
        Direction, Stair,
        handbook::{BookInput, ReadingControls},
        story::StoryBeat,
    },
};

#[derive(Clone, Copy, Debug, Message)]
pub enum TurnIntent {
    Move(Direction),
    UseScepter(Stair),
    UseMirror,
    UseMasterKey,
    UseEarthquake,
    UseUpFlyer,
    UseDownFlyer,
    UsePickaxe,
    UseFreezeCharm,
    UseBomb,
    DrinkHolyWater,
    OpenPractice,
    AdjustPractice(Direction),
    Confirm,
    Decline,
    NewGame,
}

/// Collapse even prequeued intents to one decision: Escape wins, and opting in
/// or adjusting can never also pay. Every state change consumes the old batch.
pub(crate) fn water_choice(
    inputs: impl Iterator<Item = TurnIntent>,
    quoted: bool,
    first_frame: bool,
) -> Option<TurnIntent> {
    use TurnIntent::*;
    let mut select = false;
    let mut adjust = None;
    let mut ambiguous = false;
    let mut pay = false;
    for i in inputs {
        match i {
            Decline => return Some(Decline),
            OpenPractice => select = true,
            AdjustPractice(d) if quoted => {
                ambiguous |= adjust.is_some();
                adjust = Some(d);
            }
            Confirm => pay = true,
            _ => {}
        }
    }
    if quoted && first_frame || ambiguous {
        None
    } else if select {
        (!quoted && !first_frame).then_some(OpenPractice)
    } else if let Some(d) = adjust {
        Some(AdjustPractice(d))
    } else {
        pay.then_some(Confirm)
    }
}

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<TurnIntent>()
            .add_message::<BookInput>()
            .add_systems(Update, keyboard_input.before(ReadingControls));
    }
}

#[derive(SystemParam)]
struct HudInput<'w, 's> {
    cards: Query<'w, 's, &'static Visibility, With<crate::render::hud::DialogueLabel>>,
    next: Res<'w, NextState<AppState>>,
    frame: Option<Res<'w, crate::render::board_view::Frame>>,
    inventory: Option<ResMut<'w, crate::render::hud::InventoryView>>,
}

fn keyboard_input(
    state: Res<State<AppState>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    melee: Option<Res<crate::game::melee::Playback>>,
    mut hud: HudInput,
    mut writer: MessageWriter<TurnIntent>,
    mut book: MessageWriter<BookInput>,
) {
    let fighting = crate::game::melee::active(melee);
    if let Some(view) = hud.inventory.as_mut() {
        let compact = hud.frame.as_ref().is_some_and(|f| f.compact);
        let stable = *state.get() == AppState::Playing
            && matches!(*hud.next, NextState::Unchanged)
            && !fighting
            && !hud.cards.iter().any(|v| *v == Visibility::Visible)
            && window.single().is_ok_and(|w| w.focused);
        if crate::render::hud::InventoryView::handle(view, compact, stable, &keys) {
            return;
        }
    }
    if fighting {
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
            writer.write(TurnIntent::Confirm);
        }
        return;
    }
    match state.get() {
        AppState::Dialogue(beat) => {
            if (beat.is_offer() || matches!(beat, StoryBeat::Handbook(_)))
                && keys.just_pressed(KeyCode::Escape)
            {
                writer.write(TurnIntent::Decline);
            } else if *beat == StoryBeat::WaterJarOffer && keys.just_pressed(KeyCode::KeyT) {
                if window.single().is_ok_and(|w| w.focused) {
                    writer.write(TurnIntent::OpenPractice);
                }
            } else if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
                writer.write(TurnIntent::Confirm);
            }
            return;
        }
        AppState::WaterPractice(_) => {
            if !window.single().is_ok_and(|w| w.focused) {
                return;
            }
            if keys.just_pressed(KeyCode::Escape) {
                writer.write(TurnIntent::Decline);
            } else {
                let mut adjustments = [
                    (KeyCode::ArrowLeft, Direction::Left),
                    (KeyCode::ArrowRight, Direction::Right),
                    (KeyCode::ArrowDown, Direction::Down),
                    (KeyCode::ArrowUp, Direction::Up),
                ]
                .into_iter()
                .filter(|(k, _)| keys.just_pressed(*k));
                if let Some((_, d)) = adjustments.next() {
                    if adjustments.next().is_none() {
                        writer.write(TurnIntent::AdjustPractice(d));
                    }
                } else if keys.just_pressed(KeyCode::Enter)
                    || keys.just_pressed(KeyCode::NumpadEnter)
                {
                    writer.write(TurnIntent::Confirm);
                }
            }
            return;
        }
        AppState::CampaignComplete => {
            if keys.just_pressed(KeyCode::KeyN) {
                writer.write(TurnIntent::NewGame);
            }
            return;
        }
        AppState::Notepad | AppState::Handbook => {
            let toggle = if *state.get() == AppState::Notepad {
                KeyCode::KeyN
            } else {
                KeyCode::KeyK
            };
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(toggle) {
                book.write(BookInput::Close);
            } else {
                let up = keys.just_pressed(KeyCode::ArrowUp);
                let down = keys.just_pressed(KeyCode::ArrowDown);
                if up != down {
                    book.write(if up {
                        BookInput::Previous
                    } else {
                        BookInput::Next
                    });
                }
            }
            return;
        }
        AppState::GauntletCharge
        | AppState::AmbushMotion
        | AppState::TunnelMotion
        | AppState::KnightMotion
        | AppState::FinaleReveal
        | AppState::FarewellMotion
        | AppState::ThiefTravel
        | AppState::VampireFormation
        | AppState::GameOver => return,
        AppState::Playing => {}
    }
    if keys.just_pressed(KeyCode::KeyK) {
        book.write(BookInput::OpenHandbook);
        return;
    }
    if keys.just_pressed(KeyCode::KeyN) {
        book.write(BookInput::OpenNotepad);
        return;
    }
    let up = keys.just_pressed(KeyCode::PageUp);
    let down = keys.just_pressed(KeyCode::PageDown);
    if up || down {
        if up != down && window.single().is_ok_and(|w| w.focused) {
            writer.write(TurnIntent::UseScepter(if up {
                Stair::Up
            } else {
                Stair::Down
            }));
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyY) {
        writer.write(TurnIntent::UseMasterKey);
        return;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        writer.write(TurnIntent::UseMirror);
        return;
    }
    if keys.just_pressed(KeyCode::KeyJ) {
        writer.write(TurnIntent::UseDownFlyer);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::story::StoryBeat;
    use bevy::{state::app::StatesPlugin, window::PrimaryWindow};

    #[test]
    fn page_is_one_focused_playing_intent_not_a_direction_or_dialogue_confirm() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_state(AppState::Playing)
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(InputPlugin);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let event = |app: &mut App, keys: &[KeyCode]| {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            for &k in keys {
                input.press(k);
            }
            app.update();
            app.world_mut()
                .resource_mut::<Messages<TurnIntent>>()
                .drain()
                .collect::<Vec<_>>()
        };
        use KeyCode::{ArrowUp, PageDown, PageUp};
        assert!(matches!(
            &event(&mut app, &[PageUp, ArrowUp])[..],
            [TurnIntent::UseScepter(Stair::Up)]
        ));
        assert!(matches!(
            &event(&mut app, &[PageDown])[..],
            [TurnIntent::UseScepter(Stair::Down)]
        ));
        assert!(event(&mut app, &[PageUp, PageDown]).is_empty());
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        assert!(event(&mut app, &[PageUp]).is_empty());
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        for other in [
            StoryBeat::ClayJarOffer,
            StoryBeat::FireJarOffer,
            StoryBeat::GoldenJarOffer,
            StoryBeat::MysteriousTrade,
        ] {
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Dialogue(other));
            assert!(event(&mut app, &[KeyCode::KeyT]).is_empty());
            assert!(matches!(
                &event(&mut app, &[KeyCode::KeyT, KeyCode::Enter])[..],
                [TurnIntent::Confirm]
            ));
        }
        for state in [
            AppState::Dialogue(StoryBeat::Ambush),
            AppState::GameOver,
            AppState::GauntletCharge,
            AppState::FarewellMotion,
            AppState::CampaignComplete,
        ] {
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(state);
            assert!(event(&mut app, &[PageDown]).is_empty());
        }
    }
}
