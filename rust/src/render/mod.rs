mod ambush;
pub mod animation;
pub(crate) mod board_view;
mod dragon_gate;
mod handbook;
mod melee;
pub use melee::MeleePresentationPlugin;
pub mod hud;
mod notepad;
pub mod sprite_catalog;
pub mod tiles;
mod tunnel;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::game::{CurrentFloor, GameSetup, GameTurn, NotepadElder, story::StoryBeat};

/// Side length of one rendered tile in pixels. Source spritesheets are 32 px;
/// 64 keeps the scaling at an integer multiple (2×) for crisp pixel art when
/// `ImagePlugin::default_nearest()` is enabled in `main.rs`.
pub const TILE_PX: f32 = 64.0;

/// System set every render-side startup system runs in. The atlas-loading
/// system is in this set, so every other render setup system can `.after()`
/// the set and depend on `SpriteCatalog` being available.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RenderSetup;

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<board_view::Frame>()
            .init_resource::<hud::InventoryView>()
            .add_systems(PreUpdate, board_view::measure);
        app.add_systems(
            Startup,
            (
                sprite_catalog::load_sprite_catalog
                    .in_set(RenderSetup)
                    .after(GameSetup),
                tiles::spawn_board,
                tiles::outfit_player.after(RenderSetup),
                hud::spawn_hud,
            ),
        )
        .add_systems(
            Update,
            (
                tiles::sync_floor_tiles,
                tunnel::present
                    .after(tiles::sync_floor_tiles)
                    .run_if(in_state(AppState::TunnelMotion)),
                animation::present_thief.run_if(
                    resource_changed::<crate::game::Tower>
                        .or_eager(resource_changed::<CurrentFloor>),
                ),
                animation::present_vampire_gates.after(tiles::sync_floor_tiles),
                dragon_gate::present.after(tiles::sync_floor_tiles),
                ambush::present.after(tiles::sync_floor_tiles).run_if(
                    resource_changed::<crate::game::Tower>
                        .or_eager(resource_changed::<CurrentFloor>),
                ),
                animation::present_finale
                    .after(tiles::sync_floor_tiles)
                    .run_if(
                        resource_changed::<crate::game::Tower>
                            .or_eager(resource_changed::<CurrentFloor>)
                            .or_eager(resource_changed::<State<AppState>>),
                    ),
                animation::present_bats
                    .after(tiles::sync_floor_tiles)
                    .run_if(in_state(AppState::VampireFormation)),
                animation::present_farewell
                    .after(tiles::sync_floor_tiles)
                    .run_if(
                        resource_changed::<crate::game::Tower>
                            .or_eager(resource_changed::<CurrentFloor>)
                            .or_eager(resource_changed::<State<AppState>>),
                    ),
                animation::present_knight
                    .after(tiles::sync_floor_tiles)
                    .run_if(
                        resource_changed::<crate::game::Tower>
                            .or_eager(resource_changed::<CurrentFloor>)
                            .or_eager(resource_changed::<State<AppState>>),
                    ),
                animation::present_retreat.after(tiles::sync_floor_tiles),
                animation::present_charge
                    .after(tiles::sync_floor_tiles)
                    .run_if(in_state(AppState::GauntletCharge)),
                (
                    animation::snap_player
                        .run_if(resource_changed::<CurrentFloor>.or_eager(melee::first_beat)),
                    animation::start_player_walk
                        .run_if(not(resource_changed::<CurrentFloor>))
                        .run_if(not(crate::game::melee::active)),
                )
                    .before(animation::tick_player_walk),
                animation::tick_player_walk,
                animation::animate_sprites.after(animation::tick_player_walk),
                (hud::sync_values, hud::show_drawer).chain(),
                hud::portraits
                    .after(tiles::sync_floor_tiles)
                    .after(animation::animate_sprites),
                hud::apply_layout,
                hud::sync_status,
                hud::sync_dialogue,
            )
                .after(GameTurn),
        )
        .add_systems(Update, board_view::fit_camera)
        .add_systems(OnEnter(AppState::Notepad), notepad::open)
        .add_systems(
            OnEnter(AppState::Dialogue(StoryBeat::EarlyYellowKeyTip)),
            notepad::open,
        )
        .add_systems(
            OnEnter(AppState::Dialogue(StoryBeat::EarlyBlueKeyTip)),
            notepad::open,
        )
        .add_systems(
            Update,
            notepad::fit
                .after(GameTurn)
                .run_if(|state: Res<State<AppState>>| {
                    *state.get() == AppState::Notepad || notepad::is_advice(state.get())
                }),
        )
        .add_systems(OnEnter(AppState::Handbook), handbook::open)
        .add_systems(
            Update,
            handbook::sync_page
                .after(GameTurn)
                .run_if(in_state(AppState::Handbook)),
        )
        .add_systems(OnEnter(AppState::GameOver), hud::announce_game_over);
        // Elders and thieves use the same responsive dialogue panel.
        for beat in crate::game::captain::ThiefCue::ALL
            .map(|c| c.beat())
            .into_iter()
            .chain(crate::game::UpperThiefCue::ALL.map(|c| c.beat()))
            .chain(crate::game::LetterThiefCue::ALL.map(|c| c.beat()))
            .chain([StoryBeat::FindLetters])
            .chain(NotepadElder::ALL.map(StoryBeat::NotepadClue))
        {
            app.add_systems(OnEnter(AppState::Dialogue(beat)), notepad::open);
        }
    }
}
