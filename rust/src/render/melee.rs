//! Show the two existing sprites on the contested tile, never a second actor.
use bevy::{prelude::*, ui::UiScale, window::PrimaryWindow};

use super::tiles::{TileSprite, sync_floor_tiles};
use crate::game::{GameTurn, Player, StatusMessage, TilePos, combat::Strike, melee::Playback};

const GUTTER: f32 = 8.0;
const STANDARD_FONT: f32 = 13.0;
const COMPACT_FONT: f32 = 11.0;
// Fira Mono uses 0.6em per ASCII glyph. Allow for hinting and layout rounding.
const GLYPH_EM: f32 = 0.62;
const WIDE_COLUMNS: f32 = 44.0; // Longest wide line with a signed i32 delta.

fn strike_label(width: f32, hit: Strike) -> (String, FontSize) {
    let available = width - 2.0 * GUTTER - 1.0;
    let wide = available >= WIDE_COLUMNS * GLYPH_EM * STANDARD_FONT;
    let (actor, full) = if hit.hero_attacks {
        ("Hero", "Hero hits foe")
    } else {
        ("Foe", "Foe hits hero")
    };
    let (delta, hero_hp, foe_hp) = (-hit.damage, hit.hero_hp, hit.foe_hp);
    if wide {
        (
            format!("{full}: {delta}    [Enter] Finish\nHero HP {hero_hp}    Foe HP {foe_hp}"),
            FontSize::Px(STANDARD_FONT),
        )
    } else {
        let text = format!("{actor} hits {delta} Enter:skip\nHP Hero:{hero_hp} Foe:{foe_hp}");
        // Always keep the signed value and each HP's full digits, even in an
        // unusually large fight. Never add a third line into the board.
        let columns = text.lines().map(str::len).max().unwrap_or(1) as f32;
        let size = (available / (columns * GLYPH_EM))
            .floor()
            .clamp(1.0, COMPACT_FONT);
        (text, FontSize::Px(size))
    }
}

/// Opt into paced ordinary fights when there is an actual presentation
/// consumer. Pure rules and a headless GamePlugin remain synchronous.
pub struct MeleePresentationPlugin;

impl Plugin for MeleePresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Playback>()
            .add_systems(Startup, spawn_labels)
            .add_systems(
                Update,
                (actors.after(sync_floor_tiles), readout).after(GameTurn),
            );
    }
}

pub(super) fn first_beat(playback: Option<Res<Playback>>) -> bool {
    playback.is_some_and(|p| p.is_changed() && p.0.as_ref().is_some_and(|b| b.first()))
}

type ActorFilter = Or<(With<Player>, With<TileSprite>)>;

fn actors(
    playback: Res<Playback>,
    mut actors: Query<(&TilePos, &mut Visibility, Has<Player>), ActorFilter>,
) {
    if !playback.is_changed() {
        return;
    }
    for (&at, mut visible, hero) in &mut actors {
        if let Some(b) = &playback.0
            && at == b.site.at
        {
            visible.set_if_neq(if b.strike().hero_attacks == hero {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        } else if hero {
            visible.set_if_neq(Visibility::Inherited);
        }
    }
}

#[derive(Component)]
enum Label {
    Strike,
    SlotError,
}

fn spawn_labels(mut commands: Commands) {
    for kind in [Label::Strike, Label::SlotError] {
        let footer = matches!(kind, Label::Strike);
        commands.spawn((
            kind,
            Text::default(),
            if footer {
                TextLayout::no_wrap()
            } else {
                TextLayout::default()
            },
            TextFont {
                font_size: FontSize::Px(STANDARD_FONT),
                ..default()
            },
            TextColor(Color::srgb(1.0, 0.91, 0.71)),
            BackgroundColor(Color::srgb(0.08, 0.07, 0.10)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(GUTTER),
                right: Val::Px(GUTTER),
                top: if footer { Val::Auto } else { Val::Px(8.) },
                bottom: if footer { Val::Px(1.) } else { Val::Auto },
                overflow: Overflow::clip(),
                ..default()
            },
            GlobalZIndex(5),
            Visibility::Hidden,
        ));
    }
}

fn readout(
    playback: Res<Playback>,
    status: Res<StatusMessage>,
    window: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    mut last_width: Local<f32>,
    mut labels: Query<(&Label, &mut Text, &mut TextFont, &mut Visibility)>,
) {
    let width = window.single().map_or(800.0, Window::width) / scale.map_or(1.0, |s| s.0.max(0.01));
    if *last_width == width && !playback.is_changed() && !status.is_changed() {
        return;
    }
    *last_width = width;
    for (kind, mut text, font, mut visible) in &mut labels {
        let Some(b) = &playback.0 else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        match kind {
            Label::Strike => {
                let (label, size) = strike_label(width, b.strike());
                text.set_if_neq(Text::new(label));
                font.map_unchanged(|f| &mut f.font_size).set_if_neq(size);
            }
            Label::SlotError if b.slot_error => **text = status.0.clone(),
            Label::SlotError => {
                visible.set_if_neq(Visibility::Hidden);
                continue;
            }
        }
        visible.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimum_readout_keeps_all_digits_and_two_lines_inside_the_gutter() {
        for (hit, expected) in [
            (
                Strike {
                    hero_attacks: true,
                    damage: 7999,
                    hero_hp: 1_000_000,
                    foe_hp: 1,
                },
                "Hero hits -7999 Enter:skip\nHP Hero:1000000 Foe:1",
            ),
            (
                Strike {
                    hero_attacks: false,
                    damage: 0,
                    hero_hp: 1_000_000,
                    foe_hp: 8000,
                },
                "Foe hits 0 Enter:skip\nHP Hero:1000000 Foe:8000",
            ),
            (
                Strike {
                    hero_attacks: false,
                    damage: i32::MAX - 1,
                    hero_hp: 1,
                    foe_hp: i32::MAX,
                },
                "Foe hits -2147483646 Enter:skip\nHP Hero:1 Foe:2147483647",
            ),
        ] {
            let (label, FontSize::Px(size)) = strike_label(180.0, hit) else {
                panic!("pixel font")
            };
            assert_eq!(label, expected);
            assert!((8.0..=COMPACT_FONT).contains(&size));
            assert_eq!(label.lines().count(), 2);
            for line in label.lines() {
                assert!(line.len() as f32 * GLYPH_EM * size + 2.0 * GUTTER < 180.0);
            }
        }
    }
}
