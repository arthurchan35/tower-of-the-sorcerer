pub mod action;
pub mod combat;
pub mod floor;
pub mod stats;
pub mod tower;

use bevy::{ecs::system::SystemParam, prelude::*};

pub use action::{ActionResult, TurnRules, step_player};
pub use combat::{CombatOutcome, resolve_combat};
pub use floor::{
    Blocker, Direction, DoorColor, EnemyTile, Floor, GRID_SIZE, ItemKind, Stair, Tile, TilePos,
};
pub use stats::PlayerStats;
pub use tower::{Location, Tower};

use crate::app_state::AppState;
use crate::input::MoveIntent;

#[derive(Component)]
pub struct Player;

#[derive(Resource, Eq, PartialEq)]
pub struct CurrentFloor(pub i32);

#[derive(Message)]
pub struct TileCleared(pub TilePos);

#[derive(Default, Resource)]
pub struct StatusMessage(pub String);

#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GameSetup;

#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GameTurn;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        let tower = Tower::bundled().expect("invalid bundled tower");
        app.init_state::<AppState>()
            .insert_resource(CurrentFloor(tower.start.floor))
            .insert_resource(tower)
            .init_resource::<StatusMessage>()
            .add_message::<TileCleared>()
            .add_systems(Startup, setup_player.in_set(GameSetup))
            .add_systems(
                Update,
                advance_turn
                    .in_set(GameTurn)
                    .after(crate::input::keyboard_to_move_intent)
                    .run_if(in_state(AppState::Playing)),
            );
    }
}

fn setup_player(mut commands: Commands, tower: Res<Tower>, mut status: ResMut<StatusMessage>) {
    commands.spawn((Player, PlayerStats::default(), tower.start.at));
    status.0 = format!("Floor {} — find the stairs.", tower.start.floor);
}

#[derive(SystemParam)]
struct TurnFeedback<'w> {
    status: ResMut<'w, StatusMessage>,
    cleared: MessageWriter<'w, TileCleared>,
}

fn advance_turn(
    mut intents: MessageReader<MoveIntent>,
    mut tower: ResMut<Tower>,
    mut current: ResMut<CurrentFloor>,
    mut feedback: TurnFeedback,
    #[cfg(feature = "dev-tools")] tools: Option<Res<crate::dev_tools::DevTools>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut player_q: Query<(&mut TilePos, &mut PlayerStats), With<Player>>,
) {
    if intents.is_empty() {
        return;
    }
    let Ok((mut pos, mut stats)) = player_q.single_mut() else {
        return;
    };
    let mut location = Location {
        floor: current.0,
        at: *pos,
    };
    let mut next_stats = *stats;
    #[cfg(feature = "dev-tools")]
    let rules = tools.map_or(TurnRules::STANDARD, |tools| tools.0);
    #[cfg(not(feature = "dev-tools"))]
    let rules = TurnRules::STANDARD;
    for intent in intents.read() {
        let result = step_player(&mut tower, &mut next_stats, &mut location, intent.0, rules);
        feedback.status.0 = describe(&result);
        match result {
            ActionResult::OpenedDoor { at, .. }
            | ActionResult::PickedUp { at, .. }
            | ActionResult::Fought {
                at,
                outcome: CombatOutcome::PlayerWins { .. },
            } => {
                feedback.cleared.write(TileCleared(at));
            }
            ActionResult::ChangedFloor { .. } => break,
            _ => {}
        }
        if next_stats.health <= 0 {
            next_state.set(AppState::GameOver);
            break;
        }
    }
    // Do not send buffered old-floor input to the new floor on the next frame.
    intents.clear();
    current.set_if_neq(CurrentFloor(location.floor));
    pos.set_if_neq(location.at);
    stats.set_if_neq(next_stats);
}

fn describe(result: &ActionResult) -> String {
    match result {
        ActionResult::Moved { to } => format!("Moved to ({}, {}).", to.col, to.row),
        ActionResult::Bumped => "Blocked.".into(),
        ActionResult::OpenedDoor { at, color } => {
            format!("Opened {color:?} door at ({}, {}).", at.col, at.row)
        }
        ActionResult::LockedDoor { color } => format!("Need a {color:?} key."),
        ActionResult::PickedUp { at, item } => {
            format!("Picked up {item:?} at ({}, {}).", at.col, at.row)
        }
        ActionResult::ChangedFloor { to } => format!("Entered floor {}.", to.floor),
        ActionResult::UnlinkedStair { stair: Stair::Up } => {
            "The next floor is not available yet.".into()
        }
        ActionResult::UnlinkedStair { stair: Stair::Down } => {
            "There is no way down here yet.".into()
        }
        ActionResult::BlockedBy { blocker } => match blocker {
            Blocker::IronDoor => "The iron door is shut.",
            Blocker::Thief => "The thief blocks the way.",
            Blocker::OldMan => "The old man blocks the way.",
            Blocker::Merchant => "The merchant blocks the way.",
        }
        .into(),
        ActionResult::Fought { at, outcome } => match outcome {
            CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } => format!(
                "Won at ({}, {}): -{hp_lost} HP, +{gold_gained} gold.",
                at.col, at.row
            ),
            CombatOutcome::Impossible => "Cannot damage that monster.".into(),
            CombatOutcome::PlayerDies { hp_needed } => {
                format!("That fight would kill you (need +{hp_needed} HP).")
            }
        },
    }
}
