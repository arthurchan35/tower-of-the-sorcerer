//! The F3 old man owns the only book. Opening it is a read, not a turn.
use std::collections::BTreeMap;

use bevy::prelude::*;

use super::{
    ActionResult, CombatOutcome, CurrentFloor, EnemyTile, Floor, Location, Player, PlayerStats,
    Tile, TilePos, Tower, TurnRules, combat,
    story::{Confirmation, StoryBeat},
};
use crate::{app_state::AppState, input::TurnIntent};

pub(super) const GIVER: Location = Location {
    floor: 3,
    at: TilePos { col: 10, row: 7 },
};
pub(super) const ACTOR: Tile = Tile::Story(StoryBeat::Handbook(Cue::Gift));

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Cue {
    Gift,
    Instructions,
    Farewell,
}

impl Cue {
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Gift => "OLD MAN\nThis Monster Handbook is for you.",
            Self::Instructions => {
                "OLD MAN\nIt shows the enemies on your current floor. Press K to read it."
            }
            Self::Farewell => "OLD MAN\nGood luck!",
        }
    }
}

fn ordinary_contact(tower: &Tower, hero: Location, rules: TurnRules) -> bool {
    !rules.invulnerable
        && !rules.no_clip
        && hero.floor == GIVER.floor
        && hero.at.in_bounds()
        && hero.at.col.abs_diff(GIVER.at.col) + hero.at.row.abs_diff(GIVER.at.row) == 1
        && tower.floor(GIVER.floor).get(GIVER.at) == Some(&ACTOR)
        && tower.prison.escaped(tower)
        && tower.handbook_berths().any(|at| at == hero)
}

pub(super) fn speak(tower: &mut Tower, hero: Location, rules: TurnRules) -> ActionResult {
    if !ordinary_contact(tower, hero, rules) {
        return ActionResult::Bumped;
    }
    tower.handbook_cue = Some(Cue::Gift);
    ActionResult::Dialogue(StoryBeat::Handbook(Cue::Gift))
}

