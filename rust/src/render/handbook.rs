//! The Handbook panel owns its page position; changing it never advances a turn.
use std::fmt::Write;

use bevy::{prelude::*, ui::UiScale, window::PrimaryWindow};

use crate::{
    app_state::AppState,
    game::handbook::{Book, BookInput, Entry, Loss},
};

const MAX_ROWS: usize = 6;
const VIEW_GUTTER: f32 = 7.0;
const CAVEAT: &str = "Ordinary melee only. Excludes spells and scripted encounters.";

#[derive(Component, Default)]
pub(super) struct Panel {
    layout: Option<Layout>,
    // Keep the first enemy from the selected page visible when the window reflows.
    anchor: usize,
}

#[derive(Clone, Copy)]
struct Layout {
    viewport: Vec2,
    font: f32,
    pad: f32,
    top: f32,
    columns: usize,
    lines: usize,
    rows: usize,
    gap: &'static str,
}

impl Layout {
    fn fit(viewport: Vec2, book: &Book) -> Self {
        let shortest = viewport.min_element();
        let pad = (shortest * 0.04).clamp(4.0, 18.0);
        let top = if viewport.y >= 260.0 {
            (viewport.y * 0.14).min(112.0)
        } else {
            6.0
        };
        let gutter = viewport.x * (2.0 * VIEW_GUTTER / 100.0);
        let text_width = (viewport.x - gutter - 2.0 * pad - 4.0).max(1.0);
        let text_height = (viewport.y - top - 2.0 * pad - 8.0).max(1.0);
        let gap = if viewport.y >= 260.0 { "\n\n" } else { "\n" };
        let blank = gap.len() - 1;
        // Budget against Bevy's bundled Fira Mono and default 1.2 line height.
        // Leave room for rasterization rounding; turn text wrapping off after
        // explicitly filling those columns so the vertical budget is stable.
        let mut layout = Self {
            viewport,
            font: 6.0,
            pad,
            top,
            columns: 1,
            lines: 1,
            rows: 1,
            gap,
        };
        for size in (6..=17).rev() {
            layout.font = size as f32;
            layout.columns = (text_width / (0.64 * layout.font + 0.3)).max(1.0) as usize;
            layout.lines = (text_height / (1.24 * layout.font + 0.4)) as usize;
            let footer = wrap(CAVEAT, layout.columns).lines().count();
            // The maximum page number is bounded by the number of entries.
            let max_page = book.entries().len().max(1);
            let headings = wrap(&heading(book.floor, max_page, max_page), layout.columns)
                .lines()
                .count();
            let tallest = book
                .entries()
                .iter()
                .map(|r| wrap(&enemy(r), layout.columns).lines().count())
                .max()
                .unwrap_or_else(|| {
                    wrap("No live enemies on this floor.", layout.columns)
                        .lines()
                        .count()
                });
            let available = layout.lines.saturating_sub(headings + footer + 2 * blank);
            let rows = (available + blank) / (tallest + blank);
            layout.rows = rows.clamp(1, MAX_ROWS);
            if rows >= 1 {
                break;
            }
        }
        layout
    }
}

fn heading(floor: i32, page: usize, pages: usize) -> String {
    format!(
        "MONSTER HANDBOOK  /  FLOOR {floor}\nPage {page} of {pages}  [Up/Down] Turn page  [K/Esc] Close"
    )
}

fn enemy(row: &Entry) -> String {
    let s = row.enemy.stats;
    let loss = match row.loss {
        Loss::Survive(n) => n.to_string(),
        Loss::Lethal(n) => format!("{n} (lethal)"),
        Loss::Impossible => "impossible".into(),
    };
    format!(
        "{}  x{}\nHP {}  ATK {}  DEF {}  Gold {}  |  Melee HP loss: {}",
        row.name, row.count, s.health, s.attack, s.defense, row.gold, loss,
    )
}

pub(super) fn wrap(text: &str, columns: usize) -> String {
    let mut out = String::new();
    for (i, line) in text.lines().enumerate() {
        if i != 0 {
            out.push('\n');
        }
        if line.chars().count() <= columns {
            out.push_str(line);
            continue;
        }
        let mut used = 0;
        for word in line.split_whitespace() {
            let chars = word.chars().count();
            if used > 0 {
                if used + 1 + chars > columns {
                    out.push('\n');
                    used = 0;
                } else {
                    out.push(' ');
                    used += 1;
                }
            }
            for ch in word.chars() {
                if used == columns {
                    out.push('\n');
                    used = 0;
                }
                out.push(ch);
                used += 1;
            }
        }
    }
    out
}

