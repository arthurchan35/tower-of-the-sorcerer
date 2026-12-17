//! Genuine route from the existing F47 replay via F39, back to the original
//! F1 Scepter and up the tower. No synthetic hero/visit seeds in the main route.
use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield, clock,
    down_flyer::{self as event, Phase},
    scepter,
    stats::MAX_SAVED_STAT,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn earned() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    let v = SLOT.get_or_init(build_earned);
    load(v.clone()).unwrap()
}

fn build_earned() -> Value {
    let mut r = super::clock_mirror::entrance();
    r.follow("U R U5 R D R2 D L2 D3 L2 D3 R3 U R2 D R4 D R"); // F40 bank → F39 on the descent.
    descend_f39_to_f1(&mut r);
    r.follow("R9 D7 L6 U5 L2 D L D7"); // Real southwestern pickup.
    assert!(r.tower.has_scepter());
    r.follow("U8 R3 D5 R6 U7 L9");
    r.follow("L D9 R3 U5 R U R2 D6 R3 U3 L10 D4 R4 U10 L3 D2 L2 U2 D4 R10 D5 U4 L10 U5 R U R4");
    r.follow("D2 R D7 L6 U2 R2 D3 R3 U R5 D2 L9 R9 L2 U2 L3 D3 U9 D9");
    r.follow("U R U2 R U7 L L U L4 D6 R5 D3 U9 D9 U4 D4 R5 U5 R5 U");
    r.follow("L U R9 L9 U9 R4 D R D9 U9 D9 U10 R5");
    r.follow(
        "L9 D8 R D R2 D R U L3 D2 L2 U9 R6 U R4 D9 L D L8 U L U9 R9 L D3 R D2 L D2 R D2 L3 U L U9",
    );
    assert_eq!(r.hero, event::NORTH);
    assert_eq!(
        (
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (3092, 601, 538, 576, 4, 1)
    );
    assert!(r.tower.has_mirror() && !r.tower.visited_f42);
    save(&r)
}
fn descend_f39_to_f1(r: &mut Run) {
    r.follow("U4 R U2 L U4 R L9 D L D9 R10 U9 L3 D L6 D9 R2 U2 R3 D2 L3 U L U8 L R9 L U L4 D10 L");
    r.follow("U9 D9 U9 L4 D L D9 R9 L8 U L U L");
    r.follow("D4 L10 U5 D4 U9 D9 U2 L4 U L U6 R U R4 R D6 L D3 U9");
    r.follow("D9 U2 R3 D3 R2 L9 R9 U L5 D2 L D L2 U3 L2 D3 R D R5 U7 L U3 L U L4");
    r.follow("D4 R10 D5 U4 L10 U5 D R2 U2 R3 D10 L5 U3 R10 D4 L2 U6 L2 D L D5 L4 U9");
    assert_eq!(r.hero, loc(1, 1, 10));
}

pub(super) fn banked_f1() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = earned();
            west(&mut r, true);
            wall(&mut r);
            r.follow("L R D3 L D L4 D3");
            assert!(clock::reflect(
                &mut r.tower,
                &mut r.hero,
                TurnRules::STANDARD
            ));
            r.follow("D U2"); // Pick up the separate Flyer; reach the north stair.
            assert!(r.tower.has_down_flyer());
            r.follow("U D9 R5");
            assert_eq!(r.hero, loc(39, 9, 0));
            descend_f39_to_f1(&mut r);
            r.follow("R9 D7 L5 D3");
            assert_eq!((r.hero, r.stats.gold), (loc(1, 5, 0), 836));
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn west(r: &mut Run, visit: bool) {
    if visit {
        r.follow("D9 R U4");
    } else {
        r.follow("D4");
    }
    assert_eq!(r.hero, loc(41, 5, 5));
    r.follow("L3 U4");
    assert!(
        matches!(r.step(Left),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{gold_gained:90,..},opened_gate:Some(GateOpening::One(s)),..} if s==event::EAST)
    );
    assert_eq!(r.tower.down_flyer, Some(Phase::Hidden));
    r.follow("R D4 R3");
}
fn wall(r: &mut Run) {
    r.follow("R4 U R U3");
    assert_eq!(r.hero, loc(41, 10, 9));
    assert!(matches!(r.step(Left), ActionResult::RevealedPassage { .. }));
}
fn page(r: &mut Run, d: Stair, rules: TurnRules) -> bool {
    let Ok(to) = scepter::travel(&r.tower, r.hero, d, rules) else {
        return false;
    };
    r.hero = to;
    true
}

