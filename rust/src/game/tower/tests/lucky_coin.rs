//! A real F41→F1 replay, not a manually granted Flyer. Only isolated cap tests
//! vary counters; both sides of the reward control start from the same slot.
use super::{
    checkpoints::restore,
    down_flyer::banked_f1,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{CombatOutcome, down_flyer::Phase, lucky_coin as coin, scepter};
use serde_json::json;

fn descend(r: &mut Run, rules: TurnRules) -> bool {
    coin::descend(&mut r.tower, &mut r.hero, rules)
}

#[test]
fn original_three_placements_one_use_and_same_green_slime_with_and_without_coin() {
    let mut r = banked_f1();
    let original = r.stats;
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f50-v6");
    let mut control = load(old.clone()).unwrap();
    assert!(control.tower.has_down_flyer() && !control.stats.has_lucky_coin);
    control.follow("U3 R4 D2 L D");
    assert_eq!(
        (control.hero, control.stats.gold),
        (loc(1, 8, 0), original.gold + 1)
    );
    restore(&mut control);
    r = load(old).unwrap();
    let f0 = r.tower.floor(0);
    assert_eq!(f0.iter().count(), 2); // The third row is Actor1, not a wall.
    assert_eq!(
        f0.get(coin::ITEM.at),
        Some(&Tile::Item(ItemKind::LuckyCoin))
    );
    assert_eq!(f0.get(coin::EXIT.at), Some(&Tile::Stairs(Stair::Up)));
    assert!(descend(&mut r, TurnRules::STANDARD));
    assert_eq!(
        (r.hero, r.stats, r.tower.down_flyer),
        (coin::ENTRY, original, Some(Phase::Spent))
    );
    restore(&mut r);
    assert!(scepter::travel(&r.tower, r.hero, Stair::Up, TurnRules::STANDARD).is_err());
    r.follow("R5 D3");
    assert!(matches!(
        r.step(Down),
        ActionResult::PickedUp {
            item: ItemKind::LuckyCoin,
            ..
        }
    ));
    assert_eq!(
        r.stats,
        PlayerStats {
            has_lucky_coin: true,
            ..original
        }
    );
    assert_eq!(r.hero, coin::ITEM);
    restore(&mut r);
    r.follow("U D U4 L5 U");
    assert_eq!(r.hero, coin::RETURN);
    restore(&mut r);
    assert!(!descend(&mut r, TurnRules::STANDARD));
    r.follow("U3 R4 D2 L");
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 2,
                hp_lost: 0
            },
            ..
        }
    ));
    assert_eq!(
        r.stats,
        PlayerStats {
            gold: original.gold + 2,
            has_lucky_coin: true,
            ..original
        }
    );
    restore(&mut r);
    r.follow("U D");
    assert_eq!(r.stats.gold, 838); // The original kill cannot pay twice.
}

