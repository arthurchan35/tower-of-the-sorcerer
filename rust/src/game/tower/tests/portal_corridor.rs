//! F24 grants no key or fight. An earlier ordinary payment and a later
//! on-load projection must work in either order without dating a new reward.
use super::{
    checkpoints::restore,
    puppet_chamber::entrance,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    PuppetCue::{Challenge, Recognition},
    freeze, portal_corridor as portal,
    puppet::Plot18::{CorridorReady, PuppetRevealed},
    story::StoryBeat::Puppet,
};
use serde_json::{Value, json};

fn reveal(r: &mut Run) {
    r.follow("R4 U3");
    assert_eq!(freeze::use_charm(&mut r.tower, &r.stats, r.hero).len(), 3);
    r.follow("U2");
    r.confirm(Puppet(Challenge)).unwrap();
    r.confirm(Puppet(Recognition)).unwrap();
    assert_eq!(r.tower.plot18, Some(PuppetRevealed));
}

fn geometry(r: &Run, open: bool) {
    for y in 7..=9 {
        assert_eq!(
            r.tower.floor(24).get([5, y].into()),
            (!open).then_some(&Tile::Wall)
        );
    }
    for x in [4, 6] {
        assert_eq!(
            r.tower.floor(24).get([x, 10].into()),
            open.then_some(&Tile::Wall)
        );
    }
    assert_eq!(
        r.tower.floor(24).get([5, 10].into()),
        Some(&Tile::Blocker(Blocker::DormantPortal))
    );
}

fn assert_finish(r: &mut Run, to23: bool) {
    // An unsafe hero can still turn away from the newly active one-way portal.
    r.stats.health = 1;
    let before = save(r);
    assert!(matches!(r.step(Up), ActionResult::FinaleRefused { .. }));
    assert_eq!(save(r), before);
    restore(r);
    geometry(r, true);
    r.follow("D9 L4");
    assert_eq!(r.hero, portal::ENTRY);
    r.step(if to23 { Left } else { Up });
    assert_eq!(r.hero, if to23 { loc(23, 10, 9) } else { loc(25, 1, 0) });
    restore(r);
    assert_eq!(r.tower.plot18, Some(CorridorReady));
    geometry(r, true);
}

#[test]
fn authentic_early_or_late_payment_opens_the_same_gallery_exactly_once() {
    for early in [false, true] {
        let mut r = entrance(true);
        let start = r.stats;
        if early {
            r.follow("L U R4 U6");
            assert_eq!((r.hero, r.stats.red_keys), (loc(24, 5, 6), 3));
            let old = save(&r);
            assert!(matches!(r.step(Up), ActionResult::Bumped));
            assert_eq!(save(&r), old);
            geometry(&r, false);
            restore(&mut r);
            r.follow("D6 L4 U L");
        }
        assert_eq!(r.hero, loc(26, 1, 0));
        reveal(&mut r);
        restore(&mut r);
        geometry(&r, false);
        r.follow("D4 L5 U");
        assert_eq!(
            (r.hero, r.tower.plot18),
            (portal::ENTRY, Some(CorridorReady))
        );
        geometry(&r, true);
        let wallet = r.stats.red_keys;
        assert_eq!(wallet, if early { 0 } else { 1 });
        r.follow("R4 U9");
        assert_eq!(
            (r.hero, r.stats),
            (
                loc(24, 5, 9),
                PlayerStats {
                    red_keys: 0,
                    ..start
                }
            )
        );
        let current = save(&r);
        assert_eq!(
            current["cells"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| d["site"]["floor"] == 24)
                .count(),
            1
        );
        assert_eq!(current["plot18"], json!("corridor_ready"));
        assert_finish(&mut r, early);
    }
}

fn pending_v20() -> Value {
    let mut r = entrance(true);
    reveal(&mut r);
    let mut value = save(&r);
    value["content"] = json!("tower-f01-f49-v20");
    value
}

#[test]
fn v20_checks_the_closed_board_before_rehoming_a_genuine_east_rim_pose() {
    let pending = pending_v20();
    let mut off = load(pending.clone()).unwrap();
    assert_eq!(off.tower.plot18, Some(PuppetRevealed));
    geometry(&off, false);
    off.follow("D4 L5 U");
    assert_eq!(off.tower.plot18, Some(CorridorReady));
    geometry(&off, true);
    for (old, new) in [
        (loc(24, 6, 10), loc(24, 7, 10)),
        (portal::ENTRY, portal::ENTRY),
    ] {
        let mut v = pending.clone();
        v["hero"] = json!(old);
        let mut r = load(v).unwrap();
        assert_eq!(r.hero, new);
        assert_eq!(r.stats.red_keys, 1);
        assert_eq!(r.tower.plot18, Some(CorridorReady));
        geometry(&r, true);
        let first = save(&r);
        restore(&mut r);
        assert_eq!(save(&r), first);
    }
    for pos in [[4, 10], [5, 9], [5, 6], [5, 10]] {
        let mut v = pending.clone();
        v["hero"] = json!(loc(24, pos[0], pos[1]));
        assert!(load(v).is_err());
    }
}

#[test]
fn staged_geometry_requires_both_the_era_and_a_reachable_revelation() {
    let old = pending_v20();
    let mut v = old.clone();
    v["plot18"] = json!("corridor_ready");
    assert!(load(v).is_err());
    let mut v = old.clone();
    append(&mut v, portal::DOOR, "empty");
    v["stats"]["red_keys"] = json!(0);
    assert!(load(v).is_err());
    let mut v = old.clone();
    v["content"] = json!(checkpoint::CONTENT);
    v["hero"] = json!(portal::ENTRY);
    assert!(load(v).is_err()); // A current pending save cannot already stand on F24.
    let mut v = save(&entrance(true));
    v["plot18"] = json!("corridor_ready");
    assert!(load(v).is_err());
    let mut r = load(old).unwrap();
    r.follow("D4 L5 U");
    let ready = save(&r);
    for (s, val) in [
        (loc(24, 5, 7), "empty"),
        (loc(24, 5, 8), "empty"),
        (loc(24, 5, 9), "empty"),
        (loc(24, 4, 10), "wall"),
        (loc(24, 6, 10), "wall"),
        (loc(24, 5, 10), "empty"),
    ] {
        let mut v = ready.clone();
        append(&mut v, s, val);
        assert!(load(v).is_err());
    }
    for pos in [[5, 9], [4, 10], [6, 10], [5, 10]] {
        let mut v = ready.clone();
        v["hero"] = json!(loc(24, pos[0], pos[1]));
        assert!(load(v).is_err());
    }
    let mut refund = ready;
    append(&mut refund, portal::DOOR, "empty");
    assert!(load(refund).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_walk_around_the_mouth_or_enter_the_portal() {
    let mut r = entrance(true);
    r.follow("L U R4 U2");
    let debug = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(r.step_with(Left, debug), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Up, debug),
        ActionResult::OpenedDoor { .. }
    ));
    r.follow("U3");
    assert!(matches!(r.step_with(Up, debug), ActionResult::Bumped));
    r.follow("D6 R5 U10 L4");
    assert!(matches!(
        r.step_with(Left, debug),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantPortal
        }
    ));
    assert_eq!(r.tower.plot18, None);
}

/// Rule-test setup using the existing deterministic floor route; native QA
/// separately replays both an unedited weak slot and an earned trained slot.
pub(super) fn ready_mouth() -> Run {
    let mut r = entrance(true);
    reveal(&mut r);
    r.follow("D4 L5 U R4 U9");
    assert_eq!(r.hero, crate::game::finale::MOUTH);
    r
}
