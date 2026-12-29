use super::{Positions, Sequence, V};
fn positions() -> Positions {
    Positions(vec![("$a".into(), 1), ("$a".into(), 3), ("$b".into(), 2)])
}
#[test]
fn remove_before_both() {
    let mut p = positions();
    p.edit("$a", 0, 1, 0);
    assert_eq!((p.0[0].1, p.0[1].1, p.0[2].1), (0, 2, 2));
}
#[test]
fn splice_over_current() {
    let mut p = positions();
    p.edit("$a", 1, 3, 2);
    assert_eq!((p.0[0].1, p.0[1].1), (1, 3));
}
#[test]
fn insert_before_both() {
    let mut p = positions();
    p.edit("$a", 0, 0, 4);
    assert_eq!((p.0[0].1, p.0[1].1), (5, 7));
}
#[test]
fn tail_insert() {
    let mut p = positions();
    p.edit("$a", 3, 0, 1);
    assert_eq!(p.0[1].1, 3);
}
#[test]
fn remove_all() {
    let mut p = positions();
    p.edit("$a", 0, 4, 0);
    assert_eq!((p.0[0].1, p.0[1].1), (0, 0));
}
#[test]
fn negative_splice() {
    let mut a = crate::PhpArray::new(4);
    for n in 0..4 {
        a.append(V::Int(n)).unwrap();
    }
    let mut p = positions();
    p.sequence(
        "$a",
        Sequence::Splice,
        &[V::Array(a), V::Int(-2), V::Int(1)],
    )
    .unwrap();
    assert_eq!((p.0[0].1, p.0[1].1), (1, 2));
}
