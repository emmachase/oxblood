//! Questions to the system, like which file to open. Driven, nothing opens: they're listed and answered by command.

use oxblood_core::{Answer, FileKind, Question};

use crate::*;

/// One the app waits for.
#[derive(Clone, Debug)]
pub struct Open {
    pub key: String,
    pub question: Question,
}

impl Open {
    /// `open a file, titled "Choose" (png, jpg)`
    pub fn text(&self) -> String {
        match &self.question {
            Question::OpenFile { title, kinds, many, folder } => {
                let what = if *many { "open files" } else { "open a file" };
                with_details(what.to_owned(), title, folder, kinds)
            }
            Question::SaveFile { title, kinds, name, folder } => {
                let mut out = "save a file".to_owned();
                if !name.is_empty() {
                    out += &format!(" as {}", quote(name, LONG_TEXT));
                }
                with_details(out, title, folder, kinds)
            }
            Question::PickFolder { title, folder } => with_details("pick a folder".to_owned(), title, folder, &[]),
            Question::Menu { items } => {
                let mut out = "menu".to_owned();
                for (i, item) in items.iter().enumerate().filter(|(_, item)| !item.is_empty()) {
                    out += &format!(" {i} {}", quote(item, LONG_TEXT));
                }
                out
            }
        }
    }

    /// What to write to answer it.
    pub fn how(&self) -> String {
        let key = &self.key;
        match self.question {
            Question::Menu { .. } => format!("answer '{key}' <item or number>"),
            Question::OpenFile { many: true, .. } => format!("answer '{key}' <path> [path ..]"),
            _ => format!("answer '{key}' <path>"),
        }
    }

    /// The answer in `words`, checked against the question.
    pub fn answer(&self, words: &[String]) -> Result<Answer, Refused> {
        if words == ["cancel"] {
            return Ok(Answer::Cancelled);
        }
        if words.is_empty() {
            refuse!("say what to answer: {}, or cancel", self.how());
        }
        if let Question::Menu { items } = &self.question {
            let want = words.join(" ");
            let named = items.iter().position(|item| !item.is_empty() && *item == want);
            let numbered = || want.parse::<usize>().ok().filter(|n| items.get(*n).is_some_and(|item| !item.is_empty()));
            return match named.or_else(numbered) {
                Some(i) => Ok(Answer::Item(i as u32)),
                None => refuse!("there's no item {want} in this {}", self.text()),
            };
        }
        if words.len() > 1 && !matches!(self.question, Question::OpenFile { many: true, .. }) {
            refuse!("it takes one path, quote it when it has spaces: {}", self.how());
        }
        Ok(Answer::Paths(words.to_vec()))
    }
}

fn with_details(mut out: String, title: &str, folder: &str, kinds: &[FileKind]) -> String {
    if !title.is_empty() {
        out += &format!(", titled {}", quote(title, LONG_TEXT));
    }
    if !folder.is_empty() {
        out += &format!(", in {folder}");
    }
    let endings: Vec<&str> = kinds.iter().flat_map(|kind| &kind.endings).map(String::as_str).collect();
    if !endings.is_empty() {
        out += &format!(" ({})", endings.join(", "));
    }
    out
}

/// Which question is meant and what's answered: the key may be left out when only one is open.
pub(crate) fn answer_to(open: &[Open], words: &[String]) -> Result<(usize, Answer), Refused> {
    if open.is_empty() {
        refuse!("the app doesn't ask anything. snap lists open questions");
    }
    if let Some(i) = open.iter().position(|o| o.key == words[0]) {
        return Ok((i, open[i].answer(&words[1..])?));
    }
    if let [only] = open {
        return Ok((0, only.answer(words)?));
    }
    let keys: Vec<String> = open.iter().map(|o| format!("'{}'", o.key)).collect();
    refuse!("say which question: {}", keys.join(", "))
}
