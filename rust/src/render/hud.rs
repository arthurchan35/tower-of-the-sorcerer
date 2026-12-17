use bevy::{ecs::system::SystemParam, prelude::*, text::LineHeight};

use super::board_view::Frame;
use crate::app_state::AppState;
use crate::game::{MerchantTradeReceipt, PracticeQuote, StatusMessage, story::StoryBeat};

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

// Transaction and post-game menus keep their own modal placement.
fn modal_layout() -> (Node, TextFont) {
    (
        Node {
            position_type: PositionType::Absolute,
            left: percent(8.),
            right: percent(8.),
            bottom: px(55.),
            padding: UiRect::all(px(16.)),
            ..default()
        },
        TextFont {
            font_size: FontSize::Px(19.),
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
        modal_layout(),
        LineHeight::default(),
        TextColor(Color::srgb(1.0, 0.95, 0.83)),
        BackgroundColor(Color::srgba(0.08, 0.07, 0.10, 0.97)),
        GlobalZIndex(10),
        Visibility::Hidden,
    ));
    field::spawn(&mut commands);
}

// F20 reveals committed prizes immediately. Other speaking cues start on their applied
// frame, and the guard/prison motion starts with no leftover reply.
pub(super) fn display_scene(state: AppState, next: &NextState<AppState>) -> AppState {
    let NextState::Pending(after) = *next else {
        return state;
    };
    let victory = |s| matches!(s, AppState::Dialogue(StoryBeat::VampireVictory(_)));
    match (state, after) {
        _ if victory(after) || victory(state) => after,
        // Show the adjusted amount this frame, before another fresh edge can pay it.
        (AppState::WaterPractice(_), AppState::WaterPractice(_)) => after,
        (
            AppState::Dialogue(StoryBeat::Handbook(_) | StoryBeat::MysteriousTrade),
            AppState::Playing,
        )
        | (
            AppState::Dialogue(StoryBeat::AmbushLine(_) | StoryBeat::TunnelLine(_)),
            AppState::Playing | AppState::AmbushMotion | AppState::TunnelMotion,
        ) => after,
        _ => state,
    }
}
fn spoken(scene: AppState) -> Option<StoryBeat> {
    match scene {
        AppState::Dialogue(beat) if beat != StoryBeat::MysteriousTrade => Some(beat),
        _ => None,
    }
}
fn prompt(beat: StoryBeat) -> &'static str {
    match beat {
        StoryBeat::CaptiveBoon => "[Enter] Accept    [Esc] Decline",
        StoryBeat::Handbook(_) => "[Enter] Continue    [Esc] Leave",
        _ if beat.is_offer() => "[Enter] Buy    [Esc] Decline",
        _ => "[Enter] Continue",
    }
}
fn story_card(beat: StoryBeat, f: &Frame) -> (String, Node, TextFont, LineHeight) {
    if beat == StoryBeat::WaterJarOffer {
        let content = if f.tiny() {
            "WATER JAR\nEnter: Random gift (100G)\nHP, ATK, DEF or gold\nT: Fixed practice\nEsc: Leave"
        } else {
            "WATER JAR   Enter: Random gift (100G)\nHP, ATK, DEF or gold   |   T: Fixed practice   Esc: Leave"
        };
        return footer_card(content.into(), f);
    }
    let line = beat.dialogue();
    let prompt = prompt(beat);
    let tiny = f.tiny();
    let content = match (tiny, line.split_once('\n')) {
        // Keep a key with its action when the minimum window cannot fit both choices.
        (true, _) => format!("{line}\n{}", prompt.replace("    ", "\n")),
        (false, Some((speaker, body))) => format!("{speaker}    {prompt}\n{body}"),
        _ => format!("{line}\n{prompt}"),
    };
    footer_card(content, f)
}

fn practice_card(quote: PracticeQuote, f: &Frame) -> (String, Node, TextFont, LineHeight) {
    let t = quote.total().expect("constructed quote is bounded");
    let n = t.count;
    let each = PracticeQuote::PRICE;
    let (gold, hp, stat) = (t.gold, t.hp, t.stat);
    let content = if f.tiny() {
        format!(
            "Fixed practice x{n}\n{each}G each; {gold}G total\n+{hp} HP +{stat} ATK +{stat} DEF\nLeft/Right -1/+1\nDown/Up -5/+5\nEnter: Pay  Esc: Leave"
        )
    } else if f.footer.width() < 440. {
        format!(
            "Fixed practice x{n}: {each}G each\n{gold}G total: +{hp} HP +{stat} ATK +{stat} DEF\nLeft/Right -1/+1   Down/Up -5/+5\nEnter: Pay   Esc: Leave"
        )
    } else {
        format!(
            "Fixed practice x{n}: {each}G each, {gold}G total\n+{hp} HP   +{stat} ATK   +{stat} DEF\nLeft/Right -1/+1   Down/Up -5/+5   Enter: Pay   Esc: Leave"
        )
    };
    footer_card(content, f)
}

