//! Presentation of the current turn. No inventory actions, combat rules or persisted state live here.
use super::{EquipmentLabel, HudRoot, StatsLabel, StatusLabel};
use crate::{
    app_state::AppState,
    game::{CurrentFloor, Player, PlayerStats, StatusMessage, TilePos, Tower, melee::Playback},
    render::{board_view::Frame, handbook::wrap, tiles::TileSprite},
};
use bevy::{ecs::system::SystemParam, prelude::*, text::LineHeight};

const SURFACE: Color = Color::srgb(0.082, 0.084, 0.112);
const ACCENT: Color = Color::srgb(0.98, 0.82, 0.51);
const INK: Color = Color::srgb(0.96, 0.95, 0.90);
const QUIET: Color = Color::srgb(0.76, 0.78, 0.82);
const PAGE_ROWS: usize = 7; // One page of stats; following pages contain only owned gear.

#[derive(Component, Clone, Copy)]
pub(in crate::render) enum Part {
    Pane(usize),
    Image,
    Hp,
    Rail,
    Heading,
    Stats,
    Gear,
    Status,
    Drawer,
}
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum PaneHp {
    Hero,
    Foe,
}
#[derive(Component)]
pub(in crate::render) struct Portrait(PaneHp);
#[derive(Component)]
pub(in crate::render) struct Drawer;
#[derive(Component)]
pub(in crate::render) struct KeyRow(usize);

/// Only the native HUD opts in. An embedded/headless input plugin needs no window or inventory UI.
#[derive(Resource, Default)]
pub(crate) struct InventoryView {
    page: Option<usize>,
    rows: Vec<String>,
    claimed: bool,
}
impl InventoryView {
    pub(crate) fn handle(
        view: &mut ResMut<Self>,
        compact: bool,
        stable: bool,
        keys: &ButtonInput<KeyCode>,
    ) -> bool {
        let old = (view.page, view.claimed);
        let claimed = view
            .bypass_change_detection()
            .navigate(compact, stable, keys);
        if old != (view.page, view.claimed) {
            view.set_changed();
        }
        claimed
    }
    fn navigate(&mut self, compact: bool, stable: bool, keys: &ButtonInput<KeyCode>) -> bool {
        let was_open = self.page.is_some();
        let checkpoint = keys.just_pressed(KeyCode::F5) || keys.just_pressed(KeyCode::F9);
        self.claimed = false;
        if !compact || !stable || checkpoint {
            self.page = None;
            // A direction on the same edge that dismisses a page cannot become a turn.
            self.claimed = was_open;
            return self.claimed;
        }
        if keys.just_pressed(KeyCode::Escape) && was_open {
            self.page = None;
            self.claimed = true;
        } else if keys.just_pressed(KeyCode::Tab) {
            let n = self.page.map_or(0, |p| p + 1);
            self.page = (n < self.rows.len().div_ceil(PAGE_ROWS)).then_some(n);
            self.claimed = true;
        } else {
            self.claimed = was_open;
        }
        self.claimed
    }
    #[cfg(feature = "dev-tools")]
    pub(crate) fn allows_tools(view: Option<Res<Self>>) -> bool {
        !view.is_some_and(|v| v.claimed)
    }
}

fn label(text: &str, part: Part, color: Color) -> impl Bundle {
    (
        part,
        Text::new(text),
        TextFont::default(),
        LineHeight::default(),
        TextLayout::no_wrap(),
        TextColor(color),
    )
}

