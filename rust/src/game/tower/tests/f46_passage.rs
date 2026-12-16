use super::{
    checkpoints::restore,
    upper_corridors::{load, save},
    *,
};
use crate::game::{
    Shield,
    tower::{
        f46_passage::{Berth, CONNECTOR as C, EAST},
        master_key,
    },
    wizard::{SYMMETRY_GATE as S, WARD_GATE as W, north_room::SOUTH},
};
use serde_json::json;

fn entry() -> Run {
    let r = super::east_approach::first_f46();
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(46, 10, 9), 1984, 151, 202, 769, 6, 1)
    );
    r
}
fn gate(r: &Run, p: Location) -> bool {
    r.tower.floor(p.floor).get(p.at) == Some(&Tile::Door(DoorColor::Yellow))
}
// Deliberately weak/no-key fixtures need not themselves be legal F5 saves.
// Compare the actual turn state rather than asking a rejected save to serialize.
fn observed(
    r: &Run,
) -> (
    Location,
    PlayerStats,
    std::collections::BTreeMap<TilePos, Tile>,
) {
    (
        r.hero,
        r.stats,
        r.tower.floor(46).iter().map(|(p, t)| (p, *t)).collect(),
    )
}

fn opened(r: &mut Run, dir: Direction, to: Location) {
    let before = r.stats;
    assert!(
        matches!(r.step(dir), ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==to.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            to,
            PlayerStats {
                yellow_keys: before.yellow_keys - 1,
                ..before
            }
        )
    );
}
#[test]
fn ward_first_reaches_the_real_key_and_f47_without_the_third_east_payment() {
    let mut r = entry();
    r.follow("D4 L4 D");
    assert_eq!((r.hero, r.stats.health), (loc(46, 6, 4), 1784));
    opened(&mut r, Down, C);
    restore(&mut r);
    assert!(gate(&r, EAST) && gate(&r, S));
    r.follow("D3");
    assert_eq!(r.hero, loc(46, 6, 0));
    assert_eq!(Berth::Treasury.routes(&r.tower).count(), 1);
    assert_eq!(Berth::Upstairs.routes(&r.tower).count(), 0);
    r.follow("L");
    restore(&mut r);
    r.follow("L5 U5 R4 D3 L2 U");
    assert!(r.tower.has_master_key());
    let held = save(&r);
    let mut key_branch = load(held.clone()).unwrap();
    assert_eq!(
        master_key::use_key(&mut key_branch.tower, r.hero, &r.stats, TurnRules::STANDARD).ok(),
        Some(vec![SOUTH])
    );
    restore(&mut key_branch);
    assert_eq!(save(&r), held); // This route actually paid W and C before collection.
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (master_key::ITEM, 1484, 1012, 2, 0)
    );
    restore(&mut r);
    r.follow("D R2 U3 L4 D5 R7");
    opened(&mut r, Right, S);
    r.follow("R2");
    assert_eq!((r.hero, r.stats.health), (loc(47, 9, 0), 1484));
    restore(&mut r);
    assert!(gate(&r, EAST));
    r.follow("R L D L3 U5 R4 U5");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(45, 9, 10), 984, 1012, 1)
    );
    restore(&mut r);
}
#[test]
fn direct_and_reverse_approaches_pay_once_and_weak_admission_is_atomic() {
    for (prefix, d, cost) in [("D8 L D L3 U2", Up, 200), ("D4 L4 D", Down, 400)] {
        let mut r = entry();
        r.follow(prefix);
        let before = r.stats;
        r.stats.yellow_keys = 0;
        let no_yellow = observed(&r);
        assert!(matches!(
            r.step(d),
            ActionResult::LockedDoor {
                color: DoorColor::Yellow
            }
        ));
        assert_eq!(observed(&r), no_yellow);
        r.stats = before;
        for rules in [
            TurnRules {
                no_clip: true,
                ..TurnRules::STANDARD
            },
            TurnRules {
                invulnerable: true,
                ..TurnRules::STANDARD
            },
        ] {
            let unchanged = observed(&r);
            assert!(matches!(r.step_with(d, rules), ActionResult::Bumped));
            assert_eq!(observed(&r), unchanged);
        }
        r.stats.health = cost;
        let old = observed(&r);
        assert!(matches!(
            r.step(d),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(observed(&r), old);
        r.stats.health += 1;
        opened(&mut r, d, C);
        restore(&mut r);
        r.stats.health = before.health;
        if matches!(d, Up) {
            r.follow("U U R");
            opened(&mut r, Right, W);
            r.follow("R2 U5");
            assert_eq!(
                (r.hero, r.stats.health, r.stats.yellow_keys),
                (loc(45, 9, 10), 1584, 0)
            );
            restore(&mut r);
        }
    }
}

#[test]
fn past_spend_keeps_its_original_catalogue_after_two_rewrites_and_later_hand_payment() {
    let mut r = super::master_key::held();
    r.follow("D R2 U3 L4 D5 R9 U R U4 L");
    let from = r.hero;
    let doors = master_key::use_key(&mut r.tower, from, &r.stats, TurnRules::STANDARD)
        .ok()
        .unwrap();
    assert_eq!(doors, [SOUTH, C, W]);
    let current = save(&r);
    let mut wrong = current.clone();
    wrong["content"] = json!("tower-f01-f50-v48");
    assert!(load(wrong).is_err());
    let mut old = current;
    old["master_key"]
        .as_object_mut()
        .unwrap()
        .remove("catalogue");
    assert!(load(old.clone()).is_err()); // historical catalogue never included the new door
    old["content"] = json!("tower-f01-f50-v48");
    old["master_key"]["doors"] = json!([[8, 5]]);
    super::lower_magic_door::drop_delta(&mut old, C);
    super::lower_magic_door::drop_delta(&mut old, SOUTH);
    let mut restored = load(old).unwrap();
    for _ in 0..2 {
        restore(&mut restored);
        assert!(gate(&restored, C));
    }
    assert_eq!(restored.stats, r.stats);
    restored.follow("L3 D");
    opened(&mut restored, Down, C);
    restore(&mut restored);
    assert_eq!(save(&restored)["master_key"]["doors"], json!([[8, 5]]));
}

#[test]
fn alternate_advice_can_be_heard_once_and_its_former_tile_is_real_ground() {
    use crate::game::{notepad::Elder, story::StoryBeat};
    let mut r = entry();
    r.follow("D4 L4 D3");
    assert_eq!(r.hero, loc(46, 6, 2));
    assert!(gate(&r, S) && gate(&r, EAST));
    let talk = StoryBeat::NotepadClue(Elder::Symmetry);
    let at = Elder::Symmetry.site();
    let lines = r.tower.notepad_entries().len();
    let carried = r.tower.has_notepad();
    assert!(matches!(r.step(Right), ActionResult::Dialogue(b) if b == talk));
    assert_eq!(r.confirm(talk), Some(vec![at]));
    assert!(r.confirm(talk).is_none());
    assert_eq!(
        r.tower.notepad_entries().len(),
        lines + usize::from(carried)
    );
    r.step(Right);
    assert_eq!(r.hero, at);
    restore(&mut r); // Validate the actor's original payer *before* using retired ground.
}

#[test]
fn no_outlet_is_not_a_zero_cost_walk_even_with_the_sacred_shield() {
    let mut r = entry();
    r.follow("D4 L4 D2");
    r.tower.set(W, Tile::Door(DoorColor::Yellow));
    r.stats.shield = Some(Shield::SacredShield);
    assert!(crate::game::wizard::admit(&r.tower, r.hero, &r.stats, 0, None).is_err());
    assert!(!crate::game::wizard::can_retreat(
        &r.tower, r.hero, &r.stats
    ));
    let remote = loc(47, 9, 0);
    assert!(crate::game::wizard::admit(&r.tower, remote, &r.stats, 0, None).is_err());
    assert!(
        crate::game::tower::checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err()
    );
}
