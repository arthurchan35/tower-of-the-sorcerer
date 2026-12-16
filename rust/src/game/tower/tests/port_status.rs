use super::*;
use data::map_info::PortStatus::{AsAuthored, Deferred};

fn map() -> Vec<MapResourceInfo> {
    data::load_map(include_str!("../../../../assets/data/map.json")).unwrap()
}

fn stats() -> HashMap<u32, EnemyStats> {
    data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap()
}

fn read(id: i32, rows: &[MapResourceInfo], stats: &HashMap<u32, EnemyStats>) -> Result<Floor> {
    let (floor, _) = read_floor(
        id,
        rows,
        stats,
        &properties(),
        PrisonBreak::bundled()?.ambush,
        CaptainChapter::bundled()?.trap(),
        ThiefPassage::bundled()?.thief,
    )?;
    Ok(floor)
}

fn row(rows: &mut [MapResourceInfo], floor: i32, at: [i32; 2]) -> &mut MapResourceInfo {
    rows.iter_mut()
        .find(|r| {
            r.level == floor && TilePos::from_origin_centered(r.point.x, r.point.y) == at.into()
        })
        .unwrap()
}

#[test]
fn bundled_holds_project_only_the_expected_families() {
    use std::collections::BTreeMap;
    let tower = Tower::bundled().unwrap();
    let mut by_floor = BTreeMap::new();
    for r in map().into_iter().filter(|r| r.port_status == Deferred) {
        let at = TilePos::from_origin_centered(r.point.x, r.point.y);
        let Some(Tile::Blocker(blocker)) = tower.floor(r.level).get(at) else {
            panic!(
                "held {:?} {} on F{} at {at:?} is live",
                r.kind, r.id, r.level
            );
        };
        let kind = match (r.kind, blocker) {
            (ResourceKind::Environment, Blocker::SealedGate(c)) if Some(*c) == key_color(r.id) => 0,
            (ResourceKind::Enemy, Blocker::DormantEnemy(id)) if *id == r.id => 1,
            (ResourceKind::Item, Blocker::DormantItem(id)) if *id == r.id => 2,
            (ResourceKind::Actor, Blocker::OldMan) if r.id == 45 => 3,
            other => panic!("mismatched source and held contact: {other:?}"),
        };
        by_floor.entry(r.level).or_insert([0; 4])[kind] += 1;
    }
    // Migration inventory, not a second list of playable coordinates.
    assert_eq!(by_floor, BTreeMap::from([(47, [1, 2, 0, 0])]));
}

#[test]
fn removing_one_hold_selects_the_ordinary_builder_not_a_floor_switch() {
    let stats = stats();
    for (id, at, expected) in [
        (47, [2, 0], Tile::Door(DoorColor::Yellow)),
        (
            47,
            [8, 8],
            Tile::Enemy(EnemyTile {
                id: 28,
                stats: stats[&28],
            }),
        ),
    ] {
        let mut rows = map();
        let src = row(&mut rows, id, at);
        assert_eq!(src.port_status, Deferred);
        src.port_status = AsAuthored;
        assert_eq!(
            read(id, &rows, &stats).unwrap().get(at.into()),
            Some(&expected)
        );
    }
}

#[test]
fn tags_cannot_turn_authored_or_unknown_objects_into_generic_blockers() {
    let stats = stats();
    for (id, at) in [
        (15, [5, 6]),  // layered Octopus/Pickaxe
        (41, [1, 10]), // solid script host
        (42, [5, 1]),  // scripted Captain
        (45, [2, 5]),  // ordinary Knight in the two-shelf crossover
        (45, [6, 1]),  // guard-linked seal
        (46, [7, 2]),  // active advice NPC
        (48, [2, 9]),  // dice-seal elder
        (48, [7, 3]),  // intentionally broken magic door
        (49, [5, 5]),  // court trigger
    ] {
        let mut rows = map();
        row(&mut rows, id, at).port_status = Deferred;
        assert!(
            read(id, &rows, &stats).is_err(),
            "incorrectly deferred F{id} {at:?}"
        );
    }
    let mut rows = map();
    row(&mut rows, 46, [2, 3]).port_status = Deferred;
    assert!(
        read(46, &rows, &stats).is_err(),
        "treasury lost its unique functional Master Key"
    );
}