#[test]
fn paid_separate_highs_cut_loose_flyer_cold_mirror_and_both_return_edges() {
    let mut r = earned();
    assert!(!page(&mut r, Stair::Up, TurnRules::STANDARD));
    west(&mut r, true);
    restore(&mut r);
    wall(&mut r);
    assert_eq!(r.stats.gold, 746);
    restore(&mut r);
    assert!(matches!(r.step(Left),ActionResult::Fought{
        opened_gate:Some(GateOpening::Pair([a,b])),outcome:CombatOutcome::PlayerWins{gold_gained:90,hp_lost:0},..
    } if [a,b]==[event::CUT,event::DROP]));
    assert!(!r.tower.has_down_flyer());
    assert_eq!(
        r.tower.floor(41).get(event::DROP.at),
        Some(&Tile::Item(ItemKind::DownFlyer))
    );
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys,
            r.stats.red_keys
        ),
        (3092, 836, 0, 0, 1)
    );
    restore(&mut r);
    r.follow("R D3 L D L4 D3");
    let ready = save(&r);
    for use_mirror in [false, true] {
        let mut r = load(ready.clone()).unwrap();
        if use_mirror {
            assert!(clock::reflect(
                &mut r.tower,
                &mut r.hero,
                TurnRules::STANDARD
            ));
            assert_eq!(r.hero, loc(41, 5, 8));
            assert!(!clock::reflect(
                &mut r.tower,
                &mut r.hero,
                TurnRules::STANDARD
            ));
        } else {
            r.step(Down);
            assert!(page(&mut r, Stair::Down, TurnRules::STANDARD));
            r.follow("U D");
        }
        restore(&mut r);
        assert!(matches!(
            r.step(Down),
            ActionResult::PickedUp {
                item: ItemKind::DownFlyer,
                ..
            }
        ));
        r.follow("U D U2");
        restore(&mut r);
        assert_eq!(r.tower.has_mirror(), !use_mirror);
        let bank = save(&r);
        assert_eq!(bank["down_flyer"], "held");
        assert!(page(&mut r, Stair::Up, TurnRules::STANDARD));
        assert_eq!(r.hero, event::F42);
        assert!(!page(&mut r, Stair::Up, TurnRules::STANDARD));
        r.step(Right);
        assert!(page(&mut r, Stair::Down, TurnRules::STANDARD));
        assert_eq!(r.hero, event::F40);
        assert!(!page(&mut r, Stair::Down, TurnRules::STANDARD));
        r.step(Up);
        assert_eq!(save(&r), bank);
    }
}

#[test]
fn unshielded_hidden_enemy_spells_on_arrival_not_reveal_and_retreats_to_the_real_wall() {
    let mut r = earned();
    west(&mut r, true);
    // Isolate the donor's armour check at the same proven route and strength.
    r.stats.shield = Some(Shield::JadeShield);
    r.follow("R4 U R U2");
    assert_eq!(r.hero, loc(41, 10, 8));
    let before = r.stats.health;
    assert!(
        matches!(r.step(Up),ActionResult::WardedDoor{hp_lost:200,shift:Some([a,b]),..}
        if (a,b)==(event::EAST,loc(41,8,9)))
    );
    assert_eq!(r.tower.down_flyer, Some(Phase::HiddenShifted));
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::RevealedPassage { .. }));
    assert_eq!(r.stats.health, before - 200);
    restore(&mut r);
    assert!(
        matches!(r.step(Left),ActionResult::WizardRetreated{hp_lost:200,changes:[a,b]} if [a,b]==[loc(41,8,9),loc(41,7,9)])
    );
    restore(&mut r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!(r.tower.down_flyer, Some(Phase::Pinned));
    assert_eq!(r.stats.health, before - 600);
    // The overlay and disappearance belong to the moved body, not the original shutter.
    let mut playback = super::boss_playback::Trial::new(&save(&r));
    assert!(
        playback
            .frame(0, &[bevy::prelude::KeyCode::ArrowLeft])
            .is_empty()
    );
    let battle = playback
        .app
        .world()
        .resource::<crate::game::melee::Playback>()
        .0
        .as_ref()
        .unwrap();
    assert_eq!(
        (battle.enemy, battle.landing),
        (loc(41, 7, 9), [7, 9].into())
    );
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            opened_gate: Some(GateOpening::Pair(_)),
            ..
        }
    ));
    assert_eq!(r.hero, loc(41, 7, 9));
    restore(&mut r);
}

