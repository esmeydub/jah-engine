use super::*;
#[cfg(feature = "transformer-lab")]
use crate::transformer::{self, Advice};

#[cfg(feature = "transformer-lab")]
fn teacher(input: Signals) -> bool {
    transformer::observe(input) == Advice::ReplacementPressure
}

#[cfg(feature = "transformer-lab")]
#[test]
fn closed_catalog() {
    for kind in [
        Advice::Abstain,
        Advice::MethodReuse,
        Advice::HierarchyReuse,
        Advice::UnitReuse,
    ] {
        assert!(validate(kind == Advice::ReplacementPressure, 32, 64).is_none());
    }
}

#[test]
fn independent_raw_floor() {
    for (s, m) in [(0, 0), (31, 32), (32, 31), (32, 129), (32, usize::MAX)] {
        assert!(validate(true, s, m).is_none());
    }
    assert!(validate(true, 32, 128).is_some());
}

#[cfg(feature = "transformer-lab")]
#[test]
fn disabled_never_samples() {
    let mut p = Policy::default();
    p.consider(64, 64, || panic!(), teacher);
    p.charge(true, false);
    assert_eq!(p.outcome, Outcome::Idle);
}

#[cfg(feature = "transformer-lab")]
#[test]
fn decline_is_bounded() {
    let mut p = Policy::new(true);
    let mut calls = 0;
    for n in 0..500 {
        p.consider(
            n,
            n,
            || {
                calls += 1;
                [[17; 2]; 4]
            },
            teacher,
        );
    }
    assert_eq!(calls, CHECKS);
    assert_eq!(p.outcome, Outcome::Declined);
    assert!(!p.active());
}

#[cfg(feature = "transformer-lab")]
#[test]
fn expiry_is_final() {
    let mut p = Policy::new(true);
    p.consider(32, 64, || [[0, 0], [0, 0], [0, 0], [5, 8]], teacher);
    assert_eq!(p.outcome, Outcome::Approved);
    for _ in 0..PROBES {
        assert!(p.active());
        p.charge(false, false);
    }
    p.consider(128, 256, || panic!(), teacher);
    p.charge(true, false);
    assert!(!p.active());
    assert_eq!(p.outcome, Outcome::Approved);
}

#[cfg(feature = "transformer-lab")]
#[test]
fn cannot_force_plan_with_forged_share() {
    let mut p = Policy::new(true);
    p.consider(32, 500, || [[0, 0], [0, 0], [0, 0], [12, 16]], teacher);
    assert!(!p.active());
}

#[cfg(feature = "transformer-lab")]
#[test]
fn independent_sites_do_not_pool_evidence() {
    let mut p = Policy::new(true);
    for offset in 0..4 {
        for _ in 0..31 {
            p.record_with(offset, "add", true, teacher);
        }
    }
    assert!(!p.active());
    p.record_with(2, "add", true, teacher);
    assert!(p.matches(2, "add"));
    assert!(!p.matches(0, "add"));
    assert!(!p.matches(2, "other"));
}

#[cfg(feature = "transformer-lab")]
#[test]
fn low_yield_retires_plan() {
    let mut p = Policy::new(true);
    for _ in 0..32 {
        p.record_with(2, "add", true, teacher);
    }
    assert!(p.active());
    for _ in 0..31 {
        p.charge(false, true);
    }
    assert!(p.active());
    p.charge(false, true);
    assert!(!p.active());
    for _ in 0..64 {
        p.record_with(2, "add", true, teacher);
    }
    assert!(!p.active());
}

#[cfg(feature = "transformer-lab")]
#[test]
fn useful_plan_survives_window() {
    let mut p = Policy::new(true);
    for _ in 0..32 {
        p.record_with(2, "add", true, teacher);
    }
    for i in 0..32 {
        p.charge(i % 4 == 0, true);
    }
    assert!(p.active());
    assert_eq!(p.outcome, Outcome::Reused);
}

#[cfg(feature = "transformer-lab")]
#[test]
fn candidate_capacity_is_bounded() {
    let mut p = Policy::new(true);
    for offset in 0..100 {
        p.record_with(offset, "add", true, teacher);
    }
    assert_eq!(p.sites.len(), SITES);
    assert!(!p.active());
}

#[test]
fn learned_abstention_never_authorizes() {
    let mut p = Policy::new(true);
    for _ in 0..32 {
        p.record_with(2, "add", true, |_| false);
    }
    assert!(!p.active());
    assert_eq!(p.outcome, Outcome::Declined);
}
