//! A single read-only page; only the recorded clue belongs to the tower.
use crate::{
    app_state::AppState,
    game::{Tower, story::StoryBeat},
};
use bevy::{prelude::*, ui::UiScale, window::PrimaryWindow};

pub(super) const ELDER_DIALOGUE: AppState = AppState::Dialogue(StoryBeat::NotepadClue);

#[derive(Component)]
pub(super) struct Page;

pub(super) fn open(mut commands: Commands, tower: Res<Tower>, state: Res<State<AppState>>) {
    // The elder's one-time line must also fit for a player who never found the pad.
    let text = match state.get() {
        AppState::Notepad => {
            let body = tower.notepad_entry().unwrap_or("No notes yet.");
            format!("NOTEPAD\n\n{body}\n\n[N/Esc] Close")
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
