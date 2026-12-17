pub mod action;
pub(crate) mod ambush;
pub use ambush::Cue as AmbushCue;
pub(crate) mod tunnel;
pub use tunnel::Cue as TunnelCue;
mod archmage;
pub mod captain;
mod captives;
mod clock;
pub mod combat;
mod demon;
mod down_flyer;
mod dragon;
mod lucky_coin;
pub(crate) mod melee;
pub use demon::Cue as DemonCue;
mod earthquake;
mod east_wing;
pub(crate) mod farewell;
pub(crate) mod finale;
pub use farewell::{Cue as ExecutionCue, Figure};
pub use finale::Cue as FinaleCue;
mod flyer;
mod freeze;
pub(crate) mod gauntlet;
mod jar;
pub use jar::practice::PracticeQuote;
mod mysterious_merchant;
pub use gauntlet::Cue as GauntletCue;
pub mod floor;
mod guard_cache;
mod guard_gate;
pub(crate) mod handbook;
mod notepad;
pub use handbook::Cue as HandbookCue;
pub use notepad::Elder as NotepadElder;
mod holy_water;
pub(crate) mod knight_captain;
mod knight_vault;
mod late_thief;
pub(crate) mod letter_thief;
pub use letter_thief::Cue as LetterThiefCue;
mod magic_guard;
mod octopus;
mod pickaxe_cache;
mod portal_corridor;
mod puppet;
pub use puppet::Cue as PuppetCue;
pub mod save_slot;
mod scepter;
mod sound;
pub(crate) use sound::{StairArrival, TurnSound};
mod shield_trap;
pub mod stats;
pub mod story;
pub mod tower;
pub(crate) mod upper_thief;
pub use upper_thief::Cue as UpperThiefCue;
pub(crate) mod vampire;
pub use vampire::VictoryCue as VampireVictoryCue;
mod wizard;

use bevy::{ecs::system::SystemParam, prelude::*};

pub use action::{ActionResult, GateOpening, TurnRules, step_player};
pub use combat::{CombatOutcome, resolve_combat};
pub use floor::{
    Blocker, Direction, DoorColor, EnemyTile, Floor, GRID_SIZE, ItemKind, LetterWall, Stair, Tile,
    TilePos,
};
pub use stats::{PlayerStats, Shield, Weapon};
pub use tower::{Location, Tower};

use crate::app_state::AppState;
use crate::input::TurnIntent;

#[derive(Component)]
pub struct Player;

#[derive(Resource, Default)]
pub(crate) struct ChargeClock(pub f32);

#[derive(Resource, Eq, PartialEq)]
pub struct CurrentFloor(pub i32);

#[derive(Message)]
pub struct TileChanged(pub Location);

/// Marks the status just written by F28 so the compact HUD can show its receipt.
#[derive(Message)]
pub(crate) struct MerchantTradeReceipt;

/// Transient win cue. Restoring a cleared floor never emits it.
#[derive(Message)]
pub(crate) struct DragonGateOpened(pub Location);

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
            .add_plugins(handbook::HandbookPlugin)
            .insert_resource(CurrentFloor(tower.start.floor))
            .insert_resource(tower)
            .init_resource::<StatusMessage>()
            .init_resource::<ChargeClock>()
            .add_message::<TileChanged>()
            .add_message::<MerchantTradeReceipt>()
            .add_message::<DragonGateOpened>()
            .add_message::<TurnSound>()
            .init_resource::<StairArrival>()
            .init_resource::<save_slot::SaveSlot>()
            .configure_sets(
                Update,
                (
                    handbook::ReadingControls,
                    save_slot::CheckpointInput,
                    GameTurn,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                save_slot::checkpoint_input
                    .in_set(save_slot::CheckpointInput)
                    .run_if(save_slot::requested)
                    .run_if(not(handbook::modal)),
            )
            .add_systems(Startup, setup_player.in_set(GameSetup))
            .add_systems(
                Update,
                advance_turn
                    .in_set(GameTurn)
                    .run_if(not(in_state(AppState::GameOver))),
            );
    }
}

fn setup_player(mut commands: Commands, tower: Res<Tower>, mut status: ResMut<StatusMessage>) {
    commands.spawn((Player, PlayerStats::default(), tower.start.at));
    status.0 = format!("Floor {} - find the stairs.", tower.start.floor);
}

/// Publish a committed victory once, whether it was presented or resolved instantly.
fn reveal_defeat(
    actor: Location,
    gate: Option<GateOpening>,
    tiles: &mut Messages<TileChanged>,
    dragon_gate: &mut MessageWriter<DragonGateOpened>,
) {
    tiles.write(TileChanged(actor));
    if let Some(gate) = gate {
        tiles.write_batch(gate.cells().iter().copied().map(TileChanged));
        if gate == GateOpening::Dragon {
            dragon_gate.write(DragonGateOpened(dragon::SEAL));
        }
    }
}

#[derive(SystemParam)]
struct TurnFeedback<'w> {
    status: ResMut<'w, StatusMessage>,
    changed: ResMut<'w, Messages<TileChanged>>,
    trade_receipt: MessageWriter<'w, MerchantTradeReceipt>,
    dragon_gate: MessageWriter<'w, DragonGateOpened>,
    sounds: MessageWriter<'w, TurnSound>,
    stair: ResMut<'w, StairArrival>,
    state: Res<'w, State<AppState>>,
    time: Res<'w, Time>,
    real_time: Res<'w, Time<Real>>,
    charge_clock: ResMut<'w, ChargeClock>,
    melee: Option<ResMut<'w, melee::Playback>>,
    keys: Option<Res<'w, ButtonInput<KeyCode>>>,
    next_state: ResMut<'w, NextState<AppState>>,
}

