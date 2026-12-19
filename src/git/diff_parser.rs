use crate::domain::diff::{DiffLine, Hunk, LineKind};

pub fn parse(raw: &[u8]) -> (Vec<u8>, Vec<Hunk>, Option<String>) {
    let mut header = Vec::new();
    let mut hunks = Vec::<Hunk>::new();
    let mut old = 0;
    let mut new = 0;
    for line in raw.split_inclusive(|b| *b == b'\n') {
        if line.starts_with(b"@@ ") {
            let text = String::from_utf8_lossy(line)
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            let mut fields = text.split_whitespace();
            fields.next();
            old = fields
                .next()
                .and_then(|v| v.trim_start_matches('-').split(',').next())
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            new = fields
                .next()
                .and_then(|v| v.trim_start_matches('+').split(',').next())
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            hunks.push(Hunk {
                id: hunks.len(),
                header: text,
                old_start: old,
                new_start: new,
                raw: line.to_vec(),
                lines: Vec::new(),
                alignment: Vec::new(),
            });
        } else if let Some(hunk) = hunks.last_mut() {
            hunk.raw.extend_from_slice(line);
            let (kind, a, b) = match line.first() {
                Some(b'+') => {
                    let n = new;
                    new += 1;
                    (LineKind::Added, None, Some(n))
                }
                Some(b'-') => {
                    let n = old;
                    old += 1;
                    (LineKind::Removed, Some(n), None)
                }
                Some(b' ') => {
                    let a = old;
                    let b = new;
                    old += 1;
                    new += 1;
                    (LineKind::Context, Some(a), Some(b))
                }
                _ => (LineKind::Marker, None, None),
            };
            let body = if kind == LineKind::Marker {
                line
            } else {
                &line[1..]
            };
            hunk.lines.push(DiffLine {
                kind,
                old: a,
                new: b,
                text: String::from_utf8_lossy(body)
                    .trim_end_matches(['\r', '\n'])
                    .into(),
            });
        } else {
            header.extend_from_slice(line);
        }
    }
    for hunk in &mut hunks {
        hunk.alignment = crate::domain::diff::align_lines(&hunk.lines);
    }
    let text = String::from_utf8_lossy(&header);
    let unsupported = if text.contains("GIT binary patch") || text.contains("Binary files") {
        Some("Binary diff".into())
    } else if text.contains("rename from ")
        || text.contains("copy from ")
        || text.matches("diff --git ").count() > 1
    {
        Some("Renames and copies require a whole-file action".into())
    } else if text.contains("old mode ") || text.contains("new mode ") {
        Some("Mode change requires a whole-file action".into())
    } else {
        None
    };
    (header, hunks, unsupported)
}
