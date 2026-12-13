//! Isolate the encounter and both possible Red histories on rooted campaign
//! boards. Combat boundary stats and shortened return walks are test fixtures;
//! the native playthrough covers the actual prepared and underpowered heroes.
use super::{
    checkpoints::restore,
    red_entry::strong_stair,
    upper_corridors::{append, at_floor24, load, save},
    *,
};
use crate::game::{
    CombatOutcome,
    archmage::{self, BOSS, DOOR, PRIZES, WARNING},
    stats::MAX_SAVED_STAT,
    story::StoryBeat::ArchmageWarning,
    wizard::{self, high},
};
use serde_json::json;

fn funded() -> Run {
    let mut r = strong_stair(); // One unspent F37 Red; F49's door is still shut.
    r.hero = loc(25, 1, 0);
    (r.stats.health, r.stats.attack, r.stats.defense) = (4405, 601, 432);
    restore(&mut r);
    r.follow("R4");
    r
}
fn pay(r: &mut Run) {
    assert!(
        matches!(r.step(Up), ActionResult::OpenedDoor { at, color: DoorColor::Red } if at == DOOR.at)
    );
    assert_eq!((r.hero, r.stats.red_keys), (DOOR, 0));
    restore(r);
}
fn warning(r: &mut Run) {
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(ArchmageWarning)
    ));
    assert_eq!(r.hero, WARNING);
    // A queued move cannot step beyond the warning before confirmation.
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(ArchmageWarning)
    ));
    assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert_eq!(r.confirm(ArchmageWarning), Some(vec![WARNING]));
    assert!(r.confirm(ArchmageWarning).is_none());
    restore(r);
}
fn win(r: &mut Run) {
    r.follow("U2");
    let g = r.stats.gold;
    assert!(matches!(r.step(Up), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost:1920,gold_gained:1000 },
        opened_gate:Some(gate @ GateOpening::Archmage), dialogue:None, at
    } if at == BOSS.at && gate.cells() == PRIZES));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.red_keys),
        (BOSS, 2485, g + 1000, 0)
    );
    assert!(
        PRIZES
            .iter()
            .all(|s| r.tower.floor(25).get(s.at) == Some(&Tile::Item(ItemKind::RedKey)))
    );
    restore(r);
}

#[test]
fn four_individual_rewards_fund_later_f49_without_funding_their_own_admission() {
    let mut r = funded();
    pay(&mut r);
    warning(&mut r);
    win(&mut r);
    r.follow("D2 L");
    let first = save(&r);
    assert_eq!(first["archmage"]["paid"], "before_f49");
    assert_eq!(
        first["archmage"]["phase"]["defeated"]["claimed"],
        json!([null, "before_f49", null, null])
    );
    // Even with an arithmetically balanced wallet, this first prize cannot
    // stand in for the independently earned Red used to admit the hero.
    let mut cycle = first.clone();
    super::lower_magic_door::drop_delta(&mut cycle, loc(37, 6, 6));
    cycle["stats"]["red_keys"] = json!(0);
    assert!(load(cycle).is_err_and(|e| e.to_string().contains("unfunded red key")));
    r.hero = loc(49, 1, 0);
    assert!(matches!(
        r.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    restore(&mut r);
    let mut too_late = save(&r);
    too_late["archmage"]["phase"]["defeated"]["claimed"][1] = json!("after_f49_gate");
    assert!(load(too_late).is_err_and(|e| e.to_string().contains("unfunded red key")));
    r.hero = loc(25, 4, 3);
    for (route, red) in [("L", 1), ("R3", 2), ("R", 3)] {
        r.follow(route);
        assert_eq!(r.stats.red_keys, red);
        restore(&mut r);
    }
    assert_eq!(
        save(&r)["archmage"]["phase"]["defeated"]["claimed"],
        json!([
            "after_f49_gate",
            "before_f49",
            "after_f49_gate",
            "after_f49_gate"
        ])
    );
    r.follow("L2 U2 D2 R2");
    assert_eq!(r.stats.red_keys, 3);
    assert_eq!(r.tower.floor(49).get(wizard::RED_GATE.at), None);
}

#[test]
fn unpaid_inputs_weak_and_exact_lethal_melee_leave_a_safe_free_retreat() {
    let mut r = at_floor24();
    r.follow("U R4");
    assert_eq!(r.hero, loc(25, 5, 0));
    let before = save(&r);
    let powers = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert_eq!(save(&r), before);
    r.step(Left);
    assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    r.hero = loc(25, 5, 4);
    assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    assert!(r.tower.defeat_enemy(BOSS, archmage::ID).0.is_none());
    let mut r = funded();
    (r.stats.health, r.stats.attack, r.stats.defense) = (788, 254, 316);
    pay(&mut r);
    warning(&mut r);
    r.follow("U2");
    let attempt = |r: &mut Run, rules| {
        crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Up,
            rules,
            |_, _| panic!("rejected or assisted Archmage contact published strikes"),
        )
    };
    let unchanged = save(&r);
    assert!(matches!(
        attempt(&mut r, powers),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), unchanged);
    (r.stats.health, r.stats.attack, r.stats.defense) = (1920, 601, 432);
    let unchanged = save(&r);
    assert!(matches!(
        attempt(&mut r, powers),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), unchanged);
    r.stats.health += 1;
    let g = r.stats.gold;
    r.stats.gold = MAX_SAVED_STAT - 999;
    assert!(matches!(
        attempt(&mut r, TurnRules::STANDARD),
        ActionResult::ArchmageRewardLimit
    ));
    assert_eq!(r.hero, loc(25, 5, 4));
    r.stats.gold = g;
    r.stats.has_bomb = true;
    assert!(!high::use_bomb(&mut r.tower, &mut r.stats, r.hero));
    assert!(r.stats.has_bomb);
    r.stats.has_bomb = false;
    assert!(matches!(
        attempt(&mut r, powers),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 1920, .. },
            ..
        }
    ));
    assert_eq!(r.stats.health, 1);
    r.follow("D2");
    r.stats.red_keys = MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Left), ActionResult::ArchmageRewardLimit));
    assert_eq!(
        r.tower.floor(25).get(PRIZES[1].at),
        Some(&Tile::Item(ItemKind::RedKey))
    );
    r.stats.red_keys = 0;
    r.follow("D3 L4");
    assert_eq!(r.hero, loc(25, 1, 0));
    restore(&mut r);
}

