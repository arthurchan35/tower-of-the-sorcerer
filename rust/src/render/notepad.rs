//! The reader owns its page position, never the journal or the game turn.
use crate::{
    app_state::AppState,
    game::{Tower, handbook::BookInput, story::StoryBeat},
};
use bevy::{prelude::*, text::LineHeight, ui::UiScale, window::PrimaryWindow};

pub(super) fn is_advice(state: &AppState) -> bool {
    matches!(
        state,
        AppState::Dialogue(
            StoryBeat::Captain(crate::game::captain::CaptainBeat::Thief(_))
                | StoryBeat::UpperPassage(_)
                | StoryBeat::LetterPassage(_)
                | StoryBeat::FindLetters
                | StoryBeat::NotepadClue(_)
                | StoryBeat::EarlyBlueKeyTip
                | StoryBeat::EarlyYellowKeyTip
        )
    )
}

#[derive(Component, Default)]
pub(super) struct Page {
    viewport: Option<Vec2>,
    // Reflow around the first note of the selected page. Reopening creates a fresh Page.
    anchor: usize,
}

pub(super) fn open(mut commands: Commands, state: Res<State<AppState>>) {
    let text = match state.get() {
        AppState::Notepad => String::new(),
        AppState::Dialogue(beat) => format!("{}\n\n[Enter] Continue", beat.dialogue()),
        _ => return,
    };
    // Leave the F15 and F29 conversations at the north edge of the board visible.
    let gutter = Val::Percent(8.0);
    let (top, bottom) = if matches!(
        state.get(),
        AppState::Dialogue(
            StoryBeat::UpperPassage(_) | StoryBeat::LetterPassage(_) | StoryBeat::FindLetters
        )
    ) {
        (Val::Auto, gutter)
    } else {
        (gutter, Val::Auto)
    };
    commands.spawn((
        Page::default(),
        LineHeight::default(),
        DespawnOnExit(*state.get()),
        Text::new(text),
        TextColor(Color::srgb(0.96, 0.94, 0.86)),
        BackgroundColor(Color::srgb(0.09, 0.09, 0.14)),
        GlobalZIndex(20),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(7.0),
            right: Val::Percent(7.0),
            top,
            bottom,
            padding: UiRect::all(Val::VMin(2.0)),
            ..default()
        },
    ));
}

const CLOSE: &str = "[N/Esc] Close";
const TURN: &str = "[Up/Down] Page  [N/Esc] Close";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Layout {
    rows: usize,
    compact: bool,
}

impl Layout {
    fn fit(notes: &[&str], viewport: Vec2, font: f32) -> Self {
        let n = notes.len();
        if n <= 1 {
            return Self {
                rows: 1,
                compact: false,
            };
        }
        // Budget wrapped Fira Mono lines inside the panel, never a smaller font
        // or a fragment of a clue. Two short notes keep their original spacing.
        let padding = 0.04 * viewport.min_element();
        for (rows, compact) in [(n, false), (n, true), (2, true)] {
            if !compact && n > 2 {
                continue;
            }
            let (width, height, leading) = if compact {
                (0.94, 0.97, 1.08)
            } else {
                (0.86, 0.92, 1.2)
            };
            let columns = ((width * viewport.x - padding - 1.0) / (0.62 * font)).max(1.0) as usize;
            let lines = ((height * viewport.y - padding - 1.0) / (leading * font)) as usize;
            let wrapped = |s| super::handbook::wrap(s, columns).lines().count();
            let chrome = if rows == n {
                wrapped("NOTEPAD") + wrapped(CLOSE)
            } else {
                wrapped("NOTEPAD 2/2") + wrapped(TURN)
            };
            if notes.chunks(rows).all(|chunk| {
                let gaps = if compact { 0 } else { chunk.len() - 1 };
                chrome + gaps + chunk.iter().map(|&line| wrapped(line)).sum::<usize>() <= lines
            }) {
                return Self { rows, compact };
            }
        }
        Self {
            rows: 1,
            compact: true,
        }
    }
}

