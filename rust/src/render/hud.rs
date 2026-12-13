use bevy::{ecs::system::SystemParam, prelude::*, ui::UiScale, window::PrimaryWindow};

use crate::app_state::AppState;
use crate::game::{MerchantTradeReceipt, StatusMessage, story::StoryBeat};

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

mod field;
pub(crate) use field::InventoryView;
pub use field::PaneHp;
pub(super) use field::{apply_layout, portraits, show_drawer, sync_status, sync_values};

pub fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        DialogueLabel,
        Text::default(),
        dialogue_layout(false),
        TextColor(Color::srgb(1.0, 0.95, 0.83)),
        BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.97)),
        GlobalZIndex(10),
        Visibility::Hidden,
    ));
    field::spawn(&mut commands);
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum CardLayout {
    #[default]
    Standard,
    LowHandbook,
    Compact,
    CompactStory,
}

#[derive(SystemParam)]
pub(super) struct DialogueViewport<'w, 's> {
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    scale: Option<Res<'w, UiScale>>,
    applied: Local<'s, CardLayout>,
}

impl DialogueViewport<'_, '_> {
    fn layout(&self, handbook: bool, small_card: bool, story: bool) -> CardLayout {
        let viewport = self.window.single().map_or(Vec2::splat(800.), Window::size)
            / self.scale.as_ref().map_or(1., |s| s.0.max(0.01));
        if (handbook || small_card) && (viewport.x < 420. || viewport.y < 300.) {
            CardLayout::Compact
        } else if story && (viewport.x < 300. || viewport.y < 200.) {
            CardLayout::CompactStory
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
        matches!(
            display,
            AppState::CampaignComplete
                | AppState::Dialogue(
                    StoryBeat::Finale(_)
                        | StoryBeat::AmbushLine(_)
                        | StoryBeat::TunnelLine(_)
                        | StoryBeat::VampireVictory(_)
                        | StoryBeat::KnightCharge
                        | StoryBeat::KnightRetreat
                )
        ),
    );
    if !display_changed && layout == *viewport.applied && !fresh_receipt {
        return;
    }
    let Ok((mut text, mut visibility, mut node, mut font)) = label.single_mut() else {
        return;
    };
    let compact = matches!(layout, CardLayout::Compact | CardLayout::CompactStory);
    if compact
        != matches!(
            *viewport.applied,
            CardLayout::Compact | CardLayout::CompactStory
        )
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
    if layout == CardLayout::Compact {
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
    // At 180×120 these stock story cards cropped dialogue or controls (the
    // completion title could disappear entirely). Fit the same authored
    // text in the compact shell, without adding pages, inputs or story beats.
    if layout == CardLayout::CompactStory {
        (*node, *font) = compact_dialogue_layout();
        node.padding = UiRect::all(px(3.));
        font.font_size = FontSize::Px(10.);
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
        let gap = if layout == CardLayout::CompactStory {
            "\n"
        } else {
            "    "
        };
        **text = format!(
            "TOWER OF THE SORCERER\nCampaign complete\n{save}{gap}[F9] Load game{gap}[N] New game"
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
