//! The optional pocket costs a Yellow key, not an F41 plot or Golden Jar receipt.
use super::*;
use crate::game::{
    jar::{GOLDEN, GOLDEN_GATE},
    tower::master_key::BLUE as TREASURY_BLUE,
    wizard::{self, SYMMETRY_GATE as GATE},
};
use serde_json::Value;

const GUIDE: Elder = Elder::Symmetry;
const SITE: Location = GUIDE.site();
const TALK: StoryBeat = StoryBeat::NotepadClue(GUIDE);
const NOTE: &str = "f46_symmetry";

fn outside() -> Run {
    let mut r = super::super::south_passage::prepared();
    r.follow("L D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(46, 9, 0), 245, 2)
    );
    assert!(r.tower.ordinary_berths(SITE).next().is_none());
    r
}

fn pay(r: &mut Run) {
    let mut expected = save(r);
    assert!(
        matches!(r.step(Left), ActionResult::OpenedDoor { color: DoorColor::Yellow, at } if at == GATE.at)
    );
    append(&mut expected, GATE, "empty");
    expected["hero"] = json!(GATE);
    expected["stats"]["yellow_keys"] =
        json!(expected["stats"]["yellow_keys"].as_u64().unwrap() - 1);
    assert_eq!(save(r), expected);
    *r = load(expected).unwrap();
}

fn hear(r: &mut Run, direction: Direction) -> Value {
    let mut expected = save(r);
    assert!(matches!(r.step(direction), ActionResult::Dialogue(TALK)));
    assert_eq!(save(r), expected);
    assert_eq!(r.confirm(TALK), Some(vec![SITE]));
    assert!(r.confirm(TALK).is_none());
    append(&mut expected, SITE, "empty");
    if r.tower.has_notepad() {
        expected
            .as_object_mut()
            .unwrap()
            .entry("journal")
            .or_insert(json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(NOTE));
    }
    assert_eq!(save(r), expected);
    assert_eq!(save(&load(expected.clone()).unwrap()), expected);
    expected
}

fn refund(data: &mut Value, gate: Location) {
    let cells = data["cells"].as_array_mut().unwrap();
    let n = cells.len();
    cells.retain(|d| d["site"] != json!(gate));
    assert_eq!(cells.len() + 1, n);
    data["stats"]["yellow_keys"] = json!(data["stats"]["yellow_keys"].as_u64().unwrap() + 1);
}

#[test]
fn a_paid_f45_root_opens_two_advice_berths_without_paying_the_treasury_blue() {
    let mut r = outside();
    let before = save(&r);
    let snap = |r: &Run, site: Location| r.tower.floor(site.floor).get(site.at).cloned();
    assert_eq!(snap(&r, GATE), Some(Tile::Door(DoorColor::Yellow)));
    assert_eq!(snap(&r, TREASURY_BLUE), Some(Tile::Door(DoorColor::Blue)));
    assert_eq!(snap(&r, loc(46, 6, 3)), Some(Tile::Door(DoorColor::Yellow)));
    assert_eq!(
        snap(&r, loc(46, 2, 7)),
        Some(Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)))
    );
    assert_eq!(snap(&r, GOLDEN_GATE), Some(Tile::Door(DoorColor::Blue)));
    assert_eq!(
        snap(&r, GOLDEN.site),
        Some(Tile::Story(StoryBeat::GoldenJarOffer))
    );
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    pay(&mut r);
    assert_eq!(snap(&r, TREASURY_BLUE), Some(Tile::Door(DoorColor::Blue)));
    let berths = r.tower.ordinary_berths(SITE).collect::<Vec<_>>();
    assert_eq!(berths, [loc(46, 7, 1), loc(46, 6, 2)]);
    let paid = save(&r);
    for (route, direction, berth) in [("L U", Up, berths[0]), ("L2 U2", Right, berths[1])] {
        let mut r = load(paid.clone()).unwrap();
        r.follow(route);
        assert_eq!(r.hero, berth);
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
            assert!(matches!(
                r.step_with(direction, rules),
                ActionResult::Bumped
            ));
            assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, TALK, rules).is_none());
        }
        for pose in [
            SITE,
            loc(46, 7, 3),
            loc(46, 8, 2),
            GOLDEN.site,
            loc(47, 7, 1),
        ] {
            assert!(!notepad::can_touch(
                &r.tower,
                pose,
                SITE,
                TurnRules::STANDARD
            ));
        }
        let gone = hear(&mut r, direction);
        assert!(gone.get("journal").is_none());
        assert!(matches!(r.step(direction), ActionResult::Moved { .. }));
        assert_eq!(r.hero, SITE);
        r.follow("D2 R2 U R U9");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.yellow_keys, r.stats.gold),
            (loc(45, 9, 10), 45, 1, 569)
        );
    }
    // An adjacent F47 return landing does not certify a first approach.
    assert!(r.tower.early_landing(47, 46).is_some());
    assert_eq!(r.tower.links.remove(&loc(45, 10, 10)), Some(loc(46, 10, 9)));
    assert!(r.tower.ordinary_berths(GATE).next().is_none());
    assert!(r.tower.ordinary_berths(SITE).next().is_none());
}

