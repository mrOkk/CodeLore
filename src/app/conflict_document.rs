use std::ops::Range;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}
#[derive(Clone, Debug)]
pub struct ConflictBlock {
    pub range: Range<usize>,
    pub ours: Range<usize>,
    pub theirs: Range<usize>,
}
pub fn blocks(text: &str) -> Vec<ConflictBlock> {
    let mut result = Vec::new();
    let mut pos = 0;
    let mut start = None;
    let mut ours_end = None;
    let mut theirs_start = None;
    for line in text.split_inclusive('\n') {
        let end = pos + line.len();
        if line.starts_with("<<<<<<<") {
            start = Some((pos, end));
            ours_end = None;
            theirs_start = None;
        } else if start.is_some() && line.starts_with("|||||||") {
            ours_end = Some(pos);
        } else if start.is_some() && line.starts_with("=======") {
            if ours_end.is_none() {
                ours_end = Some(pos);
            }
            theirs_start = Some(end);
        } else if line.starts_with(">>>>>>>")
            && let (Some((begin, ours)), Some(ours_end), Some(theirs)) =
                (start, ours_end, theirs_start)
        {
            result.push(ConflictBlock {
                range: begin..end,
                ours: ours..ours_end,
                theirs: theirs..pos,
            });
            start = None;
        }
        pos = end;
    }
    result
}
pub fn take_fragment(text: &str, index: usize, side: Side) -> Option<String> {
    let block = blocks(text).get(index)?.clone();
    let part = match side {
        Side::Ours => block.ours,
        Side::Theirs => block.theirs,
    };
    let mut output = String::new();
    output.push_str(&text[..block.range.start]);
    output.push_str(&text[part]);
    output.push_str(&text[block.range.end..]);
    Some(output)
}