#[test]
fn leaving_early_really_forfeits_the_ground_coin_and_dev_assists_cannot_collect_or_cast() {
    let mut r = banked_f1();
    let held = save(&r);
    let assists = [
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
    ];
    for rules in assists {
        assert!(!descend(&mut r, rules));
        assert_eq!(save(&r), held);
    }
    r.follow("U3 R5 U7 L9 L"); // Real F2 stair.
    assert_eq!(r.hero.floor, 2);
    let wrong = save(&r);
    assert!(!descend(&mut r, TurnRules::STANDARD));
    assert_eq!(save(&r), wrong);
    r = load(held).unwrap();
    assert!(descend(&mut r, TurnRules::STANDARD));
    let entry = save(&r);
    r.follow("R5 D3");
    for rules in assists {
        let before = save(&r);
        assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    r = load(entry).unwrap();
    r.step(Up);
    assert_eq!(
        (r.hero, r.tower.has_down_flyer(), r.stats.has_lucky_coin),
        (coin::RETURN, false, false)
    );
    restore(&mut r);
    let forfeited = save(&r);
    assert!(!descend(&mut r, TurnRules::STANDARD));
    assert_eq!(save(&r), forfeited);
    assert_eq!(
        r.tower.floor(0).get(coin::ITEM.at),
        Some(&Tile::Item(ItemKind::LuckyCoin))
    );
}

#[test]
fn new_coin_claim_or_f0_pose_require_current_spent_flyer_board_and_its_real_late_stair() {
    let mut r = banked_f1();
    let held = save(&r);
    assert!(descend(&mut r, TurnRules::STANDARD));
    let entered = save(&r);
    r.follow("R5 D4");
    let claimed = save(&r);
    for legal in [&entered, &claimed] {
        let mut old = legal.clone();
        old["content"] = json!("tower-f01-f50-v6");
        assert!(load(old).is_err());
        for phase in [json!("held"), json!("ground"), json!(null)] {
            let mut bad = legal.clone();
            bad["down_flyer"] = phase;
            assert!(load(bad).is_err());
        }
        let mut bad = legal.clone();
        bad["visited_f42"] = json!(false);
        assert!(load(bad).is_err());
    }
    for at in [coin::ITEM, coin::EXIT, loc(0, -1, 9)] {
        let mut bad = entered.clone();
        bad["hero"] = json!(at);
        assert!(load(bad).is_err());
    }
    let mut bad = claimed.clone();
    bad["stats"]
        .as_object_mut()
        .unwrap()
        .remove("has_lucky_coin");
    assert!(load(bad).is_err());
    let mut bad = held.clone();
    bad["stats"]["has_lucky_coin"] = json!(true);
    assert!(load(bad).is_err());
    let mut bad = entered;
    append(&mut bad, coin::ITEM, "empty");
    assert!(load(bad).is_err());
    let mut bad = claimed;
    append(&mut bad, coin::EXIT, "empty");
    assert!(load(bad).is_err());
    let mut bogus = held;
    bogus["content"] = json!("tower-f01-f50-v6");
    bogus["down_flyer"] = json!("spent"); // Even outside with no coin.
    assert!(load(bogus).is_err());
}

#[test]
fn up_flyer_reserves_both_actual_elite_rewards_at_doubled_rate() {
    use crate::game::{flyer, stats::MAX_SAVED_STAT};
    let mut r = super::sacred_shield::berth();
    r.stats.has_lucky_coin = true; // Isolate the numerical cap, not an ownership fixture.
    let total: i32 = flyer::GUARDS
        .iter()
        .map(|s| match r.tower.floor(s.floor).get(s.at) {
            Some(Tile::Enemy(e)) => e.stats.gold * 2,
            _ => panic!("missing Elite"),
        })
        .sum();
    r.stats.gold = MAX_SAVED_STAT - total + 1;
    assert_eq!(
        flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD),
        Err(flyer::Refusal::Purse)
    );
    assert!(r.tower.has_flyer());
    r.stats.gold -= 1;
    assert!(flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD).is_ok());
}