pub(super) fn spawn(commands: &mut Commands) {
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                ..default()
            },
            Visibility::Inherited,
        ))
        .with_children(|root| {
            for (i, side) in [PaneHp::Hero, PaneHp::Foe].into_iter().enumerate() {
                root.spawn((
                    Part::Pane(i),
                    Node::default(),
                    BackgroundColor(SURFACE),
                    BorderColor::all(if i == 0 {
                        Color::srgb(0.33, 0.46, 0.43)
                    } else {
                        Color::srgb(0.49, 0.35, 0.33)
                    }),
                ))
                .with_children(|pane| {
                    pane.spawn((
                        Part::Image,
                        Portrait(side),
                        ImageNode::default(),
                        Visibility::Hidden,
                    ));
                    pane.spawn((side, label("", Part::Hp, INK)));
                });
            }
            root.spawn((Part::Rail, Node::default(), BackgroundColor(SURFACE)))
                .with_children(|rail| {
                    rail.spawn(label("STATUS", Part::Heading, ACCENT));
                    rail.spawn((StatsLabel, label("", Part::Stats, INK)));
                    for (index, color) in [
                        Color::srgb(0.98, 0.84, 0.50),
                        Color::srgb(0.64, 0.82, 1.0),
                        Color::srgb(1.0, 0.68, 0.64),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        rail.spawn((KeyRow(index), label("", Part::Stats, color)));
                    }
                    rail.spawn(label("EQUIPMENT / ITEMS", Part::Heading, ACCENT));
                    rail.spawn((EquipmentLabel, label("", Part::Gear, INK)));
                });
            root.spawn((StatusLabel, label("", Part::Status, QUIET)));
            root.spawn((
                Drawer,
                label("", Part::Drawer, INK),
                BackgroundColor(SURFACE),
                GlobalZIndex(12),
                Visibility::Hidden,
            ));
        });
}

fn position(rect: Rect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        top: px(rect.min.y),
        width: px(rect.width()),
        height: px(rect.height()),
        ..default()
    }
}
fn metrics(f: &Frame, part: Part) -> (f32, f32) {
    match part {
        Part::Hp => {
            if f.tiny() {
                (9., 10.)
            } else if f.large {
                (20., 23.)
            } else if f.panes[0].width() < 144. {
                // At the full-rail threshold a seven-digit HP value still needs its inner padding.
                (13., 16.)
            } else {
                (15., 17.)
            }
        }
        Part::Heading => {
            if f.large {
                (15., 20.)
            } else {
                (11., 13.)
            }
        }
        Part::Stats => {
            if f.large {
                (19., 22.)
            } else {
                (13., 14.)
            }
        }
        Part::Gear => {
            if f.large {
                (16., 19.)
            } else {
                (12., 12.5)
            }
        }
        Part::Status => {
            if f.tiny() {
                (9., 10.)
            } else if f.large {
                (15., 18.)
            } else {
                (12., 14.)
            }
        }
        Part::Drawer => (10.5, 11.5),
        _ => (0., 0.),
    }
}
type LayoutNodes<'a> = (
    &'a Part,
    &'a mut Node,
    Option<&'a mut TextFont>,
    Option<&'a mut LineHeight>,
);
pub(in crate::render) fn apply_layout(f: Res<Frame>, mut q: Query<LayoutNodes>) {
    if !f.is_changed() {
        return;
    }
    for (&part, mut node, font, line) in &mut q {
        let (size, leading) = metrics(&f, part);
        if let Some(mut font) = font {
            font.font_size = FontSize::Px(size);
        }
        if let Some(mut line) = line {
            *line = LineHeight::Px(leading);
        }
        *node = match part {
            Part::Pane(i) => Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(if f.tiny() { 2. } else { 6. }),
                padding: UiRect::horizontal(px(if f.tiny() { 2. } else { 6. })),
                border: UiRect::all(px(1.)),
                ..position(f.panes[i])
            },
            Part::Image => {
                let side = if f.tiny() {
                    14.
                } else if f.large {
                    48.
                } else {
                    32.
                };
                Node {
                    width: px(side),
                    height: px(side),
                    flex_shrink: 0.,
                    ..default()
                }
            }
            Part::Rail => Node {
                display: if f.compact {
                    Display::None
                } else {
                    Display::Flex
                },
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(6.), px(4.)),
                ..position(f.rail)
            },
            Part::Status => position(f.footer),
            Part::Drawer => Node {
                position_type: PositionType::Absolute,
                left: px(3.),
                right: px(3.),
                top: px(3.),
                bottom: px(3.),
                padding: UiRect::all(px(4.)),
                ..default()
            },
            _ => Node {
                flex_shrink: 0.,
                ..default()
            },
        };
    }
}

