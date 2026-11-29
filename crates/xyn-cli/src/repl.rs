use std::collections::BTreeSet;

use rustyline::{
    Context, Editor, Helper,
    completion::{Completer, Pair},
    error::ReadlineError,
    highlight::Highlighter,
    hint::Hinter,
    history::MemHistory,
    validate::Validator,
};
use xyn_protocol::Response;
use xyn_script::{TokenKind, lex};

use crate::{Client, Result, print_response};

const COMMANDS: &[&str] = &[":get", ":undo", ":redo", ":quit"];
const UNITS: &[&str] = &[
    "db", "hz", "khz", "ms", "s", "st", "%", ":", "bars", "beats", "samples",
];

pub(super) fn run(client: &Client) -> Result<()> {
    let mut editor = Editor::<Completions, MemHistory>::new()?;
    editor.set_helper(Some(Completions::new(client)));
    loop {
        // Refresh before reading, while the terminal is in its normal mode.
        if let Some(completions) = editor.helper_mut() {
            completions.update_tracks(client.query("project.get").ok().as_ref());
        }
        let line = match editor.readline("xyn> ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        let command = line.trim();
        if command == ":quit" {
            return Ok(());
        }
        if command.is_empty() {
            continue;
        }
        editor.add_history_entry(&line)?;
        let result = match command {
            ":get" => client.query("project.get"),
            ":undo" => client.query("project.undo"),
            ":redo" => client.query("project.redo"),
            _ => client.script(&line, "<repl>"),
        };
        match result {
            Ok(response) => print_response(&response)?,
            Err(error) => eprintln!("xyn: {error}"),
        }
    }
}

struct Completions {
    bindings: BTreeSet<String>,
    tracks: BTreeSet<String>,
}

impl Completions {
    fn new(client: &Client) -> Self {
        let mut bindings = BTreeSet::new();
        bindings.extend(COMMANDS.iter().map(|word| (*word).into()));
        for (alias, plugin) in &client.bindings.plugins {
            if is_identifier(alias) {
                bindings.insert(alias.clone());
            }
            if !plugin.plugin_id.chars().any(char::is_control) {
                bindings.insert(quoted(&plugin.plugin_id));
            }
            if let Some(manifest) = &plugin.manifest {
                bindings.extend(
                    manifest
                        .parameters
                        .keys()
                        .filter(|id| is_identifier(id))
                        .cloned(),
                );
            }
        }
        Self {
            bindings,
            tracks: BTreeSet::new(),
        }
    }

    /// Rebuild suggestions in O(snapshot size + number of candidates log candidates).
    fn update_tracks(&mut self, response: Option<&Response>) {
        self.tracks.clear();
        let Some(tracks) = response
            .and_then(|reply| reply.result.as_ref())
            .and_then(|result| result.get("tracks"))
            .and_then(serde_json::Value::as_object)
        else {
            return;
        };
        for track in tracks.values() {
            if track["kind"] == "master" {
                self.tracks.insert("master".into());
            } else if let Some(name) = track["name"].as_str() {
                self.tracks.insert(quoted(name));
            }
        }
    }
}

impl Completer for Completions {
    type Candidate = Pair;

    /// O(line prefix + candidate bytes). Completion reads cached metadata only.
    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let input = &line[..pos];
        let (start, inside_quote) = completion_start(input);
        let prefix = &input[start..];
        let unit_start = start + prefix.bytes().take_while(u8::is_ascii_digit).count();
        let (start, candidates) = if unit_start > start && !inside_quote {
            (
                unit_start,
                UNITS.iter().map(|unit| (*unit).to_owned()).collect(),
            )
        } else {
            let candidates: BTreeSet<_> = self.bindings.union(&self.tracks).cloned().collect();
            (start, candidates)
        };
        let matching = candidates.iter().filter(|candidate| {
            let searchable = if inside_quote {
                candidate.as_str()
            } else {
                candidate.trim_start_matches('"')
            };
            searchable.starts_with(&input[start..])
        });
        let mut pairs = Vec::new();
        for candidate in matching {
            if inside_quote && !candidate.starts_with('"') {
                continue;
            }
            pairs.push(Pair {
                display: candidate.clone(),
                replacement: candidate.clone(),
            });
        }
        Ok((start, pairs))
    }
}

impl Helper for Completions {}
impl Hinter for Completions {
    type Hint = String;
}
impl Highlighter for Completions {}
impl Validator for Completions {}

/// Find the current word or open string in O(input bytes).
fn completion_start(input: &str) -> (usize, bool) {
    let mut start = 0;
    let mut inside_quote = false;
    let mut escaped = false;
    for (index, ch) in input.char_indices() {
        if inside_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                inside_quote = false;
                start = index + 1;
            }
        } else if ch == '"' {
            inside_quote = true;
            start = index;
        } else if !(ch.is_alphanumeric() || ch == '_' || (ch == ':' && index == 0)) {
            start = index + ch.len_utf8();
        }
    }
    (start, inside_quote)
}

fn is_identifier(word: &str) -> bool {
    lex(word).is_ok_and(|tokens| {
        matches!(tokens.as_slice(), [token, _] if matches!(token.kind, TokenKind::Identifier(name) if name == word))
    })
}

fn quoted(value: &str) -> String {
    serde_json::to_string(value).expect("serializing a string cannot fail")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;
    use xyn_protocol::Status;

    #[test]
    fn completes_live_tracks_aliases_manifest_parameter_ids_and_typed_units() {
        let client = Client {
            socket: PathBuf::new(),
            bindings: serde_json::from_value(json!({"plugins": {
                "egg": {
                    "pluginId": "fixture:prism-eq",
                    "manifest": serde_json::from_str::<serde_json::Value>(include_str!(
                        "../../xyn-control/tests/manifests/prism-eq.json"
                    )).unwrap()
                }
            }}))
            .unwrap(),
        };
        let mut helper = Completions::new(&client);
        helper.update_tracks(Some(&Response {
            request_id: String::new(),
            status: Status::Applied,
            revision: 1,
            result: Some(json!({"tracks": {"id": {"name": "Dusty snare"}}})),
            error: None,
        }));
        let history = MemHistory::new();
        let context = Context::new(&history);
        let parameter = client.bindings.plugins["egg"]
            .manifest
            .as_ref()
            .unwrap()
            .parameters
            .keys()
            .next()
            .unwrap();
        for (line, start, expected) in [
            ("\"Dusty s", 0, "\"Dusty snare\""),
            ("ch2 add eg", 8, "egg"),
            (parameter.as_str(), 0, parameter.as_str()),
            ("ch2 vol -6d", 10, "db"),
            (":un", 0, ":undo"),
        ] {
            let (actual_start, candidates) = helper.complete(line, line.len(), &context).unwrap();
            assert_eq!(actual_start, start);
            assert!(
                candidates.iter().any(|pair| pair.replacement == expected),
                "{line}"
            );
        }
    }
}
