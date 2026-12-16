use super::*;
use crate::game::{TileChanged, TurnSound, tower::tests::boss_playback::Trial};
use bevy::prelude::{KeyCode, Messages};

fn opened(r: &mut Run, dir: Direction, door: Location, landed: Location, color: DoorColor) {
    let mut after = r.stats;
    match color {
        DoorColor::Yellow => after.yellow_keys -= 1,
        DoorColor::Blue => after.blue_keys -= 1,
        DoorColor::Red => unreachable!(),
    }
    assert!(
        matches!(r.step(dir), ActionResult::OpenedDoor { at, color: paid }
        if at == door.at && paid == color)
    );
    assert_eq!((r.hero, r.stats), (landed, after));
    assert!(r.tower.floor(door.floor).get(door.at).is_none());
}

#[test]
fn treasury_owns_only_its_three_payments_and_projects_the_actual_landing() {
    let mut r = start();
    r.follow("D4");
    let landing = |r: &Run, door| plan_door_payment(&r.tower, r.hero, door, &r.stats);
    assert!(landing(&r, loc(47, 2, 0)).is_none());
    assert_eq!(landing(&r, YELLOW).unwrap().unwrap(), YELLOW);
    opened(&mut r, Right, YELLOW, YELLOW, DoorColor::Yellow);
    r.follow("R D2");
    assert_eq!(landing(&r, BLUE).unwrap().unwrap(), BLUE);
    opened(&mut r, Right, BLUE, BLUE, DoorColor::Blue);

    // Paying from inside requires a genuinely clear berth on the original anchor.
    r.follow("R2 U L U2");
    assert_eq!(r.hero, loc(47, 4, 6));
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!(r.hero, HIGH);
    assert_eq!(landing(&r, UPPER).unwrap().unwrap(), HIGH);
    opened(&mut r, Left, UPPER, HIGH, DoorColor::Yellow);
    restore(&mut r);
}

#[test]
fn upper_payment_checks_the_present_berth_not_the_next_wizard_step() {
    let mut r = start();
    r.follow("D4 R2 U2");
    let from = loc(47, 2, 7);
    assert_eq!(r.hero, from);
    // Model both exact boundaries on the genuine board, without relocating its caster.
    let before = save(&r);
    let healthy = r.stats;
    for yellow_keys in [0, healthy.yellow_keys] {
        let weak = PlayerStats {
            health: 300,
            yellow_keys,
            ..healthy
        };
        r.stats = weak;
        let refusal = r.step(Right);
        if yellow_keys == 0 {
            assert!(matches!(
                refusal,
                ActionResult::LockedDoor {
                    color: DoorColor::Yellow
                }
            ));
        } else {
            assert!(matches!(
                refusal,
                ActionResult::WizardRefused { hp_needed: 1 }
            ));
        }
        assert_eq!(r.stats, weak);
        // An unsafe modeled wallet/HP is not a valid checkpoint. With the
        // original stats restored, compare the full hero, board and phase.
        r.stats = healthy;
        assert_eq!(save(&r), before);
    }
    r.stats.health = 301;
    opened(&mut r, Right, UPPER, from, DoorColor::Yellow);
    assert!(matches!(r.tower.floor(47).get(HIGH.at), Some(Tile::Enemy(e)) if e.id == 27));
    // Even at 301, the next real step cannot pay the extra 200 and keep a retreat.
    let paid = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 200 }
    ));
    assert_eq!(save(&r), paid);
}

#[test]
fn ordinary_yellows_advance_and_spend_the_same_key_below_and_above_f40() {
    let mut early = Run::new();
    early.follow("U L R");
    let mut late = super::super::final_gauntlet::at_upstairs();
    late.follow("U D4");
    for (mut r, dir, door) in [(early, Up, loc(1, 5, 2)), (late, Down, loc(41, 5, 4))] {
        assert!(plan_door_payment(&r.tower, r.hero, door, &r.stats).is_none());
        assert_eq!(
            r.tower.floor(door.floor).get(door.at),
            Some(&Tile::Door(DoorColor::Yellow))
        );
        opened(&mut r, dir, door, door, DoorColor::Yellow);
    }
}

#[test]
fn refused_payments_emit_no_changed_tile_or_unlock_but_a_paid_door_emits_each_once() {
    let mut r = start();
    r.follow("D4 R2 U2");
    let mut t = Trial::new(&save(&r));
    let dirty = |t: &mut Trial| {
        t.app
            .world_mut()
            .resource_mut::<Messages<TileChanged>>()
            .drain()
            .map(|event| event.0)
            .collect::<Vec<_>>()
    };
    assert!(dirty(&mut t).is_empty());
    let configure = |t: &mut Trial, keys, hp| {
        let w = t.app.world_mut();
        let mut st = w.query::<&mut PlayerStats>().single_mut(w).unwrap();
        st.yellow_keys = keys;
        st.health = hp;
    };
    for (keys, hp) in [(0, 300), (1, 300)] {
        configure(&mut t, keys, hp);
        t.frame(200, &[]);
        assert!(t.frame(0, &[KeyCode::ArrowRight]).is_empty());
        assert!(dirty(&mut t).is_empty());
    }
    configure(&mut t, 1, 301);
    #[cfg(feature = "dev-tools")]
    for (no_clip, invulnerable) in [(true, false), (false, true)] {
        t.app.insert_resource(crate::dev_tools::DevTools(TurnRules {
            no_clip,
            invulnerable,
        }));
        t.frame(200, &[]);
        assert!(t.frame(0, &[KeyCode::ArrowRight]).is_empty());
        assert!(dirty(&mut t).is_empty());
        let w = t.app.world_mut();
        let st = w.query::<&PlayerStats>().single(w).unwrap();
        assert_eq!((st.yellow_keys, st.health), (1, 301));
        t.app
            .world_mut()
            .remove_resource::<crate::dev_tools::DevTools>();
    }
    t.frame(200, &[]);
    assert_eq!(t.frame(0, &[KeyCode::ArrowRight]), [TurnSound::Unlock]);
    assert_eq!(dirty(&mut t), [UPPER]);
    assert!(t.frame(200, &[]).is_empty());
    assert!(dirty(&mut t).is_empty());
}
