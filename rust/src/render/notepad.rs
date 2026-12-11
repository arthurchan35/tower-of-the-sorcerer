//! The read-only page displays the two original clues in discovery order.
use crate::{
    app_state::AppState,
    game::{Tower, story::StoryBeat},
};
use bevy::{prelude::*, ui::UiScale, window::PrimaryWindow};

pub(super) fn is_elder(state: &AppState) -> bool {
    matches!(state, AppState::Dialogue(StoryBeat::NotepadClue(_)))
}

#[derive(Component)]
pub(super) struct Page;

pub(super) fn open(mut commands: Commands, tower: Res<Tower>, state: Res<State<AppState>>) {
    // The elder's one-time line must also fit for a player who never found the pad.
    let text = match state.get() {
        AppState::Notepad => {
            let entries = tower.notepad_entries().collect::<Vec<_>>().join("\n\n");
            let body = if entries.is_empty() {
                "No notes yet."
            } else {
                &entries
            };
            format!("NOTEPAD\n{body}\n[N/Esc] Close")
        }
        AppState::Dialogue(beat) => format!("{}\n\n[Enter] Continue", beat.dialogue()),
        _ => return,
    };
    commands.spawn((
        Page,
        DespawnOnExit(*state.get()),
        Text::new(text),
        TextColor(Color::srgb(0.96, 0.94, 0.86)),
        BackgroundColor(Color::srgb(0.09, 0.09, 0.14)),
        GlobalZIndex(20),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(7.0),
            right: Val::Percent(7.0),
            top: Val::Percent(8.0),
            padding: UiRect::all(Val::VMin(2.0)),
            ..default()
        },
    ));
}

pub(super) fn fit(
    window: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut page: Query<&mut TextFont, With<Page>>,
) {
    let viewport = window.single().map_or(Vec2::splat(800.0), Window::size)
        / scale.map_or(1.0, |s| s.0.max(0.01));
    let size = FontSize::Px((viewport.min_element() * 0.065).clamp(6.0, 20.0));
    if let Ok(mut font) = page.single_mut()
        && font.font_size != size
    {
        font.font_size = size;
    }
}
