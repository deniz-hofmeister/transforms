//! `Registry::with_max_gap` and `with_max_gap_for`: what a limit refuses,
//! and which limit applies to a frame.

use super::lookup::{at, mount, registry_of, sample};
use crate::{LookupError, Registry, Stamp, Timestamp, Transform};
use alloc::vec::Vec;
use core::time::Duration;

fn nanos(count: u64) -> Duration {
    Duration::from_nanos(count)
}

fn exceeded(
    frame: &str,
    requested: i64,
    (before, after): (i64, i64),
    max_gap: u64,
) -> LookupError {
    LookupError::GapExceeded {
        frame: frame.into(),
        requested: at(requested),
        before: at(before),
        after: at(after),
        max_gap: nanos(max_gap),
    }
}

/// One sample of `parent <- child` at each of `stamps`.
fn stream(
    parent: &str,
    child: &str,
    stamps: &[i64],
) -> Vec<Transform> {
    stamps
        .iter()
        .map(|stamp| sample(parent, child, 1.0, *stamp))
        .collect()
}

/// The error of `parent <- child` at an instant; `None` if it is served.
fn error_at(
    registry: &Registry,
    parent: &str,
    child: &str,
    requested: i64,
) -> Option<LookupError> {
    registry.lookup(parent, child, at(requested)).err()
}

#[test]
fn without_a_limit_any_gap_is_interpolated() {
    let mut registry = Registry::unbounded();
    registry
        .insert_all(&stream("map", "base", &[i64::MIN, i64::MAX]))
        .unwrap();

    assert_eq!(error_at(&registry, "map", "base", 0), None);
}

#[test]
fn a_limit_refuses_the_inside_of_a_longer_gap_in_both_directions() {
    let mut registry = Registry::unbounded().with_max_gap(nanos(50));
    registry
        .insert_all(&stream("map", "base", &[0, 100, 150]))
        .unwrap();

    assert_eq!(
        registry.lookup("map", "base", at(40)),
        Err(exceeded("base", 40, (0, 100), 50))
    );
    assert_eq!(
        registry.lookup("base", "map", at(40)),
        Err(exceeded("base", 40, (0, 100), 50))
    );
    for served in [0, 100, 125, 150] {
        assert_eq!(error_at(&registry, "map", "base", served), None);
    }

    // A sample inside the gap closes it.
    registry.insert(&sample("map", "base", 1.0, 50)).unwrap();
    assert_eq!(error_at(&registry, "map", "base", 40), None);
}

#[test]
fn the_registry_limit_holds_for_every_dynamic_frame() {
    let mut registry = Registry::unbounded().with_max_gap(nanos(50));
    registry
        .insert_all(&stream("map", "base", &[0, 100]))
        .unwrap();
    registry
        .insert_all(&stream("map", "drone", &[0, 100]))
        .unwrap();
    registry.insert(&mount("map", "marker", 1.0)).unwrap();

    for child in ["base", "drone"] {
        assert_eq!(
            error_at(&registry, "map", child, 40),
            Some(exceeded(child, 40, (0, 100), 50))
        );
    }
    assert_eq!(error_at(&registry, "map", "marker", 40), None);
}

#[test]
fn the_limit_of_a_frame_wins_in_either_order_and_either_direction() {
    let registries = [
        Registry::unbounded()
            .with_max_gap(nanos(50))
            .with_max_gap_for("strict", nanos(10))
            .with_max_gap_for("loose", nanos(100)),
        Registry::unbounded()
            .with_max_gap_for("strict", nanos(10))
            .with_max_gap_for("loose", nanos(100))
            .with_max_gap(nanos(50)),
    ];
    for mut registry in registries {
        for child in ["strict", "loose", "other"] {
            registry
                .insert_all(&stream("map", child, &[0, 20, 120]))
                .unwrap();
        }

        assert_eq!(
            error_at(&registry, "map", "strict", 5),
            Some(exceeded("strict", 5, (0, 20), 10))
        );
        assert_eq!(error_at(&registry, "map", "other", 5), None);
        assert_eq!(
            error_at(&registry, "map", "other", 70),
            Some(exceeded("other", 70, (20, 120), 50))
        );
        assert_eq!(error_at(&registry, "map", "loose", 70), None);
    }
}

