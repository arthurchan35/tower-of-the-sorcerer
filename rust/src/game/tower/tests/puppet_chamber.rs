//! Unit fixtures shorten travel and boost combat stats. Keys and the charm
//! themselves are earned from their normal owners. No equipment is a plot flag.
use std::{collections::HashSet, sync::OnceLock};

use super::{
    checkpoints::restore,
    red_entry::strong_stair,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    PuppetCue::{Challenge, Recognition},
    freeze, puppet,
    story::StoryBeat::{ArchmageWarning, Puppet},
};
use serde_json::{Value, json};

fn entrance(charm: bool) -> Run {
    static SLOTS: [OnceLock<Value>; 2] = [OnceLock::new(), OnceLock::new()];
    load(
        SLOTS[charm as usize]
            .get_or_init(|| {
                let mut r = strong_stair(); // From the F37 Red; F49's gate is still closed.
                (r.stats.attack, r.stats.defense) = (601, 600);
                if charm {
                    r.hero = loc(35, 5, 3);
                    r.follow("U2");
                    assert!(r.stats.has_freeze_charm);
                }
                r.hero = loc(25, 1, 0);
                r.follow("R4 U2");
                r.confirm(ArchmageWarning).unwrap();
                r.follow("U3 D2 L2 R4 L2 D3 L5");
                assert_eq!((r.hero, r.stats.red_keys), (loc(26, 1, 0), 4));
                let mut v = save(&r);
                v["content"] = json!("tower-f01-f49-v19");
                v
            })
            .clone(),
    )
    .unwrap()
}

fn freeze_at(r: &mut Run) -> Vec<Location> {
    freeze::use_charm(&mut r.tower, &r.stats, r.hero)
}

fn paid(r: &mut Run) {
    let old = r.stats;
    r.follow("R4");
    for (i, &door) in puppet::DOORS.iter().enumerate() {
        assert!(
            matches!(r.step(Up), ActionResult::OpenedDoor {at,color: DoorColor::Red} if at==door.at)
        );
        assert_eq!(
            (r.hero, r.stats),
            (
                door,
                PlayerStats {
                    red_keys: old.red_keys - i as u32 - 1,
                    ..old
                }
            )
        );
        restore(r);
    }
}

fn approach(r: &mut Run) {
    paid(r);
    assert!(matches!(r.step(Up), ActionResult::Lava));
    let old = (r.hero, r.stats);
    let actual: HashSet<_> = freeze_at(r).into_iter().collect();
    assert_eq!(
        actual,
        [loc(26, 4, 3), loc(26, 5, 4), loc(26, 6, 3)]
            .into_iter()
            .collect()
    );
    assert_eq!((r.hero, r.stats), old);
    assert!(freeze_at(r).is_empty());
    r.step(Up);
    assert_eq!(r.hero, loc(26, 5, 4));
    restore(r);
}

#[test]
fn both_confirmations_from_real_ground_leave_the_actor_stats_and_return_unchanged() {
    let mut r = entrance(true);
    approach(&mut r);
    let before = save(&r);
    assert!(r.confirm(Puppet(Recognition)).is_none());
    for _ in 0..2 {
        assert!(matches!(
            r.step(Up),
            ActionResult::Dialogue(Puppet(Challenge))
        ));
        assert!(r.confirm(Puppet(Recognition)).is_none());
        assert!(matches!(
            r.step(Down),
            ActionResult::Dialogue(Puppet(Challenge))
        ));
        assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        let previous = r.tower.plot18;
        let challenge = crate::game::story::confirm(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Puppet(Challenge),
            TurnRules::STANDARD,
        )
        .unwrap();
        assert_eq!(challenge.next, Some(Puppet(Recognition)));
        assert!(challenge.changes.is_empty());
        assert_eq!(r.tower.plot18, previous);
        assert!(r.confirm(Puppet(Challenge)).is_none());
        assert!(matches!(
            r.step(Right),
            ActionResult::Dialogue(Puppet(Recognition))
        ));
        assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert_eq!(r.confirm(Puppet(Recognition)), Some(vec![]));
        assert!(r.confirm(Puppet(Recognition)).is_none());
        assert_eq!(
            r.tower.floor(26).get(puppet::ACTOR.at),
            Some(&puppet::ACTOR_TILE)
        );
        let mut expected = before.clone();
        expected["plot18"] = json!("puppet_revealed");
        assert_eq!(save(&r), expected);
        restore(&mut r);
    }
    r.follow("D4 L5");
    assert_eq!(r.hero, loc(25, 1, 0));
    r.step(Up);
    assert_eq!(r.hero, loc(24, 1, 0));
    restore(&mut r);
    assert_eq!(r.stats.red_keys, 1);
    assert_eq!(
        r.tower.floor(24).get([5, 3].into()),
        Some(&Tile::Blocker(Blocker::SealedGate(DoorColor::Red)))
    );
    assert_eq!(
        r.tower.floor(24).get([5, 10].into()),
        Some(&Tile::Blocker(Blocker::DormantPortal))
    );
    for row in 7..=9 {
        assert_eq!(r.tower.floor(24).get([5, row].into()), Some(&Tile::Wall));
    }
}