#[test]
fn forced_contacts_reserve_the_whole_wallet_before_the_trigger_or_red_key() {
    use crate::game::{gauntlet, knight_captain, stats::MAX_SAVED_STAT};
    // Isolate the doubled forced-payout paths. The current campaign earns
    // the Coin only later; ordinary no-Coin payouts keep their established rules.
    let mut k = super::knight_supplies::supplies();
    k.follow("R3 U2 L5 D5");
    assert_eq!(k.hero, knight_captain::LANDING);
    k.stats.has_lucky_coin = true;
    k.stats.gold = MAX_SAVED_STAT - 200 + 1;
    assert!(matches!(k.step(Up), ActionResult::CombatRewardLimit));
    assert_eq!(k.hero, knight_captain::LANDING);
    k.stats.gold -= 1;
    assert!(matches!(k.step(Up), ActionResult::KnightApproach));
    super::knight_supplies::wait_for_knight(&mut k);
    k.confirm(StoryBeat::KnightCharge).unwrap();
    super::knight_supplies::wait_for_knight(&mut k);
    assert_eq!(k.stats.gold, MAX_SAVED_STAT);

    let mut g = super::final_gauntlet::ready();
    g.follow("D U L U D2 L3 U2");
    assert_eq!(g.hero, loc(40, 5, 2));
    g.stats.has_lucky_coin = true;
    g.stats.gold = MAX_SAVED_STAT - 1400 + 1;
    assert!(matches!(g.step(Up), ActionResult::CombatRewardLimit));
    assert_eq!(g.stats.red_keys, 1);
    g.stats.gold -= 1;
    assert!(matches!(g.step(Up), ActionResult::OpenedDoor { .. }));
    assert_eq!(g.stats.red_keys, 0);
    g.stats.gold += 1;
    assert!(matches!(g.step(Up), ActionResult::CombatRewardLimit));
    g.stats.gold -= 1;
    assert!(matches!(g.step(Up), ActionResult::Scene { .. }));
    use gauntlet::Cue::*;
    for (cue, n) in [
        (Ghosts, 3),
        (Warriors, 3),
        (Swordsmen, 3),
        (Knights, 3),
        (Captain, 1),
    ] {
        g.confirm(StoryBeat::Gauntlet(cue)).unwrap();
        for _ in 0..n {
            gauntlet::arrive(&mut g.tower, g.hero, &mut g.stats).unwrap();
        }
    }
    assert_eq!(g.stats.gold, MAX_SAVED_STAT);
}

#[test]
fn j_is_one_playing_turn_and_the_four_frame_coin_leaves_the_scene_on_pickup() {
    use crate::{
        app_state::AppState,
        game::{CurrentFloor, GamePlugin, Player},
        input::{InputPlugin, TurnIntent},
        render::{
            RenderPlugin, animation::SpriteAnimation, hud::EquipmentLabel, tiles::TileSprite,
        },
    };
    use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin};
    let r = banked_f1();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin));
    app.update();
    let hero = app
        .world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .unwrap();
    app.insert_resource(r.tower);
    app.world_mut()
        .entity_mut(hero)
        .insert((r.hero.at, r.stats));
    app.update();
    let press = |app: &mut App| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyJ);
        keys.press(KeyCode::ArrowUp); // Without priority this would immediately exit!
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::WizardHint));
    app.update();
    press(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 1);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    press(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 0);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&coin::ENTRY.at));
    let drawn: Vec<_> = app
        .world_mut()
        .query_filtered::<(Entity, &TilePos), With<TileSprite>>()
        .iter(app.world())
        .map(|(e, pos)| (e, *pos))
        .collect();
    assert_eq!(drawn.len(), 2);
    let item = drawn.iter().find(|(_, p)| *p == coin::ITEM.at).unwrap().0;
    assert_eq!(
        app.world()
            .get::<SpriteAnimation>(item)
            .unwrap()
            .frame_indices,
        [0, 1, 2, 3]
    );
    for step in std::iter::repeat_n(Right, 5).chain(std::iter::repeat_n(Down, 4)) {
        app.world_mut().write_message(TurnIntent::Move(step));
        app.update();
    }
    assert!(app.world().get_entity(item).is_err());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&coin::ITEM.at));
    let gear = app
        .world_mut()
        .query_filtered::<&Text, With<EquipmentLabel>>()
        .single(app.world())
        .unwrap();
    assert!(gear.contains("Lucky Coin") && !gear.contains("Down Flyer"));
}

#[test]
fn ordinary_coin_victory_with_one_gold_of_headroom_refuses_before_any_mutation() {
    use crate::game::stats::MAX_SAVED_STAT;
    let mut r = banked_f1();
    assert!(descend(&mut r, TurnRules::STANDARD));
    r.follow("R5 D4 U4 L5 U U3 R4 D2 L");
    assert_eq!(r.hero, loc(1, 8, 1));
    r.stats.gold = MAX_SAVED_STAT - 1; // Numeric boundary on the genuine earned-Coin board.
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), before);
    r.stats.gold -= 1;
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { gold_gained: 2, .. },
            ..
        }
    ));
    assert_eq!(r.stats.gold, MAX_SAVED_STAT);
    restore(&mut r);
}