#[test]
fn a_limit_of_one_frame_leaves_the_others_unlimited() {
    let mut registry = Registry::unbounded().with_max_gap_for("arm", nanos(10));
    registry
        .insert_all(&stream("map", "base", &[0, 100]))
        .unwrap();
    registry
        .insert_all(&stream("base", "arm", &[0, 100]))
        .unwrap();

    assert_eq!(error_at(&registry, "map", "base", 40), None);
    assert_eq!(
        error_at(&registry, "map", "arm", 40),
        Some(exceeded("arm", 40, (0, 100), 10))
    );
}

#[test]
fn the_longest_duration_exempts_a_frame() {
    let mut registry = Registry::unbounded()
        .with_max_gap(Duration::ZERO)
        .with_max_gap_for("base", Duration::MAX);
    registry
        .insert_all(&stream("map", "base", &[i64::MIN, i64::MAX]))
        .unwrap();

    assert_eq!(error_at(&registry, "map", "base", 0), None);
}

#[test]
fn setting_a_limit_again_replaces_it() {
    let mut registry = Registry::unbounded()
        .with_max_gap(nanos(1))
        .with_max_gap(nanos(50))
        .with_max_gap_for("arm", nanos(1))
        .with_max_gap_for("arm", nanos(60));
    registry
        .insert_all(&stream("map", "base", &[0, 50, 101]))
        .unwrap();
    registry
        .insert_all(&stream("map", "arm", &[0, 60, 121]))
        .unwrap();

    assert_eq!(error_at(&registry, "map", "base", 40), None);
    assert_eq!(
        error_at(&registry, "map", "base", 70),
        Some(exceeded("base", 70, (50, 101), 50))
    );
    assert_eq!(error_at(&registry, "map", "arm", 40), None);
    assert_eq!(
        error_at(&registry, "map", "arm", 70),
        Some(exceeded("arm", 70, (60, 121), 60))
    );
}

#[test]
fn a_limit_set_late_applies_to_stored_samples() {
    let mut registry = Registry::unbounded();
    for child in ["base", "arm"] {
        registry
            .insert_all(&stream("map", child, &[0, 100]))
            .unwrap();
    }

    let registry = registry.with_max_gap_for("arm", nanos(10));
    assert_eq!(error_at(&registry, "map", "base", 40), None);
    assert_eq!(
        error_at(&registry, "map", "arm", 40),
        Some(exceeded("arm", 40, (0, 100), 10))
    );

    let registry = registry.with_max_gap(nanos(20));
    assert_eq!(
        error_at(&registry, "map", "base", 40),
        Some(exceeded("base", 40, (0, 100), 20))
    );
    assert_eq!(
        error_at(&registry, "map", "arm", 40),
        Some(exceeded("arm", 40, (0, 100), 10))
    );
}

#[test]
fn naming_a_frame_in_a_limit_does_not_make_it_known() {
    let mut registry = Registry::unbounded().with_max_gap_for("base", nanos(10));

    assert_eq!(
        error_at(&registry, "base", "base", 0),
        Some(LookupError::UnknownFrame {
            frame: "base".into()
        })
    );
    assert!(!registry.remove_frame("base"));
}

#[test]
fn a_limit_survives_draining_reparenting_and_removal() {
    let mut registry = Registry::unbounded().with_max_gap_for("base", nanos(50));
    let refused = Some(exceeded("base", 40, (0, 100), 50));
    let map = stream("map", "base", &[0, 100]);
    registry.insert_all(&map).unwrap();

    registry.remove_samples_through(Timestamp::MAX);
    registry.insert_all(&map).unwrap();
    assert_eq!(error_at(&registry, "map", "base", 40), refused);

    registry.reparent(&sample("odom", "base", 1.0, 0)).unwrap();
    registry.insert(&sample("odom", "base", 1.0, 100)).unwrap();
    assert_eq!(error_at(&registry, "odom", "base", 40), refused);

    assert!(registry.remove_frame("base"));
    registry.insert_all(&map).unwrap();
    assert_eq!(error_at(&registry, "map", "base", 40), refused);

    // Also through a spell as a static frame, where it has no effect.
    assert!(registry.remove_frame("base"));
    registry.insert(&mount("map", "base", 1.0)).unwrap();
    assert_eq!(error_at(&registry, "map", "base", 40), None);
    assert!(registry.remove_frame("base"));
    registry.insert_all(&map).unwrap();
    assert_eq!(error_at(&registry, "map", "base", 40), refused);
}