#[test]
fn missing_credentials_weak_combat_or_capped_purse_never_mutate_the_second_high() {
    let mut r = earned();
    west(&mut r, false);
    wall(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::FlyerReturnNeeded));
    assert_eq!(save(&r), before);
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    let valid = save(&r);
    let mut no = valid.clone();
    super::lower_magic_door::drop_delta(&mut no, scepter::ITEM);
    let mut no = load(no).unwrap();
    let before = save(&no);
    assert!(matches!(no.step(Left), ActionResult::FlyerReturnNeeded));
    assert_eq!(save(&no), before);
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
    ] {
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), valid);
    }
    r.stats.gold = MAX_SAVED_STAT - 89;
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.stats.gold = 0;
    r.stats.attack = r.tower.down_high.stats.defense;
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
}

#[test]
fn paired_midpoint_never_swallow_pickup_and_exact_one_hp_refuses_before_consuming_it() {
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    r.step(Left);
    r.follow("R D3 L D L4 D3");
    assert!(clock::reflect(
        &mut r.tower,
        &mut r.hero,
        TurnRules::STANDARD
    ));
    // Dedicated boundary: restore the two original guards to the mature seed
    // (which legitimately cleared them) and take off the Sacred Shield.
    let base = Tower::bundled().unwrap();
    for x in [4, 6] {
        let s = loc(41, x, 7);
        r.tower.set(s, *base.floor(41).get(s.at).unwrap());
    }
    r.stats.shield = Some(Shield::JadeShield);
    r.stats.health = 1;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    // Use the real Bevy turn and render sets: halving must not replace the
    // pickup event, leave a stale item sprite or omit it from the inventory HUD.
    use crate::{
        game::{CurrentFloor, GamePlugin, Player, TileChanged},
        input::{InputPlugin, TurnIntent},
        render::{RenderPlugin, hud::EquipmentLabel, tiles::TileSprite},
    };
    use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin};
    r.stats.health = 3;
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
    app.insert_resource(r.tower)
        .insert_resource(CurrentFloor(41));
    app.world_mut()
        .entity_mut(hero)
        .insert((r.hero.at, r.stats));
    app.update();
    fn sprite(world: &mut World, s: Location) -> Option<Entity> {
        world
            .query_filtered::<(Entity, &TilePos), With<TileSprite>>()
            .iter(world)
            .find_map(|(e, at)| (*at == s.at).then_some(e))
    }
    let item = sprite(app.world_mut(), event::DROP).unwrap();
    let wall = sprite(app.world_mut(), event::CUT).unwrap();
    assert!(app.world().get::<Sprite>(item).unwrap().flip_y);
    let mut cursor = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    app.world_mut().write_message(TurnIntent::Move(Down));
    app.update();
    assert_eq!(
        cursor
            .read(app.world().resource::<Messages<TileChanged>>())
            .map(|m| m.0)
            .collect::<Vec<_>>(),
        [event::DROP]
    );
    assert!(
        app.world().get_entity(item).is_err() && sprite(app.world_mut(), event::DROP).is_none()
    );
    assert_eq!(sprite(app.world_mut(), event::CUT), Some(wall));
    assert!(app.world().resource::<Tower>().has_down_flyer());
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 1);
    assert!(
        app.world_mut()
            .query_filtered::<&Text, With<EquipmentLabel>>()
            .single(app.world())
            .unwrap()
            .contains("Down Flyer")
    );
}

#[test]
fn old_slots_own_no_new_receipt_or_tiles_and_other_heroes_are_not_roots() {
    let mut r = earned();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f50-v5");
    assert!(!load(old.clone()).unwrap().tower.visited_f42);
    for (key, value) in [
        ("visited_f42", json!(true)),
        ("down_flyer", json!("hidden")),
    ] {
        let mut bad = old.clone();
        bad[key] = value;
        assert!(load(bad).is_err());
    }
    for s in [
        event::WEST,
        event::EAST,
        event::CUT,
        event::DROP,
        loc(41, 8, 9),
    ] {
        let mut bad = old.clone();
        append(&mut bad, s, "empty");
        assert!(load(bad).is_err());
    }
    let mut bad = old.clone();
    bad["hero"] = json!(loc(41, 7, 9));
    assert!(load(bad).is_err());
    west(&mut r, true);
    wall(&mut r);
    r.step(Left);
    let good = save(&r);
    for wrong in ["arbitrary_wall", "hidden_shifted"] {
        let mut b = good.clone();
        b["down_flyer"] = json!(wrong);
        assert!(load(b).is_err());
    }
    for xy in [[10, 7], [10, 8], [10, 9], [6, 5], [5, 2], [2, 7]] {
        let mut b = good.clone();
        super::lower_magic_door::drop_delta(&mut b, loc(41, xy[0], xy[1]));
        assert!(load(b).is_err());
    }
    let mut b = good.clone();
    b.as_object_mut().unwrap().remove("visited_f42");
    assert!(load(b).is_err());
    let mut b = good;
    b["hero"] = json!(loc(41, 4, 7));
    assert!(load(b).is_err()); // Retired guard receipt is not a live hero root.
    let mut b = old;
    b["clock"]["mirror"] = json!("spent_f41");
    assert!(load(b).is_err());
}