#[test]
fn live_and_held_objects_still_require_the_original_rows_and_stats() {
    let mut rows = map();
    let mut catalog = stats();
    let bat = *row(&mut rows, 43, [9, 1]);
    rows.push(bat);
    assert!(read(43, &rows, &catalog).is_err()); // duplicate
    rows.pop();
    row(&mut rows, 43, [9, 1]).id = 28;
    assert!(read(43, &rows, &catalog).is_err()); // wrong original ID
    rows.retain(|r| !(r.level == 43 && r.point.x == 4. && r.point.y == -4.));
    assert!(read(43, &rows, &catalog).is_err()); // missing original bat
    catalog.remove(&2);
    assert!(read(46, &rows, &catalog).is_err()); // held red slime still needs stats
}

fn load_all(rows: &[MapResourceInfo]) -> Result<Tower> {
    Tower::load(
        serde_json::from_str(include_str!("../../../../assets/data/floor_links.json")).unwrap(),
        rows,
        &stats(),
        &properties(),
        PrisonBreak::bundled()?,
        GuardGates::bundled()?,
    )
}

#[test]
fn full_load_rejects_deferred_inputs_of_live_authored_events() {
    use ResourceKind::{Enemy, Environment, Item};

    let original = map();
    let pristine = load_all(&original).unwrap();
    assert_eq!(
        crate::game::wizard::pulse(pristine.floor(47), [7, 8].into(), None),
        200
    );

    // Supported ordinary types are not enough: the materialized role must
    // also satisfy its existing event owner. Exercise the complete load.
    let mut accepted = Vec::new();
    for (id, at, kind, resource, diagnostic) in [
        (41, [1, 9], Enemy, 27, "F41 Down Flyer High"),
        (41, [0, 7], Environment, 1, "F41 wing connectors"),
        (41, [0, 8], Environment, 1, "F41 wing connectors"),
        (41, [8, 7], Environment, 1, "F41 wing connectors"),
        (46, [6, 3], Environment, 1, "F46 passage mouths"),
        (46, [1, 10], Enemy, 27, "F46 northwest High"),
        (46, [8, 10], Environment, 2, "F46 northwest Blue root"),
        (46, [2, 10], Environment, 1, "F46 northwest Blue root"),
        (46, [2, 7], Environment, 1, "F46 northwest Blue root"),
        (46, [1, 7], Enemy, 26, "F46 northwest Blue root"),
        (47, [7, 9], Enemy, 27, "F47 east High"),
        (47, [7, 7], Environment, 1, "F47 east High"),
        (47, [3, 7], Environment, 1, "F47 treasury"),
        (47, [4, 7], Enemy, 27, "F47 treasury"),
        (47, [3, 3], Environment, 2, "F47 treasury"),
        (47, [2, 6], Enemy, 29, "F47 treasury"),
        (47, [5, 6], Enemy, 26, "F47 treasury"),
        (48, [1, 7], Environment, 2, "F48 northwest chamber"),
        (48, [1, 8], Enemy, 27, "F48 northwest chamber"),
        (48, [1, 10], Item, 6, "F48 northwest chamber"),
        (48, [6, 6], Enemy, 31, "F48 central Magic Guard ward"),
        (48, [6, 8], Enemy, 31, "F48 central Magic Guard ward"),
        (43, [3, 7], Enemy, 27, "F43"),
        (49, [4, 1], Enemy, 27, "expected guard 27"),
    ] {
        let mut rows = original.clone();
        let changed = row(&mut rows, id, at);
        assert_eq!(
            (changed.kind, changed.id, changed.port_status),
            (kind, resource, AsAuthored)
        );
        changed.port_status = Deferred;
        match load_all(&rows) {
            Ok(tower) => accepted.push((id, at, tower.floor(id).get(at.into()).copied())),
            Err(err) => {
                let message = format!("{err:#}");
                assert!(message.contains(diagnostic), "F{id} {at:?}: {message}");
                println!("F{id} {at:?}: {message}");
            }
        }
    }
    assert!(
        accepted.is_empty(),
        "authored roles accepted a port hold: {accepted:?}"
    );

    // The southwest High is still a legitimate ordinary port hold.
    {
        let at = [0, 2];
        assert_eq!(
            pristine.floor(47).get(at.into()),
            Some(&Tile::Blocker(Blocker::DormantEnemy(27)))
        );
        let mut rows = original.clone();
        row(&mut rows, 47, at).port_status = AsAuthored;
        assert!(matches!(
            load_all(&rows).unwrap().floor(47).get(at.into()),
            Some(Tile::Enemy(e)) if e.id == 27
        ));
    }
}