pub(super) fn confirm(
    tower: &mut Tower,
    hero: Location,
    cue: Cue,
    rules: TurnRules,
) -> Option<Confirmation> {
    if tower.handbook_cue != Some(cue) || !ordinary_contact(tower, hero, rules) {
        return None;
    }
    tower.handbook_cue = match cue {
        Cue::Gift => Some(Cue::Instructions),
        Cue::Instructions => Some(Cue::Farewell),
        Cue::Farewell => None,
    };
    let next = tower.handbook_cue.map(StoryBeat::Handbook);
    let (changes, status) = if next.is_none() {
        // No loose item or second ownership flag. Removing this giver is the receipt.
        tower.clear(GIVER);
        (
            vec![GIVER],
            "Received the Monster Handbook. Press K to read it.",
        )
    } else {
        (vec![], "The old man speaks.")
    };
    Some(Confirmation {
        next,
        changes,
        status: status.into(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    Survive(i32),
    Lethal(i64),
    Impossible,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: String,
    pub enemy: EnemyTile,
    pub count: usize,
    pub gold: i32,
    pub loss: Loss,
}

fn roster(board: &Floor, player: &PlayerStats, name: impl Fn(u32) -> Option<String>) -> Vec<Entry> {
    let mut groups = BTreeMap::new();
    for (_, tile) in board.iter() {
        if let Tile::Enemy(enemy) = tile {
            let s = enemy.stats;
            let (_, n) = groups
                .entry((enemy.id, s.health, s.attack, s.defense, s.gold))
                .or_insert((*enemy, 0));
            *n += 1;
        }
    }
    groups
        .into_values()
        .map(|(enemy, count)| {
            let loss = match combat::resolve_combat(player, &enemy, TurnRules::STANDARD) {
                CombatOutcome::PlayerWins { hp_lost, .. } => Loss::Survive(hp_lost),
                CombatOutcome::PlayerDies { hp_needed } => {
                    Loss::Lethal(i64::from(player.health) + i64::from(hp_needed) - 1)
                }
                CombatOutcome::Impossible => Loss::Impossible,
            };
            Entry {
                name: name(enemy.id).unwrap_or_else(|| format!("Enemy #{}", enemy.id)),
                enemy,
                count,
                gold: combat::gold_reward(player, &enemy),
                loss,
            }
        })
        .collect()
}

#[derive(Resource, Default)]
pub(crate) struct Book {
    pub floor: i32,
    entries: Vec<Entry>,
}

impl Book {
    pub(crate) fn open(tower: &Tower, floor: i32, stats: &PlayerStats) -> Self {
        Self {
            floor,
            entries: roster(tower.floor(floor), stats, |id| {
                tower.enemy_names.get(&id).cloned()
            }),
        }
    }
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

#[derive(Message, Clone, Copy)]
pub(crate) enum BookInput {
    OpenHandbook,
    OpenNotepad,
    Close,
    Previous,
    Next,
}

#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ReadingControls;

pub(crate) struct HandbookPlugin;
impl Plugin for HandbookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Book>()
            .add_systems(Update, apply.in_set(ReadingControls))
            .add_systems(OnExit(AppState::Handbook), |mut book: ResMut<Book>| {
                *book = Book::default()
            });
    }
}

/// Checkpoints and developer toggles respect the frame that opens or closes either reader.
pub(crate) fn modal(state: Res<State<AppState>>, next: Res<NextState<AppState>>) -> bool {
    matches!(state.get(), AppState::Handbook | AppState::Notepad)
        || matches!(
            *next,
            NextState::Pending(AppState::Handbook | AppState::Notepad)
        )
}

fn apply(
    mut input: MessageReader<BookInput>,
    mut turns: ResMut<Messages<TurnIntent>>,
    state: (Res<State<AppState>>, ResMut<NextState<AppState>>),
    mut book: ResMut<Book>,
    location: (Res<Tower>, Res<CurrentFloor>),
    melee: Option<Res<super::melee::Playback>>,
    player: Query<&PlayerStats, With<Player>>,
) {
    let (state, mut next) = state;
    let (tower, floor) = location;
    let command = input.read().next().copied();
    input.clear(); // a state boundary accepts at most one modal command
    if tower.tunnel.is_some() || super::melee::active(melee) {
        return;
    }
    match state.get() {
        AppState::Playing
            if matches!(command, Some(BookInput::OpenHandbook))
                && matches!(*next, NextState::Unchanged)
                && tower.has_handbook() =>
        {
            let Ok(stats) = player.single() else {
                return;
            };
            turns.clear();
            *book = Book::open(&tower, floor.0, stats);
            next.set(AppState::Handbook);
        }
        AppState::Playing
            if matches!(command, Some(BookInput::OpenNotepad))
                && matches!(*next, NextState::Unchanged)
                && tower.has_notepad() =>
        {
            turns.clear();
            next.set(AppState::Notepad);
        }
        AppState::Handbook | AppState::Notepad => {
            turns.clear();
            if matches!(command, Some(BookInput::Close)) {
                next.set(AppState::Playing);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::EnemyStats, game::Blocker};

    #[test]
    fn roster_is_stably_grouped_by_effective_stats_excludes_placeholders_and_prices_actual_gear() {
        let mut floor = Floor::default();
        let base = EnemyStats {
            health: 42,
            attack: 10,
            defense: 20,
            gold: 5,
        };
        let enemy = |id| EnemyTile { id, stats: base };
        let p = PlayerStats {
            health: 25,
            attack: 30,
            defense: 0,
            has_cross: true,
            has_dragon_dagger: true,
            has_lucky_coin: true,
            ..PlayerStats::default()
        };
        for (x, tile) in [
            Tile::Enemy(enemy(23)),
            Tile::ConcealedEnemy(enemy(27)),
            Tile::Blocker(Blocker::DormantEnemy(31)),
            Tile::Enemy(enemy(12)),
            Tile::Enemy(enemy(12)),
            Tile::Enemy(EnemyTile {
                id: 12,
                stats: EnemyStats {
                    defense: 30,
                    ..base
                },
            }),
            Tile::Enemy(enemy(99)),
        ]
        .into_iter()
        .enumerate()
        {
            floor.set([x as i32, 0].into(), tile);
        }
        let rows = roster(&floor, &p, |id| (id == 12).then(|| "Orc".into()));
        let values: Vec<_> = rows
            .iter()
            .map(|e| (e.enemy.id, e.count, e.gold, e.loss))
            .collect();
        assert_eq!(
            values,
            [
                (12, 2, 10, Loss::Survive(20)),
                (12, 1, 10, Loss::Impossible),
                (23, 1, 10, Loss::Survive(20)),
                (99, 1, 10, Loss::Lethal(40))
            ]
        );
        assert_eq!(rows[0].name, "Orc");
        assert_eq!(rows[3].name, "Enemy #99");
        let bare = roster(
            &floor,
            &PlayerStats {
                has_cross: false,
                has_dragon_dagger: false,
                has_lucky_coin: false,
                ..p
            },
            |_| None,
        );
        assert_eq!(
            (bare[0].gold, bare[0].loss, bare[2].loss),
            (5, Loss::Lethal(40), Loss::Lethal(40))
        );
    }
}
