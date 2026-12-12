use bevy::{ecs::system::SystemParam, prelude::*, ui::UiScale, window::PrimaryWindow};

use crate::app_state::AppState;
use crate::game::{
    CurrentFloor, MerchantTradeReceipt, Player, PlayerStats, StatusMessage, Tower, story::StoryBeat,
};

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

const TRADE_TITLE: &str = "MYSTERIOUS MERCHANT";
const COMPACT_TRADE: &str = "MYSTERIOUS MERCHANT\nRandom loss: 1 stat\nRandom gain: 1 stat\nNo gold fee.\nEnter: Trade\nEsc: Leave";

fn compact_dialogue_layout() -> (Node, TextFont) {
    (
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(6.),
            right: Val::Px(6.),
            bottom: Val::Px(4.),
            padding: UiRect::all(Val::Px(6.)),
            ..default()
        },
        TextFont {
            font_size: FontSize::Px(12.),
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
            Visibility::Inherited,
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

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum CardLayout {
    #[default]
    Standard,
    LowHandbook,
    Compact,
}

#[derive(SystemParam)]
pub(super) struct DialogueViewport<'w, 's> {
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    scale: Option<Res<'w, UiScale>>,
    applied: Local<'s, CardLayout>,
}

impl DialogueViewport<'_, '_> {
    fn layout(&self, handbook: bool, small_card: bool) -> CardLayout {
        let viewport = self.window.single().map_or(Vec2::splat(800.), Window::size)
            / self.scale.as_ref().map_or(1., |s| s.0.max(0.01));
        if (handbook || small_card) && (viewport.x < 420. || viewport.y < 300.) {
            CardLayout::Compact
        } else if handbook && viewport.y <= 400. {
            CardLayout::LowHandbook
        } else {
            CardLayout::Standard
        }
    }
}

#[derive(SystemParam)]
pub(super) struct TradeUi<'w, 's> {
    status: Res<'w, StatusMessage>,
    receipts: MessageReader<'w, 's, MerchantTradeReceipt>,
    shows_receipt: Local<'s, bool>,
}

impl TradeUi<'_, '_> {
    fn read_receipt(&mut self, state: AppState) -> bool {
        let fresh = self.receipts.read().last().is_some();
        if fresh {
            *self.shows_receipt = true;
        } else if self.status.is_changed() || state != AppState::Playing {
            // A subsequent status (movement, save/load, another offer) replaces it
            // just as it replaces the normal size HUD receipt.
            *self.shows_receipt = false;
        }
        fresh
    }
}

pub(super) fn sync_dialogue(
    state: Res<State<AppState>>,
    next: Res<NextState<AppState>>,
    mut label: Query<(&mut Text, &mut Visibility, &mut Node, &mut TextFont), With<DialogueLabel>>,
    mut hud: Query<&mut Visibility, (With<HudRoot>, Without<DialogueLabel>)>,
    mut viewport: DialogueViewport,
    mut trade_ui: TradeUi,
) {
    let fresh_receipt = trade_ui.read_receipt(*state.get());
    let trade = |s: &AppState| *s == AppState::Dialogue(StoryBeat::MysteriousTrade);

    let handbook = |s: &AppState| matches!(s, AppState::Dialogue(StoryBeat::Handbook(_)));
    let victory = |s: &AppState| {
        matches!(
            s,
            AppState::Dialogue(crate::game::story::StoryBeat::VampireVictory(_))
        )
    };
    // GameTurn has already committed this beat. Do not render the old line on
    // top of new prizes for one frame while Bevy applies NextState.
    let (display, display_changed) = match &*next {
        NextState::Pending(s) if victory(s) || victory(state.get()) => (s, true),
        NextState::Pending(s @ AppState::Playing)
            if trade(state.get()) || handbook(state.get()) =>
        {
            (s, true)
        }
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
            (s, true)
        }
        _ => (state.get(), state.is_changed()),
    };
    let farewell =
        matches!(display, AppState::Dialogue(StoryBeat::TunnelLine(cue)) if cue.is_farewell());
    let layout = viewport.layout(
        handbook(display),
        farewell || trade(display) || (*display == AppState::Playing && *trade_ui.shows_receipt),
    );
    if !display_changed && layout == *viewport.applied && !fresh_receipt {
        return;
    }
    let Ok((mut text, mut visibility, mut node, mut font)) = label.single_mut() else {
        return;
    };
    let compact = layout == CardLayout::Compact;
    if compact != (*viewport.applied == CardLayout::Compact)
        && let Ok(mut visible) = hud.single_mut()
    {
        // Keep the board's layout footprint; only hide the wrapped text
        // while the compact card owns this part of the screen.
        *visible = if compact {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    *viewport.applied = layout;
    if compact {
        (*node, *font) = compact_dialogue_layout();
        **text = if let AppState::Dialogue(beat @ StoryBeat::Handbook(_)) = display {
            format!("{}\n[Enter] Continue\n[Esc] Leave", beat.dialogue())
        } else if let AppState::Dialogue(beat @ StoryBeat::TunnelLine(_)) = display {
            format!("{}\n[Enter] Continue", beat.dialogue())
        } else if trade(display) {
            COMPACT_TRADE.into()
        } else {
            // Start the gain on its own line so its number and stat stay together.
            let receipt = trade_ui.status.0.replacen(", ", "\n", 1);
            format!("{TRADE_TITLE}\n{receipt}")
        };
        *visibility = Visibility::Visible;
        return;
    }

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
    } else {
        (*node, *font) = dialogue_layout(middle);
        if trade(display) {
            // Leave both the merchant and his southern speaking berth visible
            // on the compact board. Other scenes keep their normal placement.
            node.bottom = Val::Px(8.);
        } else if layout == CardLayout::LowHandbook {
            // Keep the elder and the adjacent hero above the instructions at 480×360.
            node.bottom = Val::Px(4.);
        }
    }
    if super::notepad::is_advice(display) {
        // This line shares the Notepad's responsive reader, even before acquisition.
        *visibility = Visibility::Hidden;
    } else if let AppState::Dialogue(beat) = display {
        let prompt = if *beat == crate::game::story::StoryBeat::CaptiveBoon {
            "[Enter] Accept    [Esc] Decline"
        } else if matches!(beat, crate::game::story::StoryBeat::Handbook(_)) {
            "[Enter] Continue    [Esc] Leave"
        } else if *beat == crate::game::story::StoryBeat::MysteriousTrade {
            "[Enter] Trade    [Esc] Leave"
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

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, window::WindowResolution};

    fn set_scene(app: &mut App, scene: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(scene);
        app.update();
    }

    fn labels(app: &mut App) -> (String, Visibility, Visibility, FontSize) {
        let world = app.world_mut();
        let ordinary = *world
            .query_filtered::<&Visibility, With<HudRoot>>()
            .single(world)
            .unwrap();
        let (text, episode, font) = world
            .query_filtered::<(&Text, &Visibility, &TextFont), With<DialogueLabel>>()
            .single(world)
            .unwrap();
        (text.0.clone(), *episode, ordinary, font.font_size)
    }

    fn resize(app: &mut App, size: (u32, u32)) {
        let world = app.world_mut();
        world
            .query_filtered::<&mut Window, With<PrimaryWindow>>()
            .single_mut(world)
            .unwrap()
            .resolution = WindowResolution::new(size.0, size.1);
        app.update();
    }

    fn dialogue_app() -> App {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .init_state::<AppState>()
            .add_message::<MerchantTradeReceipt>()
            .init_resource::<StatusMessage>()
            .add_systems(Startup, spawn_hud)
            .add_systems(Update, sync_dialogue);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app
    }

    #[test]
    fn handbook_gift_keeps_all_three_lines_and_both_choices_on_resize() {
        use crate::game::HandbookCue::{Farewell, Gift, Instructions};

        let mut app = dialogue_app();
        let min = (180, 120);
        resize(&mut app, min);
        for (cue, body) in [
            (Gift, "This Monster Handbook is for you."),
            (
                Instructions,
                "It shows the enemies on your current floor. Press K to read it.",
            ),
            (Farewell, "Good luck!"),
        ] {
            set_scene(&mut app, AppState::Dialogue(StoryBeat::Handbook(cue)));
            for (view, compact, bottom) in [
                (min, true, 4.),
                ((480, 360), false, 4.),
                ((480, 400), false, 4.),
                ((480, 401), false, 55.),
                ((800, 800), false, 55.),
                (min, true, 4.),
            ] {
                resize(&mut app, view);
                let world = app.world_mut();
                assert_eq!(
                    world
                        .query_filtered::<&Node, With<DialogueLabel>>()
                        .single(world)
                        .unwrap()
                        .bottom,
                    Val::Px(bottom)
                );
                let (text, card, hud, size) = labels(&mut app);
                let gap = if compact { "\n" } else { "    " };
                assert_eq!(
                    text,
                    format!("OLD MAN\n{body}\n[Enter] Continue{gap}[Esc] Leave")
                );
                assert_eq!(card, Visibility::Visible);
                assert_eq!(
                    hud,
                    if compact {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    }
                );
                assert!(matches!(size, FontSize::Px(px) if px == if compact { 12. } else { 19. }));
            }
        }
        set_scene(&mut app, AppState::Playing);
        let (_, card, hud, _) = labels(&mut app);
        assert_eq!((card, hud), (Visibility::Hidden, Visibility::Inherited));
    }

    #[test]
    fn prison_farewell_reflows_each_live_line_without_offering_an_escape() {
        use crate::game::TunnelCue::{Escaped, Goodbye, Replacements, StolenGear};
        let mut app = dialogue_app();
        for cue in [Escaped, StolenGear, Replacements, Goodbye] {
            let beat = StoryBeat::TunnelLine(cue);
            set_scene(&mut app, AppState::Dialogue(beat));
            for (w, h) in [(480, 360), (180, 120), (480, 360), (800, 800)] {
                resize(&mut app, (w, h));
                let (text, panel, hud, _) = labels(&mut app);
                assert_eq!(text, format!("{}\n[Enter] Continue", beat.dialogue()));
                assert_eq!(panel, Visibility::Visible);
                assert_eq!(
                    hud,
                    if w == 180 {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    }
                );
            }
        }
        set_scene(&mut app, AppState::TunnelMotion);
        assert_eq!(
            (labels(&mut app).1, labels(&mut app).2),
            (Visibility::Hidden, Visibility::Inherited)
        );
    }

    #[test]
    fn f28_offer_and_receipt_reflow_without_new_input_and_only_hide_the_hud_at_small_sizes() {
        let mut app = dialogue_app();
        let offer = AppState::Dialogue(StoryBeat::MysteriousTrade);
        let min = (180, 120);
        resize(&mut app, min);
        set_scene(&mut app, offer);
        let (text, card, ordinary, size) = labels(&mut app);
        assert_eq!(text, COMPACT_TRADE);
        assert_eq!((card, ordinary), (Visibility::Visible, Visibility::Hidden));
        assert!(matches!(size, FontSize::Px(12.)));
        resize(&mut app, (480, 360));
        let (text, card, ordinary, size) = labels(&mut app);
        assert!(
            text.contains("No gold fee.")
                && text.contains("[Enter] Trade")
                && text.contains("[Esc] Leave")
        );
        assert_eq!(
            (card, ordinary),
            (Visibility::Visible, Visibility::Inherited)
        );
        assert!(matches!(size, FontSize::Px(19.)));
        resize(&mut app, min);
        assert_eq!(labels(&mut app).0, COMPACT_TRADE);
        // Leaving without a receipt does not retain or fabricate a result.
        set_scene(&mut app, AppState::Playing);
        assert_eq!(
            (labels(&mut app).1, labels(&mut app).2),
            (Visibility::Hidden, Visibility::Inherited)
        );

        for status in [
            "Trade: -990 HP, +990 HP.",
            "Unsafe trade refused. Stats unchanged.",
            "No roll available. Stats unchanged.",
        ] {
            set_scene(&mut app, offer);
            app.world_mut().resource_mut::<StatusMessage>().0 = status.into();
            app.world_mut().write_message(MerchantTradeReceipt);
            set_scene(&mut app, AppState::Playing);
            let (text, card, ordinary, size) = labels(&mut app);
            let expected = match status {
                "Trade: -990 HP, +990 HP." => "Trade: -990 HP\n+990 HP.",
                _ => status,
            };
            assert_eq!(text, format!("{TRADE_TITLE}\n{expected}"));
            assert_eq!((card, ordinary), (Visibility::Visible, Visibility::Hidden));
            assert!(matches!(size, FontSize::Px(12.)));
            resize(&mut app, (800, 800));
            assert_eq!(labels(&mut app).1, Visibility::Hidden);
            assert_eq!(labels(&mut app).2, Visibility::Inherited);
            resize(&mut app, min);
            assert_eq!(labels(&mut app).0, text);
            app.world_mut().resource_mut::<StatusMessage>().0 = "Saved game.".into();
            app.update();
            assert_eq!(labels(&mut app).1, Visibility::Hidden);
            assert_eq!(labels(&mut app).2, Visibility::Inherited);
        }

        set_scene(&mut app, AppState::Dialogue(StoryBeat::BlueKeyOffer));
        let (text, card, ordinary, size) = labels(&mut app);
        assert!(text.contains("[Enter] Buy"));
        assert_eq!(
            (card, ordinary),
            (Visibility::Visible, Visibility::Inherited)
        );
        assert!(matches!(size, FontSize::Px(19.)));
    }
}