fn footer_card(content: String, f: &Frame) -> (String, Node, TextFont, LineHeight) {
    let rect = f.footer;
    let tiny = f.tiny();
    let metrics = f.dialogue_metrics();
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        bottom: px(f.size.y - rect.max.y),
        width: px(rect.width()),
        // On a minimum-height window only the active card borrows space above the
        // footer. Its intrinsic height keeps every line, without changing the camera.
        height: if tiny { Val::Auto } else { px(rect.height()) },
        padding: UiRect::axes(px(if tiny { 3. } else { 6. }), px(3.)),
        ..default()
    };
    (
        content,
        node,
        TextFont {
            font_size: FontSize::Px(if tiny { 10. } else { metrics.font }),
            ..default()
        },
        LineHeight::Px(if tiny { 11. } else { metrics.leading }),
    )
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
        let before = *self.shows_receipt;
        if fresh {
            *self.shows_receipt = true;
        } else if self.status.is_changed() || state != AppState::Playing {
            // A subsequent status (movement, save/load, another offer) replaces it
            // just as it replaces the normal size HUD receipt.
            *self.shows_receipt = false;
        }
        fresh || before != *self.shows_receipt
    }
}

type CardParts<'a> = (
    &'a mut Text,
    &'a mut Visibility,
    &'a mut Node,
    &'a mut TextFont,
    &'a mut LineHeight,
);