impl Panel {
    fn turn(&mut self, input: BookInput, rows: usize, entries: usize) -> bool {
        let page = self.anchor / rows;
        let last = entries.saturating_sub(1) / rows;
        let next = match input {
            BookInput::Previous => page.saturating_sub(1),
            BookInput::Next => (page + 1).min(last),
            _ => page,
        };
        if next == page {
            return false;
        }
        self.anchor = next * rows;
        true
    }
}

fn page(book: &Book, anchor: usize, layout: Layout) -> String {
    let page = anchor / layout.rows;
    let pages = book.entries().len().div_ceil(layout.rows).max(1);
    let mut out = wrap(&heading(book.floor, page + 1, pages), layout.columns);
    let start = page * layout.rows;
    if book.entries().is_empty() {
        write!(
            out,
            "{}{}",
            layout.gap,
            wrap("No live enemies on this floor.", layout.columns)
        )
        .unwrap();
    } else {
        for entry in book.entries().iter().skip(start).take(layout.rows) {
            write!(out, "{}{}", layout.gap, wrap(&enemy(entry), layout.columns)).unwrap();
        }
    }
    write!(out, "{}{}", layout.gap, wrap(CAVEAT, layout.columns)).unwrap();
    out
}

pub(super) fn open(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(AppState::Handbook),
        Panel::default(),
        Text::default(),
        TextLayout::no_wrap(),
        TextColor(Color::srgb(0.96, 0.94, 0.86)),
        BackgroundColor(Color::srgb(0.09, 0.09, 0.14)),
        GlobalZIndex(20),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(VIEW_GUTTER),
            right: Val::Percent(VIEW_GUTTER),
            ..default()
        },
    ));
}

pub(super) fn sync_page(
    book: Res<Book>,
    window: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    mut pages: MessageReader<BookInput>,
    mut panel: Query<(&mut Panel, &mut Text, &mut TextFont, &mut Node)>,
) {
    let command = pages
        .read()
        .find(|action| matches!(action, BookInput::Previous | BookInput::Next))
        .copied();
    pages.clear();
    let Ok((mut panel, mut text, mut font, mut node)) = panel.single_mut() else {
        return;
    };
    let viewport = window.single().map_or(Vec2::splat(800.0), Window::size)
        / ui_scale.map_or(1.0, |s| s.0.max(0.01));
    let resized = panel.layout.is_none_or(|l| l.viewport != viewport);
    if resized {
        let layout = Layout::fit(viewport, &book);
        font.font_size = FontSize::Px(layout.font);
        node.top = Val::Px(layout.top);
        node.padding = UiRect::all(Val::Px(layout.pad));
        panel.layout = Some(layout);
    }
    let layout = panel.layout.expect("initialize the Handbook layout");
    let turned = command.is_some_and(|input| panel.turn(input, layout.rows, book.entries().len()));
    if resized || turned {
        **text = page(&book, panel.anchor, layout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{PlayerStats, Tower};

    #[test]
    fn rows_and_caveat_fit_at_every_page_on_small_and_default_viewports() {
        let tower = Tower::bundled().unwrap();
        for floor in [2, 8, 13, 43, 49] {
            for view in [
                [800., 800.],
                [640., 480.],
                [480., 360.],
                [320., 240.],
                [180., 120.],
            ] {
                let book = Book::open(&tower, floor, &PlayerStats::default());
                let layout = Layout::fit(view.into(), &book);
                let count = book.entries().len().div_ceil(layout.rows).max(1);
                for p in 0..count {
                    let text = page(&book, p * layout.rows, layout);
                    assert!(
                        text.lines().count() <= layout.lines,
                        "F{floor} {view:?} page {p}: {text}"
                    );
                    assert!(text.lines().all(|l| l.chars().count() <= layout.columns));
                    assert!(text.contains("Ordinary melee only."));
                }
            }
        }
        let f8 = Book::open(&tower, 8, &PlayerStats::default());
        assert_eq!(Layout::fit(Vec2::splat(800.0), &f8).rows, 6);
        assert!(Layout::fit(Vec2::new(640.0, 480.0), &f8).rows < 6);
    }

    #[test]
    fn resizing_keeps_the_selected_enemy_and_arrows_clamp_to_visible_pages() {
        let mut panel = Panel::default();
        assert!(panel.turn(BookInput::Next, 6, 7));
        assert_eq!(panel.anchor, 6);
        // The anchor stays at the selected entry across the reflow.
        assert!(!panel.turn(BookInput::Next, 3, 7));
        assert_eq!(panel.anchor / 3, 2);
        assert_eq!(panel.anchor / 6, 1);
        assert!(panel.turn(BookInput::Previous, 3, 7));
        assert_eq!(panel.anchor, 3);
        assert!(!panel.turn(BookInput::Previous, 6, 7));
        assert!(!Panel::default().turn(BookInput::Next, 3, 0));
    }
}