type KeyOnly = (Without<StatsLabel>, Without<EquipmentLabel>);
#[derive(SystemParam)]
pub(in crate::render) struct RailLabels<'w, 's> {
    stats: Query<'w, 's, &'static mut Text, With<StatsLabel>>,
    gear: Query<'w, 's, &'static mut Text, (With<EquipmentLabel>, Without<StatsLabel>)>,
    keys: Query<'w, 's, (&'static KeyRow, &'static mut Text), KeyOnly>,
}
pub(in crate::render) fn sync_values(
    current: Res<CurrentFloor>,
    tower: Res<Tower>,
    player: Query<Ref<PlayerStats>, With<Player>>,
    playback: Option<Res<Playback>>,
    mut view: ResMut<InventoryView>,
    mut labels: RailLabels,
) {
    let Ok(p) = player.single() else { return };
    // A winning turn already committed gold and HP. Keep the rail's previous snapshot through the last visible strike.
    if playback.as_ref().is_some_and(|b| b.0.is_some())
        || (!current.is_changed()
            && !tower.is_changed()
            && !p.is_changed()
            && !playback.is_some_and(|b| b.is_changed()))
    {
        return;
    }
    let numbers = [
        format!("Floor {}", current.0),
        format!("ATK   {}", p.attack),
        format!("DEF   {}", p.defense),
        format!("Gold  {}", p.gold),
        format!("Key Y {}", p.yellow_keys),
        format!("Key B {}", p.blue_keys),
        format!("Key R {}", p.red_keys),
    ];
    let held = [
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
        tower.has_master_key().then_some("Master Key [Y]"),
        tower.has_earthquake().then_some("Earthquake [E]"),
        tower.has_flyer().then_some("Up Flyer [U]"),
        tower.has_down_flyer().then_some("Down Flyer [J]"),
        p.has_pickaxe.then_some("Pickaxe [P]"),
        p.has_bomb.then_some("Bomb [B]"),
        p.has_holy_water.then_some("Holy Water [H]"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let rows = numbers
        .iter()
        .map(String::as_str)
        .chain(held.iter().copied())
        .map(str::to_owned)
        .collect();
    if view.rows != rows {
        view.rows = rows;
    }
    if let Ok(mut label) = labels.stats.single_mut() {
        label.set_if_neq(Text::new(numbers[..4].join("\n")));
    }
    for (row, mut label) in &mut labels.keys {
        label.set_if_neq(Text::new(numbers[4 + row.0].clone()));
    }
    if let Ok(mut label) = labels.gear.single_mut() {
        label.set_if_neq(Text::new(held.join("\n")));
    }
}

pub(in crate::render) fn show_drawer(
    view: Res<InventoryView>,
    mut q: Query<(&mut Text, &mut Visibility), With<Drawer>>,
) {
    if !view.is_changed() {
        return;
    }
    if let Ok((mut t, mut v)) = q.single_mut() {
        if let Some(p) = view.page
            && let Some(rows) = view.rows.chunks(PAGE_ROWS).nth(p)
        {
            let pages = view.rows.len().div_ceil(PAGE_ROWS);
            let controls = if p + 1 == pages {
                "Tab/Esc: close"
            } else {
                "Tab: next   Esc: close"
            };
            t.set_if_neq(Text::new(format!(
                "INVENTORY  {}/{}\n{}\n{controls}",
                p + 1,
                pages,
                rows.join("\n")
            )));
            v.set_if_neq(Visibility::Inherited);
        } else {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}

pub(in crate::render) fn portraits(
    hero: Query<(Ref<PlayerStats>, &Sprite), With<Player>>,
    tiles: Query<(&TilePos, &Sprite), With<TileSprite>>,
    knight: Query<&Sprite, With<crate::render::animation::PassingKnight>>,
    playback: Option<Res<Playback>>,
    current: Res<CurrentFloor>,
    mut images: Query<(&Portrait, &mut ImageNode, &mut Visibility)>,
    mut labels: Query<(&PaneHp, &mut Text)>,
) {
    let Ok((stats, hero)) = hero.single() else {
        return;
    };
    let active = playback
        .as_ref()
        .and_then(|p| p.0.as_ref())
        .filter(|b| b.enemy.floor == current.0);
    let hp = active.map(|b| b.displayed_hp());
    let foe = active.and_then(|b| {
        if b.passing_knight() {
            return knight.single().ok();
        }
        tiles
            .iter()
            .find(|(at, _)| **at == b.enemy.at)
            .map(|(_, s)| s)
    });
    for (p, mut im, mut v) in &mut images {
        if let Some(s) = match p.0 {
            PaneHp::Hero => Some(hero),
            PaneHp::Foe => foe,
        } {
            if im.image != s.image
                || im.texture_atlas != s.texture_atlas
                || im.color != s.color
                || im.rect != s.rect
                || im.flip_x != s.flip_x
                || im.flip_y != s.flip_y
            {
                im.image = s.image.clone();
                im.texture_atlas = s.texture_atlas.clone();
                im.color = s.color;
                im.rect = s.rect;
                im.flip_x = s.flip_x;
                im.flip_y = s.flip_y;
            }
            v.set_if_neq(Visibility::Inherited);
        } else {
            v.set_if_neq(Visibility::Hidden);
        }
    }
    if !stats.is_changed()
        && !current.is_changed()
        && !playback.as_ref().is_some_and(|p| p.is_changed())
    {
        return;
    }
    for (side, mut label) in &mut labels {
        let text = match side {
            PaneHp::Hero => format!("HERO\nHP {}", hp.map_or(stats.health, |(h, _)| h)),
            PaneHp::Foe => hp.map_or_else(String::new, |(_, f)| format!("FOE\nHP {f}")),
        };
        label.set_if_neq(Text::new(text));
    }
}

fn bounded(text: &str, columns: usize, lines: usize) -> String {
    let all = wrap(text, columns);
    let mut chunks = all.lines();
    let mut visible = chunks.by_ref().take(lines).collect::<Vec<_>>().join("\n");
    if chunks.next().is_some() {
        let end = visible.rsplit('\n').next().unwrap_or("").chars().count();
        for _ in 0..(end + 3).saturating_sub(columns) {
            visible.pop();
        }
        visible.push_str("...");
    }
    visible
}
pub(in crate::render) fn sync_status(
    status: Res<StatusMessage>,
    state: Res<State<AppState>>,
    next: Res<NextState<AppState>>,
    frame: Res<Frame>,
    playback: Option<Res<Playback>>,
    mut q: Query<(&mut Text, &mut Visibility), With<StatusLabel>>,
) {
    if !status.is_changed()
        && !state.is_changed()
        && !next.is_changed()
        && !frame.is_changed()
        && !playback.as_ref().is_some_and(|p| p.is_changed())
    {
        return;
    }
    let Ok((mut text, mut v)) = q.single_mut() else {
        return;
    };
    let (font, leading) = metrics(&frame, Part::Status);
    let cols = ((frame.footer.width() - 2.) / (font * 0.62))
        .floor()
        .max(1.) as usize;
    let lines = (frame.footer.height() / leading).floor().max(1.) as usize;
    let active = playback.as_ref().and_then(|p| p.0.as_ref());
    let content = if let Some(b) = active {
        let line = match b.strike() {
            None if frame.compact => "Ready  Enter:skip".into(),
            None => "Ready    [Enter] Finish".into(),
            Some(hit) => {
                let who = if hit.hero_attacks { "Hero" } else { "Foe" };
                if frame.compact {
                    format!("{who} hits {} Enter:skip", -hit.damage)
                } else {
                    format!(
                        "{who} hits {}: {}    [Enter] Finish",
                        if hit.hero_attacks { "foe" } else { "hero" },
                        -hit.damage
                    )
                }
            }
        };
        if b.slot_error {
            format!("{line}\n{}", status.0)
        } else {
            line
        }
    } else if frame.compact
        && *state.get() == AppState::Playing
        && matches!(*next, NextState::Unchanged)
    {
        format!(
            "{}\nTab: inventory",
            bounded(&status.0, cols, lines.saturating_sub(1).max(1))
        )
    } else {
        status.0.clone()
    };
    text.set_if_neq(Text::new(bounded(&content, cols, lines)));
    let scene = super::display_scene(*state.get(), &next);
    let silent = super::spoken(scene).is_some()
        || matches!(scene, AppState::WaterPractice(_))
        || matches!(
            state.get(),
            AppState::FinaleReveal | AppState::AmbushMotion | AppState::TunnelMotion
        )
        || matches!(*next, NextState::Pending(AppState::TunnelMotion));
    v.set_if_neq(if silent {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pure_full_capacity_rail_fits_even_when_rows_are_not_coheld_in_play() {
        // Pure capacity vector, not a save or a claim that all these items can coexist.
        let headings = ["STATUS", "EQUIPMENT / ITEMS"];
        let stats = [
            "Floor 50",
            "ATK   1000000",
            "DEF   999999",
            "Gold  1000000",
            "Key Y 1000000",
            "Key B 999999",
            "Key R 1000000",
        ];
        let items = [
            "Lucky Coin",
            "Sacred Sword",
            "Sacred Shield",
            "Cross",
            "Dragon Dagger",
            "Freeze Charm [F]",
            "Handbook [K]",
            "Notepad [N]",
            "Scepter [PgUp/Dn]",
            "Mirror [M]",
            "Earthquake [E]",
            "Up Flyer [U]",
            "Down Flyer [J]",
            "Pickaxe [P]",
            "Bomb [B]",
            "Holy Water [H]",
        ];
        for (w, h) in [(448., 356.), (480., 360.), (680., 540.), (800., 800.)] {
            let f = Frame::fit(Vec2::new(w, h), 1.).unwrap();
            let (hp, _) = metrics(&f, Part::Hp);
            let reserved = if f.large { 68. } else { 52. };
            assert!("HP 1000000".len() as f32 * hp * 0.62 <= f.panes[0].width() - reserved);
            let mut height = 0.;
            for (part, labels) in [
                (Part::Heading, headings.as_slice()),
                (Part::Stats, stats.as_slice()),
                (Part::Gear, items.as_slice()),
            ] {
                let (font, leading) = metrics(&f, part);
                for label in labels {
                    assert!(
                        label.len() as f32 * font * 0.62 <= f.rail.width() - 12.,
                        "{label} at {w}x{h}"
                    );
                    height += leading;
                }
            }
            assert!(height <= f.rail.height() - 8.);
        }
        let f = Frame::fit(Vec2::new(180., 120.), 1.).unwrap();
        let (font, _) = metrics(&f, Part::Hp);
        assert!("HP 1000000".len() as f32 * font * 0.62 < f.panes[0].width() - 22.);
        let joined = stats.iter().chain(items.iter()).collect::<Vec<_>>();
        let (font, leading) = metrics(&f, Part::Drawer);
        let pages = joined.chunks(PAGE_ROWS);
        assert_eq!(pages.len(), 4);
        for page in pages {
            assert!((2 + page.len()) as f32 * leading <= f.size.y - 14.);
            assert!(
                page.iter()
                    .all(|text| text.len() as f32 * font * 0.62 <= f.size.x - 14.)
            );
        }
    }
}