pub(super) fn sync_dialogue(
    state: Res<State<AppState>>,
    next: Res<NextState<AppState>>,
    frame: Res<Frame>,
    mut label: Query<CardParts, With<DialogueLabel>>,
    mut hud: Query<&mut Visibility, (With<HudRoot>, Without<DialogueLabel>)>,
    mut trade_ui: TradeUi,
) {
    let receipt_changed = trade_ui.read_receipt(*state.get());
    if !receipt_changed && !state.is_changed() && !next.is_changed() && !frame.is_changed() {
        return;
    }
    let Ok((mut text, mut visible, mut node, mut font, mut line)) = label.single_mut() else {
        return;
    };
    let scene = display_scene(*state.get(), &next);
    let trade = scene == AppState::Dialogue(StoryBeat::MysteriousTrade);
    let compact_trade = (trade || (scene == AppState::Playing && *trade_ui.shows_receipt))
        && (frame.size.x < 420. || frame.size.y < 300.);
    let compact_menu =
        scene == AppState::CampaignComplete && (frame.size.x < 300. || frame.size.y < 200.);
    if let Ok(mut ordinary) = hud.single_mut() {
        ordinary.set_if_neq(if compact_trade || compact_menu {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if let AppState::WaterPractice(quote) = scene {
        (**text, *node, *font, *line) = practice_card(quote, &frame);
    } else if let Some(beat) = spoken(scene) {
        (**text, *node, *font, *line) = story_card(beat, &frame);
    } else if trade || compact_trade || scene == AppState::CampaignComplete {
        *line = LineHeight::default();
        (*node, *font) = if compact_trade || compact_menu {
            compact_dialogue_layout()
        } else {
            modal_layout()
        };
        **text = if compact_trade {
            if trade {
                COMPACT_TRADE.into()
            } else {
                let receipt = trade_ui.status.0.replacen(", ", "\n", 1);
                format!("{TRADE_TITLE}\n{receipt}")
            }
        } else if trade {
            node.bottom = px(8.);
            format!(
                "{}\n[Enter] Trade    [Esc] Leave",
                StoryBeat::MysteriousTrade.dialogue()
            )
        } else {
            #[cfg(not(feature = "dev-tools"))]
            let save = "[F5] Save victory";
            #[cfg(feature = "dev-tools")]
            let save = "Saving disabled in dev build";
            let gap = if compact_menu {
                node.padding = UiRect::all(px(3.));
                font.font_size = FontSize::Px(10.);
                "\n"
            } else {
                "    "
            };
            format!(
                "TOWER OF THE SORCERER\nCampaign complete\n{save}{gap}[F9] Load game{gap}[N] New game"
            )
        };
    } else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    visible.set_if_neq(Visibility::Visible);
}

pub fn announce_game_over(mut status: ResMut<StatusMessage>) {
    status.0 = "You died. Press Esc to quit.".into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        state::app::StatesPlugin,
        window::{PrimaryWindow, WindowResolution},
    };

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
            .init_resource::<Frame>()
            .add_systems(PreUpdate, super::super::board_view::measure)
            .add_message::<MerchantTradeReceipt>()
            .init_resource::<StatusMessage>()
            .add_systems(Startup, spawn_hud)
            .add_systems(Update, sync_dialogue);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app
    }

    #[test]
    fn long_dialogue_and_choices_fit_with_the_real_default_font() {
        use bevy::{
            asset::AssetId,
            text::{
                ComputedTextBlock, DEFAULT_FONT_DATA, FontCx, LayoutCx, TextBounds, TextElement,
                TextPipeline, load_font_assets_into_font_collection,
            },
        };
        let mut assets = Assets::<Font>::default();
        assets
            .insert(
                AssetId::default(),
                Font::from_bytes(DEFAULT_FONT_DATA.to_vec()),
            )
            .unwrap();
        let mut world = World::new();
        world.insert_resource(assets);
        world.init_resource::<FontCx>();
        world
            .run_system_cached(load_font_assets_into_font_collection)
            .unwrap();
        let mut fonts = world.remove_resource::<FontCx>().unwrap();
        let assets = world.resource::<Assets<Font>>();
        let mut pipeline = TextPipeline::default();
        let mut context = LayoutCx::default();
        // Use Bevy's actual shaping/word breaking, without a height cap that could hide overflow.
        for (w, h) in [
            (960., 880.),
            (800., 800.),
            (480., 360.),
            (448., 356.),
            (180., 120.),
        ] {
            let frame = Frame::fit(Vec2::new(w, h), 1.).unwrap();
            let largest = (0..4).fold(PracticeQuote::FIRST, |q, _| {
                q.adjusted(crate::game::Direction::Up)
            });
            for scene in [
                StoryBeat::WaterJarOffer,
                StoryBeat::ReadinessHint,
                StoryBeat::CaptiveBoon,
                StoryBeat::HolyWaterGift,
                StoryBeat::Handbook(crate::game::HandbookCue::Instructions),
                StoryBeat::EarthquakeTip,
                StoryBeat::GoldenJarOffer,
                StoryBeat::NotepadClue(crate::game::NotepadElder::Symmetry),
                StoryBeat::NotepadClue(crate::game::NotepadElder::DiceSeal),
            ]
            .into_iter()
            .map(AppState::Dialogue)
            .chain([
                AppState::WaterPractice(PracticeQuote::FIRST),
                AppState::WaterPractice(largest),
            ]) {
                let (line, node, font, leading) = match scene {
                    AppState::WaterPractice(q) => practice_card(q, &frame),
                    AppState::Dialogue(b) => story_card(b, &frame),
                    _ => unreachable!(),
                };
                let Val::Px(pad) = node.padding.left else {
                    unreachable!()
                };
                let bounds = TextBounds {
                    width: Some(frame.footer.width() - 2. * pad),
                    height: None,
                };
                let mut block = ComputedTextBlock::default();
                pipeline
                    .update_buffer(
                        assets,
                        [(
                            Entity::PLACEHOLDER,
                            0,
                            TextElement::Text {
                                text: &line,
                                font: &font,
                                color: Color::WHITE,
                                line_height: leading,
                                letter_spacing: default(),
                            },
                        )]
                        .into_iter(),
                        default(),
                        default(),
                        bounds,
                        1.,
                        &mut block,
                        &mut fonts,
                        &mut context,
                        frame.size,
                        default(),
                    )
                    .unwrap();
                let shape = block.buffer();
                let capacity = if frame.tiny() {
                    frame.footer.max.y
                } else {
                    frame.footer.height()
                };
                assert!(
                    shape.width() > 0. && shape.width() <= bounds.width.unwrap() + 0.5,
                    "{scene:?} at {w}x{h}, width {}",
                    shape.width()
                );
                assert!(
                    shape.height() > 0. && shape.height() + 6. <= capacity,
                    "{scene:?} at {w}x{h}, height {} in {capacity}",
                    shape.height()
                );
            }
        }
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
            for view in [min, (480, 360), (480, 400), (800, 800), (960, 880), min] {
                resize(&mut app, view);
                let f = *app.world().resource::<Frame>();
                let world = app.world_mut();
                let n = world
                    .query_filtered::<&Node, With<DialogueLabel>>()
                    .single(world)
                    .unwrap();
                assert_eq!(n.bottom, px(f.size.y - f.footer.max.y));
                assert_eq!(n.width, px(f.footer.width()));
                assert_eq!(
                    n.height,
                    if f.tiny() {
                        Val::Auto
                    } else {
                        px(f.footer.height())
                    }
                );
                let (text, card, hud, _) = labels(&mut app);
                if f.tiny() {
                    assert!(text.ends_with("[Enter] Continue\n[Esc] Leave"));
                }
                for part in ["OLD MAN", body, "[Enter] Continue", "[Esc] Leave"] {
                    assert!(text.contains(part));
                }
                assert_eq!((card, hud), (Visibility::Visible, Visibility::Inherited));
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
                let (speaker, body) = beat.dialogue().split_once('\n').unwrap();
                assert!(
                    text.contains(speaker)
                        && text.contains(body)
                        && text.contains("[Enter] Continue")
                        && !text.contains("Esc")
                );
                assert_eq!((panel, hud), (Visibility::Visible, Visibility::Inherited));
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
        assert!(matches!(size, FontSize::Px(10.)));
    }
}
