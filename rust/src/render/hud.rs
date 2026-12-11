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

pub fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        DialogueLabel,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(19.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.95, 0.83)),
        BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.97)),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(8.0),
            right: Val::Percent(8.0),
            bottom: Val::Px(55.0),
            padding: UiRect::all(Val::Px(16.0)),
            ..default()
        },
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

pub fn sync_stats(
    current: Res<CurrentFloor>,
    tower: Res<Tower>,
    player: Query<Ref<PlayerStats>, With<Player>>,
    mut stats_label: Query<&mut Text, With<StatsLabel>>,
    mut gear_label: Query<&mut Text, (With<EquipmentLabel>, Without<StatsLabel>)>,
) {
    let Ok(p) = player.single() else { return };
    if !current.is_changed() && !p.is_changed() && !tower.is_changed() {
        return;
    }
    let Ok(mut text) = stats_label.single_mut() else {
        return;
    };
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

pub fn sync_status(status: Res<StatusMessage>, mut q: Query<&mut Text, With<StatusLabel>>) {
    if !status.is_changed() {
        return;
    }
    let Ok(mut text) = q.single_mut() else { return };
    **text = status.0.clone();
}

pub fn sync_dialogue(
    state: Res<State<AppState>>,
    mut label: Query<(&mut Text, &mut Visibility), With<DialogueLabel>>,
) {
    if !state.is_changed() {
        return;
    }
    let Ok((mut text, mut visibility)) = label.single_mut() else {
        return;
    };
    if super::notepad::is_advice(state.get()) {
        // This line shares the Notepad's responsive reader, even before acquisition.
        *visibility = Visibility::Hidden;
    } else if let AppState::Dialogue(beat) = state.get() {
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
    } else if state.get() == &AppState::CampaignComplete {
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