#[test]
fn eastern_door_preflights_the_real_spell_and_two_apprentice_hits_before_debit() {
    let mut r = earned();
    west(&mut r, true);
    r.stats.shield = Some(Shield::JadeShield);
    r.follow("R4 U R U2");
    r.stats.health = 400;
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 401;
    assert!(matches!(
        r.step(Up),
        ActionResult::WardedDoor { hp_lost: 200, .. }
    ));
    restore(&mut r);
    r.follow("D3 L D L4");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), 1));
}

#[test]
fn developer_attempts_do_not_certify_reveal_collect_phase_or_teleport() {
    let mut r = earned();
    r.follow("D8");
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
    ] {
        r.step_with(Down, rules);
        assert!(!r.tower.visited_f42);
        r.step(Right);
    }
    r.follow("U8");
    west(&mut r, true);
    r.follow("R4 U R U3");
    let noclip = TurnRules {
        invulnerable: false,
        no_clip: true,
    };
    let hidden = save(&r);
    assert!(matches!(r.step_with(Left, noclip), ActionResult::Bumped));
    assert_eq!(save(&r), hidden);
    r.follow("L L R D3 L D L4");
    assert_eq!(r.hero, loc(41, 5, 5));
    let ground = save(&r);
    assert!(matches!(r.step_with(Up, noclip), ActionResult::Bumped));
    assert_eq!(save(&r), ground);
    r.follow("D3");
    assert!(!clock::reflect(&mut r.tower, &mut r.hero, noclip));
    r.step(Down);
    assert!(!page(&mut r, Stair::Down, noclip));
    assert!(page(&mut r, Stair::Down, TurnRules::STANDARD));
    r.follow("U D");
    let before = save(&r);
    assert!(matches!(r.step_with(Down, noclip), ActionResult::Bumped));
    assert_eq!(save(&r), before);
}

// Authenticate each pickup from the completed F40 stair and the paid west wing,
// before the West High moves or creates any Down Flyer state.
fn west_key_junction() -> Run {
    let mut r = earned();
    r.follow("D9 R U4 L3 U4");
    assert_eq!(r.hero, loc(41, 2, 9));
    assert_eq!(r.tower.down_flyer, None);
    assert_eq!(
        r.tower.floor(41).get(event::WEST_KEY.at),
        Some(&Tile::Item(ItemKind::BlueKey))
    );
    r
}

#[test]
fn west_ground_blue_is_one_stable_pickup_from_either_berth() {
    for (route, collect, leave, revisit) in [("U", Right, Down, Up), ("R", Up, Left, Right)] {
        let mut r = west_key_junction();
        r.follow(route);
        let before = save(&r);
        // A genuine v21 board has neither a credit nor a receipt here.
        let mut v21 = before.clone();
        v21["content"] = "tower-f01-f50-v21".into();
        r = load(v21).unwrap();
        assert_eq!(save(&r), before);
        let expected = PlayerStats {
            blue_keys: r.stats.blue_keys + 1,
            ..r.stats
        };
        assert!(matches!(
            r.step(collect),
            ActionResult::PickedUp { at, item: ItemKind::BlueKey } if at == event::WEST_KEY.at
        ));
        assert_eq!((r.hero, r.stats), (event::WEST_KEY, expected));
        let mut claim = before;
        append(&mut claim, event::WEST_KEY, "empty");
        claim["hero"] = json!(event::WEST_KEY);
        claim["stats"] = json!(expected);
        assert_eq!(save(&r), claim, "only the original ground item changes");
        r = load(claim.clone()).unwrap();
        assert!(matches!(r.step(leave), ActionResult::Moved { .. }));
        assert!(matches!(r.step(revisit), ActionResult::Moved { .. }));
        assert_eq!(save(&r), claim);
        r.follow("D L D4 R3 D5");
        assert_eq!((r.hero, r.stats), (event::F42, expected));
        assert_eq!(r.tower.down_flyer, None);
        assert_eq!(
            r.tower.floor(41).get([7, 10].into()),
            Some(&Tile::Item(ItemKind::BlueKey))
        );
        restore(&mut r);
    }
}