#[test]
fn the_same_two_actual_spells_guard_payment_all_seven_cells_and_cold_restore() {
    let mut r = outside();
    let earned = r.stats;
    r.stats.health = 200; // Pure one-short boundary; not an earned approach.
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(r.hero, loc(46, 9, 0));
    assert_eq!(r.stats.yellow_keys, earned.yellow_keys);
    assert_eq!(
        r.tower.floor(46).get(GATE.at),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    r.stats.health = 201;
    pay(&mut r);
    r.follow("L U");
    let cleared = hear(&mut r, Up);
    let positions = [[8, 0], [7, 0], [6, 0], [7, 1], [6, 1], [6, 2], [7, 2]];
    for y in 0..11 {
        for x in 0..11 {
            let site = loc(46, x, y);
            assert_eq!(wizard::symmetry_room(site), positions.contains(&[x, y]));
            if !wizard::symmetry_room(site) {
                continue;
            }
            assert_eq!(wizard::minimum_after(&r.tower, site, None), 201);
            let mut v = cleared.clone();
            v["hero"] = json!(site);
            assert!(load(v.clone()).is_ok());
            v["stats"]["health"] = json!(200);
            assert!(load(v).is_err());
        }
    }
    r.follow("U D2 R2 U R U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}

#[test]
fn pre_v21_or_unpaid_unrooted_and_unfunded_claims_never_restore() {
    let mut r = outside();
    let before = save(&r);
    pay(&mut r);
    let gate = save(&r);
    r.follow("L U");
    let gone = hear(&mut r, Up);
    for v in [17, 18, 19, 20] {
        let tag = format!("tower-f01-f50-v{v}");
        let mut old = before.clone();
        old["content"] = json!(tag);
        assert_eq!(save(&load(old).unwrap()), before);
        for mut bad in [gate.clone(), gone.clone()] {
            bad["content"] = json!(tag);
            bad["hero"] = json!(loc(45, 9, 10));
            assert!(load(bad).is_err());
        }
        let mut bad = before.clone();
        bad["content"] = json!(tag);
        bad["hero"] = json!(loc(46, 6, 1));
        assert!(load(bad).is_err());
    }
    for site in [GATE, loc(46, 10, 3), loc(46, 10, 6), loc(46, 10, 8)] {
        for (mut bad, retired) in [(gate.clone(), false), (gone.clone(), true)] {
            bad["hero"] = json!(loc(45, 9, 10));
            refund(&mut bad, site);
            // Refunding the side gate can describe a legal earlier history only if
            // nobody in that room is claimed. Refunding an east gate cuts off the room.
            assert_eq!(load(bad).is_ok(), site == GATE && !retired);
        }
    }
    for (site, value) in [
        (loc(46, 5, 0), "empty"),
        (loc(46, 6, 3), "empty"),
        (loc(46, 7, 3), "empty"),
        (SITE, "healing_tip"),
    ] {
        let mut bad = gate.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    let mut bad = gone.clone();
    bad["journal"] = json!([NOTE]);
    assert!(load(bad).is_err());
    let mut bad = gone;
    bad["stats"]["yellow_keys"] = before["stats"]["yellow_keys"].clone();
    assert!(load(bad).is_err());
}

#[test]
fn two_held_pad_clues_keep_discovery_order_and_their_distinct_eras() {
    let mut r = super::super::sacred_shield::berth();
    r.step(Down);
    super::hidden_floor::from_f45_to_pad_and_back(&mut r);
    let earlier = StoryBeat::NotepadClue(Elder::HiddenFloor);
    assert!(matches!(r.step(Up),ActionResult::Dialogue(beat) if beat==earlier));
    r.confirm(earlier).unwrap();
    r.follow("L3 U6 R5 D8 L D");
    let before = save(&r);
    assert_eq!(before["journal"], json!(["f45_hidden_floor"]));
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v20");
    r = load(old.clone()).unwrap();
    assert_eq!(save(&r), before);
    old["content"] = json!("tower-f01-f50-v19");
    assert!(load(old).is_err());
    pay(&mut r);
    r.follow("L U");
    let live = save(&r);
    let gone = hear(&mut r, Up);
    assert_eq!(gone["journal"], json!(["f45_hidden_floor", NOTE]));
    let mut v21 = gone.clone();
    v21["content"] = json!("tower-f01-f50-v21");
    assert_eq!(save(&load(v21).unwrap()), gone);

    assert_eq!(
        r.tower.notepad_entries().collect::<Vec<_>>(),
        [Elder::HiddenFloor.line(), GUIDE.line()]
    );
    for (source, notes) in [
        (&live, json!([NOTE])),
        (&gone, json!([NOTE, NOTE])),
        (&gone, json!(["f46_mirror"])),
    ] {
        let mut bad = source.clone();
        bad["journal"] = notes;
        assert!(load(bad).is_err());
    }
    for mut bad in [before, gone] {
        bad["content"] = json!("tower-f01-f50-v20");
        bad["journal"] = json!([NOTE]);
        assert!(load(bad).is_err());
    }
}
