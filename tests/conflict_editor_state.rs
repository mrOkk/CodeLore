use codelore::app::conflict_document::{Side, blocks, take_fragment};
#[test]
fn individual_marker_block_can_take_either_side() {
    let text = "prefix\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> branch\nsuffix\n";
    assert_eq!(blocks(text).len(), 1);
    assert_eq!(
        take_fragment(text, 0, Side::Theirs).unwrap(),
        "prefix\ntheirs\nsuffix\n"
    );
}