#[test]
fn the_hero_can_thaw_a_different_route_and_talk_from_the_west() {
    let mut r = entrance(true);
    approach(&mut r);
    freeze_at(&mut r); // From (5,4), clear both flanks without moving.
    r.step(Left);
    freeze_at(&mut r); // Reach the west of the doll by a separate whole batch.
    r.step(Up);
    assert_eq!(r.hero, loc(26, 4, 5));
    restore(&mut r);
    assert!(matches!(
        r.step(Right),
        ActionResult::Dialogue(Puppet(Challenge))
    ));
    r.confirm(Puppet(Challenge)).unwrap();
    r.confirm(Puppet(Recognition)).unwrap();
    restore(&mut r);
    assert_eq!(r.hero, loc(26, 4, 5));
}

#[test]
fn missing_charm_or_spent_keys_allow_partial_door_payments_and_free_retreat() {
    let mut r = entrance(false);
    paid(&mut r);
    let before = save(&r);
    assert!(freeze_at(&mut r).is_empty());
    assert!(matches!(r.step(Up), ActionResult::Lava));
    assert_eq!(save(&r), before);
    r.follow("D3 L5");
    assert_eq!(r.hero, loc(25, 1, 0));
    restore(&mut r);

    // No F25 receipt or Freeze required to spend the single F37 key.
    let mut r = strong_stair();
    r.hero = loc(26, 1, 0);
    r.follow("R4 U");
    assert_eq!((r.hero, r.stats.red_keys), (puppet::DOORS[0], 0));
    let paid = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert_eq!(save(&r), paid);
    restore(&mut r);
    r.follow("D L5");
    assert_eq!(r.hero, loc(25, 1, 0));
    restore(&mut r);
}

#[test]
fn checkpoint_rejects_reversed_or_unfunded_doors_torn_thaws_unearned_reveal_and_legacy_claims() {
    let mut r = entrance(true);
    let baseline = save(&r);
    approach(&mut r);
    let near = save(&r);
    let mut old = baseline.clone();
    old["content"] = json!("tower-f01-f49-v19");
    assert!(load(old.clone()).is_ok());
    for coord in [puppet::DOORS[0], loc(26, 5, 4), puppet::ACTOR] {
        let mut v = old.clone();
        v["hero"] = json!(coord);
        assert!(load(v).is_err());
    }
    for removed in [
        vec![puppet::DOORS[1]],
        vec![puppet::DOORS[0], puppet::DOORS[2]],
    ] {
        let mut v = baseline.clone();
        v["stats"]["red_keys"] = json!(4 - removed.len());
        for s in removed {
            append(&mut v, s, "empty");
        }
        assert!(load(v).is_err());
    }
    let mut unpaid = baseline.clone();
    append(&mut unpaid, puppet::DOORS[0], "empty");
    assert!(load(unpaid).is_err());
    let mut f25cycle = near.clone();
    f25cycle["stats"]["red_keys"] = json!(0);
    super::lower_magic_door::drop_delta(&mut f25cycle, loc(37, 6, 6));
    assert!(load(f25cycle).is_err_and(|e| e.to_string().contains("unfunded red")));
    for s in [loc(26, 4, 3), loc(26, 5, 4), loc(26, 6, 3)] {
        let mut v = near.clone();
        v["hero"] = json!(loc(26, 1, 0));
        super::lower_magic_door::drop_delta(&mut v, s);
        assert!(load(v).is_err());
    }
    for s in [loc(26, 5, 6), loc(26, 4, 1), puppet::ACTOR] {
        let mut v = near.clone();
        append(&mut v, s, "empty");
        assert!(load(v).is_err());
    }
    for mut v in [baseline.clone(), {
        let mut r = entrance(false);
        paid(&mut r);
        save(&r)
    }] {
        v["plot18"] = json!("puppet_revealed");
        assert!(load(v).is_err());
    }
    for era in ["tower-f01-f49-v18", "tower-f01-f49-v19"] {
        let mut v = near.clone();
        v["hero"] = json!(loc(26, 1, 0));
        v["content"] = json!(era);
        assert!(load(v).is_err());
    }
    let mut v = old;
    append(&mut v, puppet::DOORS[0], "empty");
    v["stats"]["red_keys"] = json!(3);
    assert!(load(v).is_err()); // Old content with a balanced but never playable first payment.
    let mut plot = near;
    plot["plot18"] = json!("puppet_revealed");
    assert!(load(plot.clone()).is_ok());
    plot["plot18"] = json!("recognition");
    assert!(load(plot).is_err());
}

#[test]
fn dev_phasing_cannot_pay_from_a_wall_or_speak_from_a_lava_island() {
    let mut r = entrance(true);
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.follow("R3");
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    r.hero = loc(26, 4, 1);
    let stats = r.stats;
    assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
    assert_eq!(r.stats, stats);
    r.hero = loc(26, 5, 4);
    for fake_ground in [false, true] {
        if fake_ground {
            r.tower.clear(r.hero);
        }
        assert!(freeze_at(&mut r).is_empty());
        assert!(matches!(
            r.step_with(Up, rules),
            ActionResult::BlockedBy {
                blocker: Blocker::Princess
            }
        ));
        assert!(r.confirm(Puppet(Recognition)).is_none());
    }
    assert_eq!(r.tower.plot18, None);
}
