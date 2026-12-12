use bevy::prelude::*;

use crate::app_state::AppState;
use crate::game::{CurrentFloor, Player, PlayerStats, StatusMessage, Tower};

#[derive(Component)]
pub(super) struct HudRoot;

#[derive(Component)]
pub struct StatsLabel;

#[derive(Component)]
pub struct EquipmentLabel;

#[derive(Component)]
pub struct StatusLabel;

#[derive(Component)]
pub struct DialogueLabel;

// Leave the F20 gates or the F32 Captain visible, including on short windows.
fn dialogue_layout(middle: bool) -> (Node, TextFont) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(8.0),
        right: Val::Percent(8.0),
        top: if middle {
            Val::Percent(50.0)
        } else {
            Val::Auto
        },
        bottom: if middle { Val::Auto } else { Val::Px(55.0) },
        padding: UiRect::all(if middle {
            Val::VMin(1.0)
        } else {
            Val::Px(16.0)
        }),
        ..default()
    };
    (
        node,
        TextFont {
            font_size: FontSize::Px(if middle { 16.0 } else { 19.0 }),
            ..default()
        },
    )
}

pub fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        DialogueLabel,
        Text::new(""),
        dialogue_layout(false),
        TextColor(Color::srgb(1.0, 0.95, 0.83)),
        BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.97)),
        Visibility::Hidden,
    ));
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                right: Val::Px(8.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
                StatsLabel,
            ));
            // Equipment shares the second row with status, so longer loadouts
            // don't wrap the main stat line down onto the board.
            parent
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.75, 0.75, 0.80)),
                        StatusLabel,
                    ));
                    row.spawn((
                        Text::new(""),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.95, 0.85, 0.66)),
                        EquipmentLabel,
                    ));
                });
        });
}

