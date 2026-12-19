use crate::domain::operation::OutputEntry;
use std::collections::VecDeque;

#[derive(Default)]
pub struct OutputLog {
    entries: VecDeque<OutputEntry>,
    bytes: usize,
    pub truncated: bool,
}

impl OutputLog {
    pub fn push(&mut self, mut entry: OutputEntry) {
        const ENTRY_LIMIT: usize = 1024 * 1024;
        const LIMIT: usize = 8 * ENTRY_LIMIT;
        entry.command = crate::git::redaction::redact(&entry.command);
        entry.detail = crate::git::redaction::redact(&entry.detail);
        let prior = self
            .entries
            .iter()
            .filter(|old| old.operation_id == entry.operation_id)
            .map(|old| old.command.len() + old.detail.len())
            .sum::<usize>();
        let available = ENTRY_LIMIT.saturating_sub(prior + entry.command.len() + 32);
        if entry.detail.len() > available {
            let mut end = available;
            while !entry.detail.is_char_boundary(end) {
                end -= 1;
            }
            entry.detail.truncate(end);
            entry.detail.push_str("\n[output truncated]");
            self.truncated = true;
        }
        if entry.command.len() > ENTRY_LIMIT / 4 {
            let mut end = ENTRY_LIMIT / 4;
            while !entry.command.is_char_boundary(end) {
                end -= 1;
            }
            entry.command.truncate(end);
            self.truncated = true;
        }
        let size = entry.detail.len() + entry.command.len() + 128;
        self.bytes += size;
        self.entries.push_back(entry);
        while self.bytes > LIMIT {
            if let Some(old) = self.entries.pop_front() {
                self.bytes = self
                    .bytes
                    .saturating_sub(old.detail.len() + old.command.len() + 128);
                self.truncated = true;
            } else {
                break;
            }
        }
    }
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &OutputEntry> {
        self.entries.iter()
    }
    pub fn clear_repository(&mut self, repo: &crate::domain::ids::RepositoryId) {
        self.entries
            .retain(|entry| entry.repo_id.as_ref() != Some(repo));
        self.bytes = self
            .entries
            .iter()
            .map(|entry| entry.detail.len() + entry.command.len() + 128)
            .sum();
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.truncated = false;
    }
}