#[test]
fn west_blue_live_return_reserve_and_assistance_refuse_without_taking_it() {
    let mut r = west_key_junction();
    r.follow("U");
    let ordinary = save(&r);
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
        TurnRules {
            invulnerable: true,
            no_clip: true,
        },
    ] {
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), ordinary);
    }
    // Direct contact from a solid berth can only be a synthetic/debug pose.
    r.hero = loc(41, 4, 10);
    assert!(matches!(r.step(Left), ActionResult::Bumped));
    assert_eq!(r.hero, loc(41, 4, 10));
    r.hero = event::WEST_KEY_BERTHS[0];
    assert_eq!(save(&r), ordinary);
    r.stats.blue_keys = MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Right), ActionResult::KeyLimit));
    assert_eq!(r.hero, event::WEST_KEY_BERTHS[0]);
    assert_eq!(r.stats.blue_keys, MAX_SAVED_STAT as u32);
    r = load(ordinary).unwrap();
    // Deliberately isolate last-HP boundaries in the pure turn resolver;
    // there is no ordinary sub-201 HP approach to this berth.
    r.stats.shield = Some(Shield::JadeShield);
    r.stats.health = 200;
    let before = r.stats;
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), (event::WEST_KEY_BERTHS[0], before));
    assert_eq!(
        r.tower.floor(41).get(event::WEST_KEY.at),
        Some(&Tile::Item(ItemKind::BlueKey))
    );
    r.stats.health = 201;
    assert!(matches!(
        r.step(Right),
        ActionResult::PickedUp {
            item: ItemKind::BlueKey,
            ..
        }
    ));
    assert_eq!(r.stats.health, 201);
    let claim = save(&r);
    let mut weak = claim.clone();
    weak["stats"]["health"] = json!(200);
    assert!(load(weak).is_err());
    r = load(claim).unwrap();
    r.follow("D");
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!(r.stats.health, 1);
    r.follow("D4 R3 D5");
    assert_eq!(r.hero, event::F42);
    restore(&mut r);
}

#[test]
fn west_blue_checkpoint_rejects_fake_history_and_unpaid_access() {
    use super::lower_magic_door::drop_delta;
    let mut r = west_key_junction();
    r.follow("U");
    let before = save(&r);
    r.follow("R");
    let valid = save(&r);
    for header in ["tower-f01-f50-v21", "tower-f01-f50-v6"] {
        let mut old = valid.clone();
        old["content"] = header.into();
        assert!(load(old).is_err());
        let mut fake_pose = before.clone();
        fake_pose["content"] = header.into();
        fake_pose["hero"] = json!(event::WEST_KEY);
        assert!(load(fake_pose).is_err());
    }
    for (site, wallet) in [
        (loc(41, 4, 5), Some("blue_keys")),
        (loc(41, 2, 7), Some("yellow_keys")),
        (loc(41, 2, 6), None),
    ] {
        let mut fault = valid.clone();
        drop_delta(&mut fault, site);
        if let Some(wallet) = wallet {
            fault["stats"][wallet] = json!(fault["stats"][wallet].as_u64().unwrap() + 1);
        }
        assert!(load(fault).is_err(), "{site:?} is required before pickup");
    }
    let mut impossible = valid.clone();
    drop_delta(&mut impossible, event::WEST_KEY);
    append(&mut impossible, event::WEST_KEY, "wall");
    assert!(load(impossible).is_err());
    let mut duplicate = valid.clone();
    append(&mut duplicate, event::WEST_KEY, "empty");
    assert!(load(duplicate).is_err());
    let mut moved = valid.clone();
    drop_delta(&mut moved, event::WEST_KEY);
    append(&mut moved, loc(41, 7, 10), "empty");
    moved["hero"] = before["hero"].clone();
    assert!(
        load(moved).is_err(),
        "a west receipt cannot move to the unrevealed east pocket"
    );
}

mod blue_keys;

mod outer_cache;

mod northeast_potion;

mod northwest_cache;

mod southeast_cache;

mod upper_crossover;

mod inner_east;

mod connectors;

mod playback;
