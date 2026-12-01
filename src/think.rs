//! Splits model text into the answer and a thinking block.
//!
//! Tags may arrive cut between chunks. A reasoning field from the API wins:
//! tag bodies are then removed from the answer and not shown a second time.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Content,
    Think,
}

const OPEN: &[&str] = &["<think>", "<thinking>"];
const CLOSE: &[&str] = &["</think>", "</thinking>"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Split {
    pub content: String,
    pub reasoning: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ThinkSplit {
    phase: Phase,
    saw_field: bool,
}

impl Default for ThinkSplit {
    fn default() -> Self {
        Self::new()
    }
}

impl ThinkSplit {
    pub fn new() -> Self {
        Self {
            phase: Phase::Content,
            saw_field: false,
        }
    }

    /// The API already sent a reasoning field, so tag bodies are discarded.
    pub fn saw_field(&mut self) {
        self.saw_field = true;
    }

    pub fn push(&mut self, pending: &mut String, text: &str) -> Split {
        pending.push_str(text);
        self.drain(pending, false)
    }

    pub fn finish(&mut self, pending: &mut String) -> Split {
        self.drain(pending, true)
    }

    fn drain(&mut self, pending: &mut String, finish: bool) -> Split {
        let mut content = String::new();
        let mut reasoning = String::new();

        loop {
            let tags = match self.phase {
                Phase::Content => OPEN,
                Phase::Think => CLOSE,
            };

            if let Some((start, end)) = find_tag(pending, tags) {
                let before = pending[..start].to_string();
                pending.drain(..end);
                match self.phase {
                    Phase::Content => content.push_str(&before),
                    Phase::Think => reasoning.push_str(&before),
                }
                self.phase = match self.phase {
                    Phase::Content => Phase::Think,
                    Phase::Think => Phase::Content,
                };
                continue;
            }

            if finish {
                match self.phase {
                    Phase::Content => content.push_str(pending),
                    Phase::Think => reasoning.push_str(pending),
                }
                pending.clear();
            } else {
                let hold = partial_suffix_len(pending, tags);
                let emit_until = pending.len() - hold;
                let before = pending[..emit_until].to_string();
                pending.drain(..emit_until);
                match self.phase {
                    Phase::Content => content.push_str(&before),
                    Phase::Think => reasoning.push_str(&before),
                }
            }
            break;
        }

        if self.saw_field {
            reasoning.clear();
        }

        Split { content, reasoning }
    }
}

/// Whole-string extract used by the JSON import.
pub fn extract(text: &str) -> (String, String) {
    let mut splitter = ThinkSplit::new();
    let mut pending = String::new();
    let mid = splitter.push(&mut pending, text);
    let end = splitter.finish(&mut pending);
    let mut content = mid.content;
    content.push_str(&end.content);
    let mut reasoning = mid.reasoning;
    reasoning.push_str(&end.reasoning);
    (content, reasoning)
}

fn find_tag(text: &str, tags: &[&str]) -> Option<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let mut best: Option<(usize, usize)> = None;
    for tag in tags {
        if let Some(index) = lower.find(tag) {
            let end = index + tag.len();
            if best.map(|(at, _)| index < at).unwrap_or(true) {
                best = Some((index, end));
            }
        }
    }
    best
}

fn partial_suffix_len(text: &str, tags: &[&str]) -> usize {
    let max = tags.iter().map(|tag| tag.len()).max().unwrap_or(0);
    let mut best = 0;
    for len in 1..max {
        if len > text.len() {
            break;
        }
        let start = text.len() - len;
        if !text.is_char_boundary(start) {
            continue;
        }
        let suffix = text[start..].to_ascii_lowercase();
        if tags.iter().any(|tag| tag.starts_with(&suffix)) {
            best = len;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_split_across_chunks() {
        let mut splitter = ThinkSplit::new();
        let mut pending = String::new();
        let first = splitter.push(&mut pending, "<thi");
        let second = splitter.push(&mut pending, "nk>мысль</thi");
        let third = splitter.push(&mut pending, "nk>ответ");
        let tail = splitter.finish(&mut pending);

        let mut content = String::new();
        let mut reasoning = String::new();
        for part in [first, second, third, tail] {
            content.push_str(&part.content);
            reasoning.push_str(&part.reasoning);
        }

        assert_eq!(content, "ответ");
        assert_eq!(reasoning, "мысль");
    }

    #[test]
    fn field_drops_tag_body() {
        let mut splitter = ThinkSplit::new();
        splitter.saw_field();
        let mut pending = String::new();
        let split = splitter.push(&mut pending, "<think>скрыто</think>Ответ");
        let tail = splitter.finish(&mut pending);
        assert_eq!(split.content + &tail.content, "Ответ");
        assert!(split.reasoning.is_empty() && tail.reasoning.is_empty());
    }

    #[test]
    fn extract_thinking_tag() {
        let (content, reasoning) = extract("<thinking>ход</thinking>Итог");
        assert_eq!(content, "Итог");
        assert_eq!(reasoning, "ход");
    }
}