fn advance_turn(
    mut intents: MessageReader<TurnIntent>,
    mut transitions: MessageReader<StateTransitionEvent<AppState>>,
    mut tower: ResMut<Tower>,
    mut current: ResMut<CurrentFloor>,
    mut feedback: TurnFeedback,
    #[cfg(feature = "dev-tools")] mut tools: Option<ResMut<crate::dev_tools::DevTools>>,
    mut player_q: Query<(&mut TilePos, &mut PlayerStats), With<Player>>,
) {
    // A newly opened modal must be seen once. Changing its displayed quantity
    // is not opening a new offer: a fresh edge on the next frame is still valid.
    let entered_quote = transitions.read().last().is_some_and(|t| {
        matches!(t.entered, Some(AppState::WaterPractice(_)))
            && !matches!(t.exited, Some(AppState::WaterPractice(_)))
    });
    feedback.stair.clear();
    if let Some(playback) = feedback.melee.as_mut()
        && playback.0.is_some()
    {
        let skip = intents.read().any(|i| matches!(i, TurnIntent::Confirm));
        intents.clear();
        // If the slot request left playback intact, it was refused or failed.
        // Do not also skip, strike or finish on that key edge.
        if feedback
            .keys
            .as_ref()
            .is_some_and(|k| k.just_pressed(KeyCode::F5) || k.just_pressed(KeyCode::F9))
        {
            if let Some(b) = &mut playback.0
                && (b.passing_knight() || b.gauntlet_contact())
            {
                // Show the scene's existing pre-I/O refusal alongside the hit, not instead of it.
                b.slot_error = true;
            }
            return;
        }
        match melee::Playback::tick(playback.reborrow(), feedback.real_time.elapsed(), skip) {
            melee::Tick::Held => {}
            melee::Tick::Strike => {
                feedback.sounds.write(TurnSound::PresentedStrike);
            }
            melee::Tick::Finished(done) => {
                done.finish(
                    &mut feedback.changed,
                    &mut feedback.dragon_gate,
                    &mut feedback.status,
                    &mut feedback.next_state,
                );
            }
        }
        return;
    }
    if matches!(tower.tunnel, Some(tunnel::Scene::Arrived))
        && *feedback.state.get() == AppState::Playing
    {
        tower.tunnel = None;
        intents.clear();
        return;
    }
    if intents.is_empty()
        && !matches!(
            feedback.state.get(),
            AppState::GauntletCharge
                | AppState::FarewellMotion
                | AppState::AmbushMotion
                | AppState::TunnelMotion
                | AppState::KnightMotion
                | AppState::FinaleReveal
                | AppState::ThiefTravel
                | AppState::VampireFormation
        )
    {
        return;
    }
    let Ok((mut pos, mut stats)) = player_q.single_mut() else {
        return;
    };
    let mut location = Location {
        floor: current.0,
        at: *pos,
    };
    // Never confirm a boss's unread aftermath on its first presented frame.
    let first_rendered_aftermath = feedback.melee.is_some()
        && matches!(
            feedback.state.get(),
            AppState::Dialogue(
                story::StoryBeat::Finale(finale::CREDITS)
                    | story::StoryBeat::Captain(captain::CaptainBeat::Victory)
                    | story::StoryBeat::Demon(
                        DemonCue::Weakness | DemonCue::Laugh | DemonCue::Farewell
                    )
                    | story::StoryBeat::VampireVictory(_)
                    | story::StoryBeat::KnightRetreat
                    | story::StoryBeat::Gauntlet(
                        GauntletCue::Warriors
                            | GauntletCue::Swordsmen
                            | GauntletCue::Knights
                            | GauntletCue::Captain
                            | GauntletCue::Victory
                    )
            )
        );
    if feedback.state.is_changed()
        && (first_rendered_aftermath
            || matches!(
                feedback.state.get(),
                AppState::Dialogue(
                    story::StoryBeat::Finale(finale::REACTION)
                        | story::StoryBeat::AmbushLine(_)
                        | story::StoryBeat::TunnelLine(_)
                )
            ))
    {
        intents.clear();
        return;
    }
    if feedback.state.get() == &AppState::TunnelMotion {
        intents.clear();
        if !feedback.state.is_changed()
            && let Some((landmark, sites)) = tunnel::tick(&mut tower, feedback.real_time.delta())
        {
            feedback
                .changed
                .write_batch(sites.into_iter().map(TileChanged));
            feedback.status.0 = landmark.aftermath().into();
            feedback.next_state.set(AppState::Playing);
        }
        return;
    }
    if feedback.state.get() == &AppState::AmbushMotion {
        intents.clear();
        if !feedback.state.is_changed()
            && let Some(event) = ambush::tick(
                &mut tower,
                &mut location,
                &mut stats,
                feedback.real_time.delta(),
            )
        {
            feedback
                .changed
                .write_batch(event.changes.into_iter().map(TileChanged));
            feedback.status.0 = event.status;
            feedback
                .next_state
                .set(event.next.map_or(AppState::Playing, AppState::Dialogue));
            current.set_if_neq(CurrentFloor(location.floor));
            pos.set_if_neq(location.at);
        }
        return;
    }
    if feedback.state.get() == &AppState::FinaleReveal {
        intents.clear(); // Including presses on the frame that reveals the next prompt.
        if feedback.state.is_changed() {
            feedback.changed.write(TileChanged(finale::ACTOR));
        } else if let Some(cue) = tower.finale.tick(feedback.real_time.delta()) {
            feedback.status.0 = "Press Enter to continue.".into();
            feedback
                .next_state
                .set(AppState::Dialogue(story::StoryBeat::Finale(cue)));
        }
        return;
    }
    if feedback.state.get() == &AppState::KnightMotion {
        intents.clear();
        // Begin measuring on the first applied motion frame, not in the old dialogue.
        if !feedback.state.is_changed()
            && let Some(event) = knight_captain::tick(&mut tower, &mut stats, feedback.time.delta())
        {
            if let (Some(playback), Some(plan)) = (feedback.melee.as_mut(), event.duel) {
                playback.0 = Some(melee::Battle::new(
                    location,
                    location.at,
                    plan,
                    melee::Ending::KnightRetreat,
                    None,
                    event.status,
                    feedback.real_time.elapsed(),
                ));
                return;
            }
            feedback.status.0 = event.status;
            feedback
                .next_state
                .set(event.next.map_or(AppState::Playing, AppState::Dialogue));
        }
        return;
    }
    if feedback.state.get() == &AppState::FarewellMotion {
        // Even input sampled on the arrival frame must not confirm the next cue.
        intents.clear();
        if feedback.state.is_changed() {
            // The old prompt was visible on the confirm update. Start the full
            // hold here, in the first applied motion frame, not in that interval.
            if let Some(status) = tower.farewell.and_then(farewell::Phase::motion_status) {
                feedback.status.0 = status.into();
            }
            return;
        }
        if let Some(event) = farewell::tick(&mut tower, feedback.time.delta()) {
            feedback
                .changed
                .write_batch(event.changes.into_iter().map(TileChanged));
            feedback.status.0 = event.status;
            if let Some(beat) = event.next {
                feedback.next_state.set(AppState::Dialogue(beat));
            }
        }
        return;
    }
    if feedback.state.get() == &AppState::VampireFormation {
        // Drop even a confirm on the terminal frame. The Intro needs a fresh press.
        intents.clear();
        if let Some(changes) = vampire::tick(&mut tower, feedback.time.delta()) {
            feedback
                .changed
                .write_batch(changes.into_iter().map(TileChanged));
            feedback.status.0 = "Press Enter to continue.".into();
            feedback
                .next_state
                .set(AppState::Dialogue(story::StoryBeat::VampireIntro));
        }
        return;
    }
    if feedback.state.get() == &AppState::ThiefTravel {
        use captain::thief::{self, Milestone};
        intents.clear();
        if tower.letter_thief.is_some() {
            if let Some(site) = letter_thief::tick(&mut tower, feedback.time.delta_secs()) {
                feedback.changed.write(TileChanged(site));
                feedback.status.0 = "The way to floor 30 is open.".into();
                feedback.next_state.set(AppState::Playing);
            }
            return;
        }
        if tower.upper_thief.is_some() {
            if let Some(site) = upper_thief::tick(&mut tower, feedback.time.delta_secs()) {
                feedback.changed.write(TileChanged(site));
                feedback.status.0 = "The way to floor 16 is open.".into();
                feedback.next_state.set(AppState::Playing);
            }
            return;
        }
        match thief::tick(&mut tower, location, feedback.time.delta_secs()) {
            Some(Milestone::Greet) => {
                feedback.status.0 = "Press Enter to continue.".into();
                feedback
                    .next_state
                    .set(AppState::Dialogue(captain::ThiefCue::Reunion.beat()));
            }
            Some(Milestone::Departed(site)) => {
                feedback.changed.write(TileChanged(site));
                feedback.status.0 = "The way to floor 11 is open.".into();
                feedback.next_state.set(AppState::Playing);
            }
            None => {}
        }
        return;
    }
    if feedback.state.get() == &AppState::GauntletCharge {
        intents.clear();
        match gauntlet::tick(
            &mut tower,
            location,
            &mut stats,
            &mut feedback.charge_clock.0,
            feedback.time.delta_secs(),
        ) {
            Some(gauntlet::Event::Contact(contact)) => {
                let battle = melee::Battle::new(
                    contact.actor,
                    gauntlet::PLATE.at,
                    contact.plan,
                    melee::Ending::Gauntlet(contact.next_cue),
                    None,
                    contact.summary,
                    feedback.real_time.elapsed(),
                );
                if let Some(playback) = feedback.melee.as_mut() {
                    playback.0 = Some(battle);
                } else {
                    battle.finish(
                        &mut feedback.changed,
                        &mut feedback.dragon_gate,
                        &mut feedback.status,
                        &mut feedback.next_state,
                    );
                }
            }
            Some(gauntlet::Event::Released(changes)) => {
                feedback
                    .changed
                    .write_batch(changes.into_iter().map(TileChanged));
                feedback.status.0 =
                    "The Knight Captain retreats. Twelve treasures and the stairs are revealed."
                        .into();
                feedback.next_state.set(AppState::Playing);
            }
            None => {}
        }
        return;
    }
    let mut next_stats = *stats;
    #[cfg(feature = "dev-tools")]
    let rules = tools
        .as_deref()
        .map_or(TurnRules::STANDARD, |tools| tools.0);
    #[cfg(not(feature = "dev-tools"))]
    let rules = TurnRules::STANDARD;
    let mut batch = intents.read().copied();
    let water_choice = match feedback.state.get() {
        AppState::Dialogue(story::StoryBeat::WaterJarOffer) | AppState::WaterPractice(_) => {
            if !matches!(*feedback.next_state, NextState::Unchanged) {
                intents.clear();
                return;
            }
            let quoted = matches!(feedback.state.get(), AppState::WaterPractice(_));
            crate::input::water_choice(
                batch.by_ref(),
                quoted,
                if quoted {
                    entered_quote
                } else {
                    feedback.state.is_changed()
                },
            )
        }
        _ => None,
    };
    for intent in water_choice.into_iter().chain(batch) {
        let dir = match (feedback.state.get(), intent) {
            (AppState::Dialogue(story::StoryBeat::WaterJarOffer), TurnIntent::OpenPractice) => {
                let next = PracticeQuote::open(&tower, location, rules).map_or_else(
                    || {
                        feedback.status.0 = jar::practice::UNAVAILABLE.into();
                        AppState::Playing
                    },
                    AppState::WaterPractice,
                );
                feedback.next_state.set(next);
                break;
            }
            (AppState::WaterPractice(quote), TurnIntent::AdjustPractice(dir)) => {
                let after = quote.adjusted(dir);
                if *quote != after {
                    feedback.next_state.set(AppState::WaterPractice(after));
                }
                break;
            }
            (AppState::WaterPractice(quote), TurnIntent::Confirm) => {
                feedback.status.0 = quote.pay(&tower, location, &mut next_stats, rules);
                feedback.next_state.set(AppState::Playing);
                break;
            }
            (AppState::WaterPractice(_), TurnIntent::Decline) => {
                feedback.status.0 = "You leave without paying.".into();
                feedback.next_state.set(AppState::Playing);
                break;
            }
            (AppState::CampaignComplete, TurnIntent::NewGame) => {
                // Reset the live run only. The existing save remains the player's to load.
                let fresh = Tower::bundled().expect("invalid bundled tower");
                location = fresh.start;
                *tower = fresh;
                next_stats = PlayerStats::default();
                feedback.charge_clock.0 = 0.0;
                #[cfg(feature = "dev-tools")]
                if let Some(tools) = tools.as_deref_mut() {
                    tools.0 = TurnRules::STANDARD;
                }
                feedback.status.0 = "New game. Your saved game is unchanged.".into();
                feedback.next_state.set(AppState::Playing);
                break;
            }
            (AppState::Dialogue(beat), TurnIntent::Confirm) => {
                let next = story::confirm(&mut tower, &mut next_stats, &mut location, *beat, rules)
                    .and_then(|confirmation| {
                        feedback
                            .changed
                            .write_batch(confirmation.changes.into_iter().map(TileChanged));
                        feedback.status.0 = confirmation.status;
                        if *beat == story::StoryBeat::MysteriousTrade {
                            feedback.trade_receipt.write(MerchantTradeReceipt);
                        }
                        confirmation.next
                    });
                let state = if tower.ambush.is_some_and(|p| p.modal().is_none()) {
                    AppState::AmbushMotion
                } else if matches!(
                    tower.tunnel,
                    Some(tunnel::Scene::Opening(_) | tunnel::Scene::Leaving(_))
                ) {
                    AppState::TunnelMotion
                } else if tower.finale.revealing() {
                    AppState::FinaleReveal
                } else if tower.finale.complete() && !tower.finale.active() {
                    AppState::CampaignComplete
                } else if matches!(
                    tower.captain.thief_scene(),
                    Some(captain::thief::Scene::Leaving(_))
                ) || matches!(tower.upper_thief, Some(upper_thief::Scene::Leaving(_)))
                    || matches!(tower.letter_thief, Some(letter_thief::Scene::Leaving(_)))
                {
                    AppState::ThiefTravel
                } else if tower
                    .farewell
                    .is_some_and(|phase| phase.dialogue().is_none())
                {
                    AppState::FarewellMotion
                } else if tower.knight_captain.active() && tower.knight_captain.modal().is_none() {
                    AppState::KnightMotion
                } else if tower.gauntlet.is_some_and(|phase| phase.modal().is_none()) {
                    feedback.charge_clock.0 = 0.0;
                    AppState::GauntletCharge
                } else {
                    next.map_or(AppState::Playing, AppState::Dialogue)
                };
                feedback.next_state.set(state);
                break;
            }
            (AppState::Dialogue(story::StoryBeat::Handbook(_)), TurnIntent::Decline) => {
                tower.handbook_cue = None;
                feedback.status.0 = "The old man keeps the Handbook for you.".into();
                feedback.next_state.set(AppState::Playing);
                break;
            }
            (AppState::Dialogue(beat), TurnIntent::Decline) if beat.is_offer() => {
                feedback.status.0 = "You leave the offer for later.".into();
                feedback.next_state.set(AppState::Playing);
                break;
            }
            (AppState::Playing, TurnIntent::UseScepter(direction)) => {
                if tower.has_scepter() && matches!(*feedback.next_state, NextState::Unchanged) {
                    feedback.status.0 = match scepter::travel(&tower, location, direction, rules) {
                        Ok(to) => {
                            location = to;
                            format!("The Scepter returns you to F{}.", to.floor)
                        }
                        Err(scepter::Refusal::Approach) => {
                            "Use the Scepter beside a supported stair without dev powers.".into()
                        }
                        Err(scepter::Refusal::OutsideRange) => {
                            "No Scepter route in that direction here.".into()
                        }
                        Err(scepter::Refusal::Undiscovered) => {
                            "Discover that floor by its ordinary stairs first.".into()
                        }
                    };
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseMasterKey) => {
                use tower::master_key::{Refusal, use_key};
                feedback.status.0 = match use_key(&mut tower, location, &next_stats, rules) {
                    Ok(changed) => {
                        let n = changed.len();
                        for site in changed {
                            feedback.changed.write(TileChanged(site));
                        }
                        feedback.sounds.write(TurnSound::Unlock);
                        format!(
                            "The Master Key opened {n} Yellow door{}.",
                            if n == 1 { "" } else { "s" }
                        )
                    }
                    Err(Refusal::NoKey) => "You don't have the Master Key.".into(),
                    Err(Refusal::Ground) => {
                        "Use the Master Key from normal, reachable ground. You keep it.".into()
                    }
                    Err(Refusal::NoDoors) => {
                        "No eligible Yellow door here. You keep the Master Key.".into()
                    }
                };
                break;
            }
            (AppState::Playing, TurnIntent::UseMirror) => {
                if tower.has_mirror() {
                    feedback.status.0 = if clock::reflect(&mut tower, &mut location, rules) {
                        // Like a load, a same-floor teleport is a scene cut, not a walk across walls.
                        current.set_changed();
                        format!(
                            "The Mirror reflects you across F{}, then disappears.",
                            location.floor
                        )
                    } else {
                        "No safe reflection here. You keep the Mirror.".into()
                    };
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseDownFlyer) => {
                if tower.has_down_flyer() {
                    feedback.status.0 = if lucky_coin::descend(&mut tower, &mut location, rules) {
                        "F0: one visit only. Take the Lucky Coin before leaving.".into()
                    } else {
                        "Use the Down Flyer on ordinary F1 ground without dev powers. You keep it."
                            .into()
                    };
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseUpFlyer) => {
                if tower.has_flyer() {
                    feedback.status.0 = match flyer::cast(&mut tower, &mut location, &next_stats, rules) {
                        Ok(()) => "F44. One visit only: the stair exits to F45 for good.".into(),
                        Err(flyer::Refusal::Ground) => "Use the Up Flyer on ordinary F43 ground, without dev powers. You keep it.".into(),
                        Err(flyer::Refusal::Unsafe(None)) => "Cannot pierce the two Elite Guards. You keep the Up Flyer.".into(),
                        Err(flyer::Refusal::Unsafe(Some(n))) => format!("Need {n} more HP for both Elite Guards. You keep the Up Flyer."),
                        Err(flyer::Refusal::Purse) => "Make room for both guards' gold first. You keep the Up Flyer.".into(),
                    };
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseEarthquake) => {
                if tower.has_earthquake() {
                    let walls = earthquake::use_scroll(&mut tower, location, rules);
                    if walls.is_empty() {
                        feedback.status.0 =
                            "Use the scroll on ordinary ground in the F37 treasury. You keep it."
                                .into();
                    } else {
                        feedback
                            .changed
                            .write_batch(walls.into_iter().map(TileChanged));
                        feedback.status.0 =
                            "The Earthquake opens the treasury walls. The scroll is spent.".into();
                    }
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseFreezeCharm) => {
                let changes = freeze::use_charm(&mut tower, &next_stats, location);
                if !changes.is_empty() {
                    feedback
                        .changed
                        .write_batch(changes.into_iter().map(TileChanged));
                    feedback.status.0 = "The Freeze Charm clears the adjacent lava.".into();
                } else if next_stats.has_freeze_charm {
                    feedback.status.0 = "No lava to freeze here.".into();
                }
                break;
            }
            (AppState::Playing, TurnIntent::UsePickaxe) => {
                if let Some(wall) =
                    pickaxe_cache::use_pickaxe(&mut tower, &mut next_stats, location)
                {
                    feedback.changed.write(TileChanged(wall));
                    feedback.status.0 = "The Pickaxe breaks the wall and is spent.".into();
                } else if next_stats.has_pickaxe {
                    feedback.status.0 = "No wall to break here. You keep the Pickaxe.".into();
                }
                break;
            }
            (AppState::Playing, TurnIntent::DrinkHolyWater) => {
                if let Some(healed) = holy_water::drink(&mut next_stats) {
                    feedback.status.0 = format!("You drink the Holy Water: +{healed} HP.");
                } else if next_stats.has_holy_water {
                    feedback.status.0 =
                        "The full blessing exceeds your HP limit. You keep the Holy Water.".into();
                }
                break;
            }
            (AppState::Playing, TurnIntent::UseBomb) => {
                if let Some(target) =
                    wizard::high::detonate(&mut tower, &mut next_stats, location, rules)
                {
                    feedback.changed.write(TileChanged(target));
                    feedback.status.0 = "The Bomb destroys the High Wizard. No gold drops.".into();
                } else if next_stats.has_bomb {
                    feedback.status.0 =
                        "No reachable eastern High Wizard here. You keep the Bomb.".into();
                }
                break;
            }
            (AppState::Playing, TurnIntent::Move(dir)) => dir,
            _ => continue,
        };
        // F24's portal can also return ChangedFloor. Only a step onto a live
        // stair may carry a new sound across the cut.
        let at = location.at.step(dir);
        let stair = matches!(tower.floor(location.floor).get(at), Some(Tile::Stairs(_))).then_some(
            Location {
                floor: location.floor,
                at,
            },
        );
        let mut strikes = None;
        let result = action::step_with_melee(
            &mut tower,
            &mut next_stats,
            &mut location,
            dir,
            rules,
            |plan, ending| strikes = Some((plan, ending)),
        );
        let summary = describe(&result);
        if let (
            Some(playback),
            Some((plan, ending)),
            ActionResult::Fought {
                at, opened_gate, ..
            },
        ) = (feedback.melee.as_mut(), strikes, &result)
        {
            // The actor, seal and final HUD stay on their pre-win projection
            // until the last beat. Ready shows their starting HP without an impact.
            playback.0 = Some(melee::Battle::new(
                Location {
                    at: *at,
                    ..location
                },
                location.at,
                plan,
                ending,
                *opened_gate,
                summary,
                feedback.real_time.elapsed(),
            ));
            break;
        }
        if let Some(sound) = TurnSound::committed(&result, rules) {
            feedback.sounds.write(sound);
        }
        feedback.status.0 = summary;
        match result {
            ActionResult::AmbushMotion => {
                feedback.next_state.set(AppState::AmbushMotion);
                break;
            }
            ActionResult::KnightApproach => {
                feedback.changed.write(TileChanged(knight_captain::TRIGGER));
                feedback.next_state.set(AppState::KnightMotion);
                break;
            }
            ActionResult::VampireFormation => {
                feedback.next_state.set(AppState::VampireFormation);
                break;
            }
            ActionResult::ThiefTravel => {
                feedback.next_state.set(AppState::ThiefTravel);
                break;
            }
            ActionResult::ClockSolved => {
                feedback.changed.write_batch(clock::FACE.map(TileChanged));
                break;
            }
            ActionResult::OpenedDoor { at, .. }
            | ActionResult::RevealedPassage { at }
            | ActionResult::RevealedWall { at }
            | ActionResult::WardedFlyer { at, .. }
            | ActionResult::PickedUp { at, .. } => {
                feedback.changed.write(TileChanged(Location {
                    floor: location.floor,
                    at,
                }));
            }
            ActionResult::Fought {
                at,
                outcome: CombatOutcome::PlayerWins { .. },
                opened_gate,
                dialogue,
            } => {
                reveal_defeat(
                    Location { at, ..location },
                    opened_gate,
                    &mut feedback.changed,
                    &mut feedback.dragon_gate,
                );
                if let Some(beat) = dialogue {
                    feedback.next_state.set(AppState::Dialogue(beat));
                    break;
                }
            }
            ActionResult::WardedDoor { at, shift, .. }
            | ActionResult::WardedPickup { at, shift, .. } => {
                feedback.changed.write(TileChanged(Location {
                    floor: location.floor,
                    at,
                }));
                if let Some(changes) = shift {
                    feedback.changed.write_batch(changes.map(TileChanged));
                }
            }
            ActionResult::WizardRetreated { changes, .. } => {
                feedback.changed.write_batch(changes.map(TileChanged));
            }
            ActionResult::RevealedGiver { at } => {
                feedback.changed.write(TileChanged(Location {
                    floor: location.floor,
                    at,
                }));
                break; // The next contact, not a second queued turn, starts the conversation.
            }
            ActionResult::ShieldTrapSprung => {
                feedback
                    .changed
                    .write_batch([shield_trap::PLATE, shield_trap::WALL].map(TileChanged));
                break;
            }
            ActionResult::VaultSideEntered => {
                feedback
                    .changed
                    .write_batch([knight_vault::SIDE, knight_vault::REAR].map(TileChanged));
                break;
            }
            ActionResult::VaultEntered { changes, .. } => {
                feedback
                    .changed
                    .write_batch(changes.into_iter().map(TileChanged));
                break;
            }
            ActionResult::Scene { beat, changes } => {
                feedback
                    .changed
                    .write_batch(changes.into_iter().map(TileChanged));
                feedback.next_state.set(AppState::Dialogue(beat));
                break;
            }
            ActionResult::ChangedFloor { to } => {
                feedback.stair.commit(stair, to, rules);
                break;
            }
            ActionResult::Dialogue(beat) => {
                feedback.next_state.set(AppState::Dialogue(beat));
                break;
            }
            _ => {}
        }
        if next_stats.health <= 0 {
            feedback.next_state.set(AppState::GameOver);
            break;
        }
    }
    // A scene cut or modal consumes the remainder of the old input batch.
    intents.clear();
    current.set_if_neq(CurrentFloor(location.floor));
    pos.set_if_neq(location.at);
    stats.set_if_neq(next_stats);
}

fn describe(result: &ActionResult) -> String {
    match result {
        ActionResult::Dialogue(story::StoryBeat::CaptiveBoon) => {
            "Enter to accept, Esc to decline.".into()
        }
        ActionResult::Dialogue(story::StoryBeat::MysteriousTrade) => "Enter to trade, Esc to leave.".into(),
        ActionResult::Dialogue(beat) if beat.is_offer() => "Enter to buy, Esc to decline.".into(),
        ActionResult::ShieldTrapSprung => "A wall rises north of the pressure plate.".into(),
        ActionResult::ShieldTrapNeedsKeys(keys) => {
            let key = if *keys == 1 { "key" } else { "keys" };
            format!("No escape: open the south gate or bring {keys} more blue {key}.")
        }
        ActionResult::ShieldTrapNeedsShield => {
            "Take the shield first to survive both guards.".into()
        }
        ActionResult::ShieldTrapUnsafeFight => {
            "No escape: open the south gate or outfight the east guards.".into()
        }
        ActionResult::VaultSideEntered => "The way behind you closes. The exit is north.".into(),
        ActionResult::VaultUnsafeFight => "Take the Knight Sword first to survive the remaining guards.".into(),
        ActionResult::VaultExitKey => "No escape: bring a yellow key for the north exit.".into(),
        ActionResult::VaultEntered { sealed: false, .. } => {
            "The guards are gone. Both vault doors stay open.".into()
        }
        ActionResult::VaultEntered { sealed: true, .. } => {
            "Both vault doors shut. Defeat the remaining guards to reopen them.".into()
        }
        ActionResult::VaultRefused {
            hp_needed: Some(hp),
        } => format!("The guards together would kill you. Need {hp} more HP to enter."),
        ActionResult::VaultRefused { hp_needed: None } => {
            "You cannot pierce every guard's armor. The vault stays open.".into()
        }
        ActionResult::CombatRewardLimit => "Make room for the battle gold first.".into(),
        ActionResult::GauntletRefused { hp_needed: None } => {
            "You cannot pierce every enemy's armor. You can still retreat.".into()
        }
        ActionResult::GauntletRefused {
            hp_needed: Some(hp),
        } => {
            format!("The whole formation would kill you. Need {hp} more HP. You can still retreat.")
        }
        ActionResult::KnightRefused { hp_needed: None } => {
            "You cannot pierce the Knight Captain's armor. The stairs behind you are clear.".into()
        }
        ActionResult::KnightRefused {
            hp_needed: Some(hp),
        } => format!("The Knight Captain would kill you. Need {hp} more HP. You can go back."),
        ActionResult::FinaleRefused { hp_needed: None } => {
            "One-way portal: you cannot pierce the final demon's armor.".into()
        }
        ActionResult::FinaleRefused { hp_needed: Some(n) } => {
            format!("One-way portal: need {n} more HP. You can still retreat.")
        }
        ActionResult::FinaleRewardLimit => {
            "The final reward would exceed your gold limit. Spend gold first.".into()
        }
        ActionResult::DemonFormation => {
            "Leave the corners standing. Defeat the four middle guards first.".into()
        }
        ActionResult::DemonRefused {
            hp_needed: Some(hp),
        } => format!("Need {hp} more HP for the Demon King and a safe return."),
        ActionResult::DemonRefused { hp_needed: None } => {
            "Not enough attack to pierce the Demon King's court.".into()
        }
        ActionResult::VampireRefused { hp_needed: None } => {
            "The Vampire's armor is too strong. Come back with more attack.".into()
        }
        ActionResult::VampireRefused {
            hp_needed: Some(hp),
        } => format!("The Vampire would kill you. Need {hp} more HP at your current strength."),
        ActionResult::Dialogue(_) | ActionResult::Scene { .. } => "Press Enter to continue.".into(),
        ActionResult::FlyerReturnNeeded => "Before sealing the passage, bring the Scepter, visit F42 by stairs, and leave enough HP for the way back.".into(),
        ActionResult::WardedDoor{hp_lost,shift:Some(_),..} => format!("Door opened; the High Wizard retreats: -{hp_lost} HP."),
        ActionResult::WardedDoor{hp_lost,..} => format!("Door opened. Wizard magic: -{hp_lost} HP."),
        ActionResult::PickedUp{ item:ItemKind::Notepad,.. } => "Picked up the Notepad. Press N to read it.".into(),
        ActionResult::PickedUp{ item:ItemKind::MasterKey,.. } => "Master Key: press Y to open the ordinary Yellow doors on this floor.".into(),
        ActionResult::PickedUp{ item:ItemKind::LuckyCoin,.. } => "Lucky Coin: future battle gold is doubled.".into(),
        ActionResult::WardedFlyer{hp_lost,..} => format!("Down Flyer collected. The paired guards take {hp_lost} HP."),
        ActionResult::PickedUp{ item:ItemKind::DownFlyer,.. } => "Down Flyer collected. Press J on F1 to descend once.".into(),
        ActionResult::GuardPulse { hp_lost } => {
            format!("The two Magic Guards halve your HP: -{hp_lost} HP.")
        }
        ActionResult::WizardPulse { hp_lost } => format!("Wizard magic: -{hp_lost} HP."),
        ActionResult::WizardRetreated { hp_lost, .. } => {
            format!("The High Wizard retreats: -{hp_lost} HP.")
        }
        ActionResult::WizardRefused { hp_needed } => {
            format!("Need {hp_needed} more HP to survive the magic and get back.")
        }
        ActionResult::Moved { to } => format!("Moved to ({}, {}).", to.col, to.row),
        ActionResult::CaptainRefused { hp_needed: Some(hp) } => {
            format!("Captain's trap: need +{hp} HP. You can turn back.")
        }
        ActionResult::CaptainRefused { hp_needed: None } => {
            "You cannot pierce every foe's armor. You can turn back.".into()
        }
        ActionResult::CaptainProtected => "The captain holds back behind his guard.".into(),
        ActionResult::AmbushMotion => "A figure appears.".into(),
        ActionResult::KnightApproach => "The Knight Captain approaches.".into(),
        ActionResult::VampireFormation => "The bats gather.".into(),
        ActionResult::ThiefTravel => "Footsteps echo from the southwest.".into(),
        ActionResult::AwaitingThief => "The thief is waiting in the south passage.".into(),
        ActionResult::ArchmageRewardLimit => "The Archmage reward exceeds the stat limit.".into(),
        ActionResult::KeyLimit => "Cannot carry another key of that color.".into(),
        ActionResult::SacredRoomLimit => "This reward would exceed the stat limit.".into(),
        ActionResult::SacredSwordLimit => "The full sword bonus exceeds your attack limit.".into(),
        ActionResult::Lava => "The lava is impassable.".into(),
        ActionResult::ClockSolved => {
            "Three o'clock. The clock doors open; a Mirror appears at the center.".into()
        }
        ActionResult::PickedUp {
            item: ItemKind::PharaohScepter,
            ..
        } => "Pharaoh's Scepter: Page Up / Down beside stairs revisits discovered routes.".into(),
        ActionResult::PickedUp {
            item: ItemKind::Mirror,
            ..
        } => "Picked up the Mirror. Press M at a safe reflection.".into(),
        ActionResult::WardedPickup { item: ItemKind::Potion(heal), hp_lost, .. } => {
            format!("Potion: +{heal} HP. Wizard spell: -{hp_lost} HP.")
        }
        ActionResult::WardedPickup { item, hp_lost, .. } => {
            format!("Picked up {item:?}. Wizard spell: -{hp_lost} HP.")
        }
        ActionResult::Bumped => "Blocked.".into(),
        ActionResult::OpenedDoor { at, color } => {
            format!("Opened {color:?} door at ({}, {}).", at.col, at.row)
        }
        ActionResult::LockedDoor { color } => format!("Need a {color:?} key."),
        ActionResult::RevealedGiver { .. } => {
            "The loose wall opens. An old man waits inside.".into()
        }
        ActionResult::RevealedWall { .. } => "A hidden wall appears where you touched it.".into(),
        ActionResult::RevealedPassage { .. } => "A loose section of wall opens.".into(),
        ActionResult::PickedUp {
            item: ItemKind::Weapon { kind, .. },
            ..
        } => {
            format!("Equipped {}.", kind.name())
        }
        ActionResult::PickedUp {
            item: ItemKind::Shield { kind, .. },
            ..
        } => format!("Equipped {}.", kind.name()),
        ActionResult::PickedUp {
            item: ItemKind::UpFlyer,
            ..
        } => "Up Flyer: press U on F43. One visit; leaving F44 forfeits anything left.".into(),
        ActionResult::PickedUp {
            item: ItemKind::DragonDagger,
            ..
        } => "Got Dragon Dagger. Doubles damage against the Magic Dragon.".into(),
        ActionResult::DragonRewardLimit => "The Dragon reward exceeds the stat limit.".into(),
        ActionResult::PickedUp {
            item: ItemKind::FreezeCharm,
            ..
        } => "Found the Freeze Charm.".into(),
        ActionResult::PickedUp {
            item: ItemKind::Cross,
            ..
        } => "Found the Cross. Its protection is always active.".into(),
        ActionResult::PickedUp {
            item: ItemKind::Pickaxe,
            ..
        } => "Found the Pickaxe. Press P at a northern F37 cache or the F48 landing. Choose one."
            .into(),
        ActionResult::PickedUp {
            item: ItemKind::Bomb,
            ..
        } => "Found the Bomb. Press B beside the pinned High Wizard on F47.".into(),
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
            Blocker::DragonBody => "The Magic Dragon blocks this chamber. Find another way around.",
            Blocker::DragonSeal => "The Dragon still seals this gate.",
            Blocker::ThiefWall => "Solid stone. Try the thief's old prison on floor 2.",
            Blocker::MagicDoor => "The magic door is sealed.",
            Blocker::Figure(_) => "The figure blocks the way.",
            Blocker::IronDoor => "The iron door is shut.",
            Blocker::Thief => "The thief blocks the way.",
            Blocker::OldMan => "The old man blocks the way.",
            Blocker::Merchant => "The merchant blocks the way.",
            Blocker::Shop => "The shop is not open yet.",
            Blocker::ConcealedMerchant | Blocker::ConcealedRedKey | Blocker::ConcealedHolyWater => {
                "The wall is solid."
            }
            Blocker::SealedGate(DoorColor::Yellow | DoorColor::Blue) => {
                "This gate is sealed; no key was spent."
            }
            Blocker::SealedGate(DoorColor::Red) => "This red gate is sealed; no key was spent.",
            Blocker::Starscape => "The stars lie beyond the tower.",
            Blocker::DormantPortal => "The portal is not active yet.",
            Blocker::SorcererTrigger => "Nothing happens here yet.",
            Blocker::Princess => "You cannot reach the Princess from here.",
            Blocker::DormantBat => "The bats hold their formation.",
            Blocker::DormantItem(4) => "The Universal Key is out of reach.",
            Blocker::DormantItem(_) => "That supply is out of reach.",
            Blocker::DormantEnemy(27) => "The High Wizard bars this passage.",
            Blocker::DormantEnemy(_) => "This enemy guards a sealed room.",
        }
        .into(),
        ActionResult::Fought {
            at,
            outcome,
            opened_gate,
            ..
        } => match outcome {
            CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } => {
                let mut line = format!(
                    "Won at ({}, {}): -{hp_lost} HP, +{gold_gained} gold.",
                    at.col, at.row
                );
                match opened_gate {
                    Some(GateOpening::One(site)) if *site == octopus::SEAL => {
                        line.push_str(" The Octopus seal opens, revealing a Pickaxe.");
                    }
                    Some(GateOpening::One(site)) if *site == down_flyer::EAST => {
                        line.push_str(" The eastern wall loosens.");
                    }
                    Some(GateOpening::One(_)) => line.push_str(" A guard seal opens."),
                    Some(GateOpening::Prison(_)) => line.push_str(" All six iron cell doors open."),
                    Some(GateOpening::Archmage) => {
                        line.push_str(" Four red keys lie south of the Archmage.")
                    }
                    Some(GateOpening::Dragon) => line
                        .push_str(" The northern seal opens; the charm and potions are exposed."),
                    Some(GateOpening::Pair([cut,drop])) if (*cut,*drop)==(down_flyer::CUT,down_flyer::DROP) => {
                        line.push_str(" A wall rises. A Down Flyer lies north of it.");
                    }
                    Some(GateOpening::Retreat(_)) => line.push_str(" The High Wizard retreats."),
                    Some(GateOpening::Pair(_)) => line.push_str(" Both vault doors open."),
                    Some(GateOpening::KeyCache(_)) => {
                        line.push_str(" The west wall reveals one red and four yellow keys.");
                    }
                    None => {}
                }
                line
            }
            CombatOutcome::Impossible => "Cannot damage that monster.".into(),
            CombatOutcome::PlayerDies { hp_needed } => {
                format!("That fight would kill you (need +{hp_needed} HP).")
            }
        },
    }
}