impl Page {
    fn show(&mut self, notes: &[&str], layout: Layout, command: Option<BookInput>) -> String {
        let rows = layout.rows;
        let last = notes.len().saturating_sub(1) / rows;
        let mut p = self.anchor / rows;
        match command {
            Some(BookInput::Previous) if p > 0 => p -= 1,
            Some(BookInput::Next) if p < last => p += 1,
            _ => {}
        }
        if p != self.anchor / rows {
            self.anchor = p * rows;
        }
        let body = if notes.is_empty() {
            "No notes yet.".into()
        } else {
            let start = p * rows;
            notes[start..(start + rows).min(notes.len())].join(if layout.compact {
                "\n"
            } else {
                "\n\n"
            })
        };
        if last == 0 {
            format!("NOTEPAD\n{body}\n{CLOSE}")
        } else {
            format!("NOTEPAD {}/{}\n{body}\n{TURN}", p + 1, last + 1)
        }
    }
}

pub(super) fn fit(
    window: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    state: Res<State<AppState>>,
    tower: Res<Tower>,
    mut controls: MessageReader<BookInput>,
    mut page: Query<(
        &mut Page,
        &mut Text,
        &mut TextFont,
        &mut LineHeight,
        &mut Node,
    )>,
) {
    let command = controls
        .read()
        .find(|c| matches!(c, BookInput::Previous | BookInput::Next))
        .copied();
    controls.clear();
    let Ok((mut page, mut text, mut font, mut leading, mut node)) = page.single_mut() else {
        return;
    };
    let viewport = window.single().map_or(Vec2::splat(800.0), Window::size)
        / scale.map_or(1.0, |s| s.0.max(0.01));
    let changed = page.viewport != Some(viewport);
    if !changed && command.is_none() {
        return;
    }
    let size = (viewport.min_element() * 0.065).clamp(6.0, 20.0);
    if changed {
        font.font_size = FontSize::Px(size);
        page.viewport = Some(viewport);
    }
    if *state.get() == AppState::Notepad {
        let notes: Vec<_> = tower.notepad_entries().collect();
        let layout = Layout::fit(&notes, viewport, size);
        if changed {
            let gutter = if layout.compact { 3.0 } else { 7.0 };
            node.left = Val::Percent(gutter);
            node.right = Val::Percent(gutter);
            node.top = Val::Percent(if layout.compact { 3.0 } else { 8.0 });
            *leading = if layout.compact {
                LineHeight::RelativeToFont(1.08)
            } else {
                LineHeight::default()
            };
        }
        let body = page.show(&notes, layout, command);
        if **text != body {
            **text = body;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::NotepadElder;

    #[test]
    fn each_late_clue_stays_whole_at_any_discovery_position() {
        let hidden = StoryBeat::NotepadClue(NotepadElder::HiddenFloor).dialogue();
        let symmetry = StoryBeat::NotepadClue(NotepadElder::Symmetry).dialogue();
        let previous = [
            StoryBeat::EarlyYellowKeyTip.dialogue(),
            StoryBeat::NotepadClue(NotepadElder::GuardDoors).dialogue(),
            StoryBeat::EarlyBlueKeyTip.dialogue(),
            StoryBeat::NotepadClue(NotepadElder::MerchantAdvice).dialogue(),
            StoryBeat::NotepadClue(NotepadElder::HiddenRedKeys).dialogue(),
            StoryBeat::NotepadClue(NotepadElder::SlowDown).dialogue(),
        ];
        for (last, prior) in [(hidden, symmetry), (symmetry, hidden)] {
            for position in 0..=previous.len() + 1 {
                let mut notes = previous.to_vec();
                notes.push(prior);
                notes.insert(position, last);
                let small = Layout::fit(&notes, Vec2::new(180., 120.), 7.8);
                let wider = Layout::fit(&notes, Vec2::new(480., 360.), 20.);
                let mut page = Page::default();
                for _ in 0..position / small.rows {
                    page.show(&notes, small, Some(BookInput::Next));
                }
                let original = page.show(&notes, small, None);
                assert!(original.contains(last) && original.contains(TURN));
                assert!(page.show(&notes, wider, None).contains(notes[page.anchor]));
                assert_eq!(page.show(&notes, small, None), original);
            }
        }
    }

    #[test]
    fn fifth_note_remains_a_complete_discovery_order_page_at_the_minimum_viewport() {
        let west = StoryBeat::NotepadClue(NotepadElder::HiddenRedKeys).dialogue();
        let notes = [
            StoryBeat::EarlyYellowKeyTip.dialogue(),
            StoryBeat::NotepadClue(NotepadElder::GuardDoors).dialogue(),
            StoryBeat::EarlyBlueKeyTip.dialogue(),
            StoryBeat::NotepadClue(NotepadElder::MerchantAdvice).dialogue(),
            west,
        ];
        let small = Layout::fit(&notes, Vec2::new(180., 120.), 7.8);
        let mut page = Page::default();
        for (n, chunk) in notes.chunks(small.rows).enumerate() {
            let body = page.show(&notes, small, (n > 0).then_some(BookInput::Next));
            for entry in chunk {
                assert!(body.contains(entry));
            }
            assert!(body.contains(TURN));
        }
        let last = page.show(&notes, small, Some(BookInput::Next));
        assert!(last.contains(west));
        let large = Layout::fit(&notes, Vec2::splat(800.), 20.);
        assert_eq!(large.rows, notes.len());
        assert!(page.show(&notes, large, None).contains(west));
        assert_eq!(page.show(&notes, small, None), last);
    }

    #[test]
    fn compact_pages_keep_complete_clues_in_discovery_order_and_reflow_around_the_selected_note() {
        let g = StoryBeat::NotepadClue(NotepadElder::GuardDoors).dialogue();
        let e = StoryBeat::NotepadClue(NotepadElder::MerchantAdvice).dialogue();
        let b = StoryBeat::EarlyBlueKeyTip.dialogue();
        let y = StoryBeat::EarlyYellowKeyTip.dialogue();
        for notes in [[y, b, e, g], [g, e, b, y]] {
            let mut p = Page::default();
            let small = Layout::fit(&notes, Vec2::new(180., 120.), 7.8);
            let big = Layout::fit(&notes, Vec2::splat(800.), 20.);
            assert_eq!((small.rows, big.rows), (2, 4));
            let first = p.show(&notes, small, Some(BookInput::Previous));
            assert!(
                first.contains(&notes[..2].join("\n"))
                    && first.contains("1/2")
                    && first.contains(TURN)
            );
            let second = p.show(&notes, small, Some(BookInput::Next));
            assert!(second.contains(&notes[2..].join("\n")) && second.contains("2/2"));
            assert_eq!(p.show(&notes, small, Some(BookInput::Next)), second);
            let all = p.show(&notes, big, None);
            assert!(all.contains(&notes.join("\n")) && !all.contains(TURN));
            assert_eq!(p.show(&notes, small, None), second);
            assert_eq!(p.show(&notes, small, Some(BookInput::Previous)), first);
            assert_eq!(Page::default().show(&notes, small, None), first);
        }
        let tiny = Vec2::new(180., 120.);
        assert_eq!(Layout::fit(&[g, e, b], tiny, 7.8).rows, 3);
        assert_eq!(
            Layout::fit(&[y, b], tiny, 7.8),
            Layout {
                rows: 2,
                compact: true
            }
        );
        assert_eq!(
            Layout::fit(&[y, b], Vec2::splat(800.), 20.),
            Layout {
                rows: 2,
                compact: false
            }
        );
    }
}