#[test]
fn a_gap_above_the_meeting_point_does_not_fail_the_lookup() {
    let mut registry = Registry::unbounded().with_max_gap(nanos(10));
    registry
        .insert_all(&stream("map", "base", &[0, 100]))
        .unwrap();
    registry.insert(&mount("base", "left", 1.0)).unwrap();
    registry.insert(&mount("base", "right", 1.0)).unwrap();

    assert_eq!(error_at(&registry, "left", "right", 40), None);
}

#[test]
fn an_exceeded_gap_is_reported_before_a_numerical_failure() {
    // `b` and `c` overflow when composed; `a`, further up, has the gap.
    let registry = registry_of(&[
        sample("root", "a", 1.0, 0),
        sample("root", "a", 1.0, 100),
        mount("a", "b", 1.0e308),
        mount("b", "c", 1.0e308),
    ]);
    assert_eq!(
        error_at(&registry, "root", "c", 40),
        Some(LookupError::NonFinite)
    );

    let registry = registry.with_max_gap(nanos(50));

    assert_eq!(
        error_at(&registry, "root", "c", 40),
        Some(exceeded("a", 40, (0, 100), 50))
    );
}

#[test]
fn each_leg_of_a_cross_time_lookup_respects_the_limit() {
    let mut registry = Registry::unbounded().with_max_gap(nanos(10));
    registry
        .insert_all(&stream("map", "base", &[0, 10, 100]))
        .unwrap();

    let across =
        |target, source| registry.lookup_across("base", at(target), "base", at(source), "map");
    assert!(across(5, 100).is_ok());
    assert_eq!(across(40, 5), Err(exceeded("base", 40, (10, 100), 10)));
    assert_eq!(across(5, 40), Err(exceeded("base", 40, (10, 100), 10)));
}

#[test]
fn latest_common_time_steps_back_out_of_a_gap() {
    // `arm` ends at 10, inside the gap of `base` between 2 and 12.
    let mut registry = Registry::unbounded();
    registry
        .insert_all(&stream("map", "base", &[1, 2, 12]))
        .unwrap();
    registry
        .insert_all(&stream("base", "arm", &[0, 5, 10]))
        .unwrap();
    assert_eq!(
        registry.latest_common_time("map", "arm"),
        Ok(Stamp::At(at(10)))
    );

    let registry = registry.with_max_gap_for("base", nanos(5));
    for (target, source) in [("map", "arm"), ("arm", "map")] {
        assert_eq!(
            registry.latest_common_time(target, source),
            Ok(Stamp::At(at(2)))
        );
        assert_eq!(error_at(&registry, target, source, 2), None);
    }

    // 2 now lies in a gap of `arm`, whose older end is before `base`
    // starts.
    let registry = registry.with_max_gap_for("arm", nanos(4));
    assert_eq!(
        registry.latest_common_time("map", "arm"),
        Err(LookupError::NoCommonTime {
            frame: "base".into(),
            earliest: at(1),
            latest: at(12),
            latest_possible: at(0),
        })
    );
}

#[test]
fn latest_common_time_alternates_between_limited_edges_until_they_agree() {
    // With a zero limit only stored instants are served, and the two
    // streams share only the first one.
    let mut registry = Registry::unbounded().with_max_gap(Duration::ZERO);
    registry
        .insert_all(&stream("map", "base", &[0, 1, 3, 5, 7]))
        .unwrap();
    registry
        .insert_all(&stream("base", "arm", &[0, 2, 4, 6, 8]))
        .unwrap();

    assert_eq!(
        registry.latest_common_time("map", "arm"),
        Ok(Stamp::At(at(0)))
    );
}
