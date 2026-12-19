use codelore::{
    domain::{history::CommitRecord, ids::ObjectId},
    history_graph::lanes::LaneBuilder,
};
fn oid(c: char) -> ObjectId {
    ObjectId::new(c.to_string().repeat(40)).unwrap()
}
fn record(c: char, parents: &[char]) -> CommitRecord {
    CommitRecord {
        oid: oid(c),
        parents: parents.iter().map(|&p| oid(p)).collect(),
        author: "A".into(),
        email: "a@example.invalid".into(),
        date: String::new(),
        committer_date: String::new(),
        subject: String::new(),
        message: String::new(),
        refs: vec![],
    }
}
#[test]
fn merge_preserves_parent_edges_across_pages() {
    let mut builder = LaneBuilder::default();
    let first = builder.append(&[record('a', &['b', 'c']), record('b', &['d'])]);
    let next = builder.append(&[record('c', &['d']), record('d', &[])]);
    assert_eq!(first[0].edges.len(), 2);
    assert!(next[0].edges.iter().any(|e| e.parent == oid('d')));
    assert_eq!(next.len(), 2);
}
