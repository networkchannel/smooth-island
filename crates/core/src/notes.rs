//! Which notifications are worth keeping, once they were shown.
use std::collections::HashMap;

pub struct Item<'a> {
    pub id: u32,
    /// The program, or whatever else tells senders apart.
    pub from: &'a str,
    /// What Windows calls the sender. Codex goes by the name of ChatGPT.
    pub aumid: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    /// Seconds since 1970.
    pub at: i64,
}

/// Of one conversation or subject.
const SUBJECT: usize = 3;
const SENDER: usize = 5;
/// Of programs that only tell how far they are.
const STATUS: usize = 2;
const STATUS_LASTS: i64 = 3 * 3600;
/// Login codes are worth nothing by then.
const CODE_LASTS: i64 = 1800;

/// A program whose news is only "done" or "waiting for you".
fn is_status(from: &str) -> bool {
    let f = from.to_lowercase();
    ["antigravity", "codex", "claude", "powershell", "cursor", "t3 code"].iter().any(|n| f.contains(n))
}
/// "3 files copied" and "4 files copied" are the same news.
fn gist(i: &Item) -> String {
    let mut out = String::new();
    for c in i.title.chars().chain(['\n']).chain(i.body.chars()) {
        let c = if c.is_ascii_digit() { '0' } else { c };
        if !((c == '0' && out.ends_with('0')) || (c.is_whitespace() && out.ends_with(char::is_whitespace))) {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// Those that can go: old, said again since, or too many of a kind. `hours` 0 keeps everything.
pub fn surplus(mut all: Vec<Item>, now: i64, hours: u32) -> Vec<u32> {
    if hours == 0 {
        return vec![];
    }
    all.sort_by_key(|i| std::cmp::Reverse((i.at, i.id)));
    let mut senders: HashMap<&str, usize> = HashMap::new();
    let mut subjects: HashMap<(&str, &str), usize> = HashMap::new();
    let mut said = std::collections::HashSet::new();
    let mut out = vec![];
    for i in &all {
        let (status, age) = (is_status(i.from) || is_status(i.aumid), now - i.at);
        let sender = senders.entry(i.from).or_default();
        let subject = subjects.entry((i.from, i.title)).or_default();
        let old = age > hours as i64 * 3600 || status && age > STATUS_LASTS || age > CODE_LASTS && crate::codes::find(&format!("{}\n{}", i.title, i.body)).is_some();
        let many = *sender >= if status { STATUS } else { SENDER } || *subject >= if status { 1 } else { SUBJECT };
        if old || many || !said.insert((i.from, gist(i))) {
            out.push(i.id);
        } else {
            *sender += 1;
            *subject += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(id: u32, from: &'a str, title: &'a str, body: &'a str, at: i64) -> Item<'a> {
        Item { id, from, aumid: "", title, body, at }
    }
    #[test]
    fn only_what_matters_is_kept() {
        let now = 1_000_000;
        let gone = |v: Vec<Item>, hours| {
            let mut g = surplus(v, now, hours);
            g.sort();
            g
        };
        let list = || {
            vec![
                item(1, "Files", "Done", "3 files copied", now - 60),
                item(2, "Files", "Done", "14 files copied", now - 10),
                item(3, "Chat", "Ola", "Hi", now - 90),
                item(4, "Chat", "Ola", "Are you there?", now - 80),
                item(5, "Chat", "Olek", "Hi", now - 3 * 86400),
            ]
        };
        assert_eq!(gone(list(), 24), [1, 5]);
        assert!(gone(list(), 0).is_empty());
        // Agents: the last word on each subject, and not for long.
        let agents = vec![item(1, "Codex", "Task", "one", now - 9), item(2, "Codex", "Task", "two", now - 5), item(3, "Codex", "Other", "three", now - 5 * 3600)];
        assert_eq!(gone(agents, 24), [1, 3]);
        let named = vec![Item { aumid: "OpenAI.Codex_x!App", ..item(1, "ChatGPT", "Task", "one", now - 5 * 3600) }];
        assert_eq!(gone(named, 24), [1]);
        // One conversation, and one sender, do not fill the list.
        let texts: Vec<String> = ('a'..='z').map(String::from).collect();
        let talk = texts.iter().enumerate().map(|(i, t)| item(i as u32, "Chat", "Ola", t, now - 100 + i as i64)).collect();
        assert_eq!(surplus(talk, now, 24).len(), 23);
        let mails = texts.iter().enumerate().map(|(i, t)| item(i as u32, "Mail", t, "x", now - 100 + i as i64)).collect();
        assert_eq!(surplus(mails, now, 24).len(), 21);
    }
}