#[test]
fn v18_and_older_cannot_assert_receipts_deltas_cold_poses_or_future_prizes() {
    let mut r = funded();
    let base = save(&r);
    pay(&mut r);
    let paid = save(&r);
    warning(&mut r);
    let warned = save(&r);
    win(&mut r);
    let won = save(&r);
    for snapshot in [&paid, &warned, &won] {
        let mut old = snapshot.clone();
        old["content"] = json!("tower-f01-f49-v18");
        assert!(load(old).is_err());
    }
    for era in ["tower-f01-f49-v17", "tower-f01-f49-v18"] {
        let mut old = base.clone();
        old["content"] = json!(era);
        assert!(load(old.clone()).is_ok());
        old["hero"] = json!(loc(25, 5, 4));
        assert!(load(old).is_err());
    }
    for site in [DOOR, WARNING, BOSS, PRIZES[0]] {
        let mut b = base.clone();
        append(&mut b, site, "empty");
        assert!(load(b).is_err());
    }
    for (source, pos) in [
        (&base, DOOR),
        (&base, loc(25, 5, 4)),
        (&paid, loc(25, 5, 4)),
        (&warned, BOSS),
        (&won, PRIZES[2]),
    ] {
        let mut b = source.clone();
        b["hero"] = json!(pos);
        assert!(load(b).is_err());
    }
    for (date, claims) in [
        ("after_f49_gate", json!([null, null, null, null])),
        ("before_f49", json!(["before_f40", null, null, null])),
        ("before_f49", json!([null, "after_f49_prize", null, null])),
        ("before_f49", json!([null, null, null])),
    ] {
        let mut b = won.clone();
        b["archmage"]["paid"] = json!(date);
        b["archmage"]["phase"]["defeated"]["claimed"] = claims;
        assert!(load(b).is_err());
    }
    let mut b = won.clone();
    b["stats"]["attack"] = json!(310);
    assert!(load(b).is_err());
    let mut b = won;
    b["stats"]["red_keys"] = json!(1);
    assert!(load(b).is_err());
}

#[test]
fn an_early_f25_key_can_pay_f38_but_a_later_pickup_cannot() {
    let mut r = super::knight_shield::at_stair(true); // F37: F34 key held, F38 still unpaid.
    assert_eq!(r.stats.red_keys, 1);
    r.hero = loc(25, 5, 0);
    (r.stats.health, r.stats.attack, r.stats.defense) = (4405, 601, 432);
    pay(&mut r);
    warning(&mut r);
    win(&mut r);
    r.follow("D2 L");
    assert_eq!(save(&r)["archmage"]["paid"], "before_f38");
    r.hero = loc(38, 1, 10);
    assert!(matches!(
        r.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    restore(&mut r);
    let mut too_late = save(&r);
    too_late["archmage"]["phase"]["defeated"]["claimed"][1] = json!("before_f40");
    assert!(load(too_late).is_err_and(|e| e.to_string().contains("unfunded red key")));
    r.hero = loc(25, 4, 3);
    r.step(Left);
    restore(&mut r);
    assert_eq!(
        save(&r)["archmage"]["phase"]["defeated"]["claimed"],
        json!(["before_f40", "before_f38", null, null])
    );
}

#[test]
fn archmage_strikes_withhold_the_four_loose_keys_until_field_playback_ends() {
    use crate::game::{TileChanged, TurnSound, tower::tests::boss_playback::Trial};
    use bevy::prelude::{KeyCode, Messages};
    let mut r = funded();
    pay(&mut r);
    warning(&mut r);
    r.follow("U2");
    let mut t = Trial::new(&save(&r));
    let dirty = |t: &mut Trial| {
        t.app
            .world_mut()
            .resource_mut::<Messages<TileChanged>>()
            .drain()
            .map(|tile| tile.0)
            .collect::<Vec<_>>()
    };
    assert!(t.frame(0, &[KeyCode::ArrowUp]).is_empty());
    assert_eq!(t.display(), Some((4405, 4500)));
    assert!(dirty(&mut t).is_empty());
    assert!(t.frame(239, &[]).is_empty());
    for beat in 0..31 {
        assert_eq!(
            t.frame(if beat == 0 { 1 } else { 160 }, &[]),
            [TurnSound::PresentedStrike]
        );
        let hero_hp = 4405 - 128 * ((beat + 1) / 2);
        let foe_hp = (4500_i32 - 291 * (beat / 2 + 1)).max(0);
        assert_eq!(t.display(), Some((hero_hp, foe_hp)));
        assert!(dirty(&mut t).is_empty());
    }
    assert!(t.frame(299, &[]).is_empty());
    assert!(dirty(&mut t).is_empty());
    assert!(t.frame(1, &[]).is_empty());
    assert_eq!(t.display(), None);
    assert_eq!(
        dirty(&mut t),
        [BOSS].into_iter().chain(PRIZES).collect::<Vec<_>>()
    );
    assert!(t.frame(2000, &[]).is_empty());
    assert!(dirty(&mut t).is_empty());
}