pub(super) fn sync_stats(
    current: Res<CurrentFloor>,
    tower: Res<Tower>,
    player: Query<Ref<PlayerStats>, With<Player>>,
    mut stats_label: Query<(&mut Text, &mut Visibility), With<StatsLabel>>,
    melee: Option<Res<crate::game::melee::Playback>>,
    mut gear_label: Query<&mut Text, (With<EquipmentLabel>, Without<StatsLabel>)>,
) {
    let Ok(p) = player.single() else { return };
    if !current.is_changed()
        && !p.is_changed()
        && !tower.is_changed()
        && !melee.as_ref().is_some_and(|m| m.is_changed())
    {
        return;
    }
    let Ok((mut text, mut visible)) = stats_label.single_mut() else {
        return;
    };
    // Keep the existing top-row footprint during combat; the footer owns
    // both live HP values and the reward must not appear before the kill.
    if crate::game::melee::active(melee) {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    visible.set_if_neq(Visibility::Inherited);
    **text = format!(
        "Floor {}  HP {}  ATK {}  DEF {}  GOLD {}  KEYS Y{} B{} R{}",
        current.0, p.health, p.attack, p.defense, p.gold, p.yellow_keys, p.blue_keys, p.red_keys,
    );
    if let Ok(mut gear) = gear_label.single_mut() {
        **gear = [
            p.has_lucky_coin.then_some("Lucky Coin"),
            p.weapon.map(|w| w.name()),
            p.shield.map(|s| s.name()),
            p.has_cross.then_some("Cross"),
            p.has_dragon_dagger.then_some("Dragon Dagger"),
            p.has_freeze_charm.then_some("Freeze Charm [F]"),
            tower.has_handbook().then_some("Handbook [K]"),
            tower.has_notepad().then_some("Notepad [N]"),
            tower.has_scepter().then_some("Scepter [PgUp/Dn]"),
            tower.has_mirror().then_some("Mirror [M]"),
            tower.has_earthquake().then_some("Earthquake [E]"),
            tower.has_flyer().then_some("Up Flyer [U]"),
            tower.has_down_flyer().then_some("Down Flyer [J]"),
            p.has_pickaxe.then_some("Pickaxe [P]"),
            p.has_bomb.then_some("Bomb [B]"),
            p.has_holy_water.then_some("Holy Water [H]"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  /  ");
    }
}

pub(super) fn sync_status(
    status: Res<StatusMessage>,
    state: Res<State<AppState>>,
    next: Res<NextState<AppState>>,
    mut q: Query<(&mut Text, &mut Visibility), With<StatusLabel>>,
    melee: Option<Res<crate::game::melee::Playback>>,
) {
    if !status.is_changed()
        && !state.is_changed()
        && !next.is_changed()
        && !melee.as_ref().is_some_and(|m| m.is_changed())
    {
        return;
    }
    let Ok((mut text, mut visibility)) = q.single_mut() else {
        return;
    };
    if crate::game::melee::active(melee) {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    if status.is_changed() {
        **text = status.0.clone();
    }
    // Don't show an Enter prompt during the timed reveal. Keeping its normal
    // layout footprint prevents the fitted board from jumping as it disappears.
    visibility.set_if_neq(
        if matches!(
            state.get(),
            AppState::FinaleReveal | AppState::AmbushMotion | AppState::TunnelMotion
        ) || matches!(*next, NextState::Pending(AppState::TunnelMotion))
        {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        },
    );
}

pub fn sync_dialogue(
    state: Res<State<AppState>>,
    next: Res<NextState<AppState>>,
    mut label: Query<(&mut Text, &mut Visibility, &mut Node, &mut TextFont), With<DialogueLabel>>,
) {
    let victory = |s: &AppState| {
        matches!(
            s,
            AppState::Dialogue(crate::game::story::StoryBeat::VampireVictory(_))
        )
    };
    // GameTurn has already committed this beat. Do not render the old line on
    // top of new prizes for one frame while Bevy applies NextState.
    let display = match &*next {
        NextState::Pending(s) if victory(s) || victory(state.get()) => s,
        // Hide the old reply on the very update that starts the guard spell or
        // releases the prisoner. The next spoken cue appears on its applied frame.
        NextState::Pending(
            s @ (AppState::AmbushMotion | AppState::TunnelMotion | AppState::Playing),
        ) if matches!(
            state.get(),
            AppState::Dialogue(
                crate::game::story::StoryBeat::AmbushLine(_)
                    | crate::game::story::StoryBeat::TunnelLine(_)
            )
        ) =>
        {
            s
        }
        _ if state.is_changed() => state.get(),
        _ => return,
    };
    let Ok((mut text, mut visibility, mut node, mut font)) = label.single_mut() else {
        return;
    };
    let middle = victory(display)
        || matches!(
            display,
            AppState::Dialogue(crate::game::story::StoryBeat::KnightRetreat)
        );
    let prison_line = |s: &AppState| {
        matches!(
            s,
            AppState::Dialogue(
                crate::game::story::StoryBeat::AmbushLine(_)
                    | crate::game::story::StoryBeat::TunnelLine(_)
            )
        )
    };
    if prison_line(display) {
        // At 480×360 the stock bottom card sits directly on the King,
        // the hero and the waking thief. All three stand in the southern half.
        (*node, *font) = dialogue_layout(true);
        node.top = Val::Percent(24.);
    } else if middle
        || victory(state.get())
        || *state.get() == AppState::KnightMotion
        || prison_line(state.get())
    {
        (*node, *font) = dialogue_layout(middle);
    }
    if super::notepad::is_advice(display) {
        // This line shares the Notepad's responsive reader, even before acquisition.
        *visibility = Visibility::Hidden;
    } else if let AppState::Dialogue(beat) = display {
        let prompt = if *beat == crate::game::story::StoryBeat::CaptiveBoon {
            "[Enter] Accept    [Esc] Decline"
        } else if matches!(beat, crate::game::story::StoryBeat::Handbook(_)) {
            "[Enter] Continue    [Esc] Leave"
        } else if beat.is_offer() {
            "[Enter] Buy    [Esc] Decline"
        } else {
            "[Enter] Continue"
        };
        **text = format!("{}\n{prompt}", beat.dialogue());
        *visibility = Visibility::Visible;
    } else if display == &AppState::CampaignComplete {
        #[cfg(not(feature = "dev-tools"))]
        let save = "[F5] Save victory";
        #[cfg(feature = "dev-tools")]
        let save = "Saving disabled in dev build";
        **text = format!(
            "TOWER OF THE SORCERER\nCampaign complete\n{save}    [F9] Load game    [N] New game"
        );
        *visibility = Visibility::Visible;
    } else {
        *visibility = Visibility::Hidden;
    }
}

pub fn announce_game_over(mut status: ResMut<StatusMessage>) {
    status.0 = "You died. Press Esc to quit.".into();
}
