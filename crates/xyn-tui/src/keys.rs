use std::{
    collections::BTreeMap,
    env,
    fs::File,
    io::{self, Read},
    path::PathBuf,
};

use crossterm::event::KeyCode;
use xyn_cli::Result;
use xyn_protocol::TERMINAL_ACTIONS;

pub struct Keys(Vec<(&'static str, KeyCode, String)>);

impl Keys {
    pub fn load() -> Result<Self> {
        let path = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
        let mut overrides = BTreeMap::new();
        if let Some(path) = path {
            let path = path.join("xyn/keys.json");
            match File::open(&path) {
                Ok(file) => {
                    let mut bytes = Vec::new();
                    file.take(8193).read_to_end(&mut bytes)?;
                    if bytes.len() > 8192 {
                        return Err("keyboard configuration exceeds 8192 bytes".into());
                    }
                    overrides = serde_json::from_slice(&bytes)?;
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }
        Self::new(overrides)
    }

    /// O(actions² + overrides log overrides) with a bounded action registry.
    fn new(mut overrides: BTreeMap<String, String>) -> Result<Self> {
        let mut bindings = Vec::new();
        for action in TERMINAL_ACTIONS {
            let custom = overrides.remove(action.id);
            let custom = custom.as_deref();
            let names = custom.as_ref().map_or(action.keys, std::slice::from_ref);
            for &name in names {
                let key = key_code(name)
                    .ok_or_else(|| format!("invalid or reserved key {name:?} for {}", action.id))?;
                if let Some((other, _, _)) = bindings.iter().find(|(_, code, _)| *code == key) {
                    return Err(
                        format!("key {name} conflicts between {other} and {}", action.id).into(),
                    );
                }
                bindings.push((action.id, key, name.to_owned()));
            }
        }
        if let Some((id, _)) = overrides.first_key_value() {
            return Err(format!("unknown keyboard action {id}").into());
        }
        Ok(Self(bindings))
    }

    pub fn action(&self, key: KeyCode) -> Option<&'static str> {
        self.0
            .iter()
            .find(|(_, code, _)| *code == key)
            .map(|(id, _, _)| *id)
    }

    pub fn label(&self, id: &str) -> String {
        let action = TERMINAL_ACTIONS
            .iter()
            .find(|action| action.id == id)
            .expect("registered key action");
        let key = self
            .0
            .iter()
            .find(|(candidate, _, _)| *candidate == id)
            .expect("bound action");
        format!("{} {}", key.2, action.label)
    }
}

fn key_code(name: &str) -> Option<KeyCode> {
    match name {
        "Tab" => Some(KeyCode::Tab),
        "Space" => Some(KeyCode::Char(' ')),
        "Up" => Some(KeyCode::Up),
        "Down" => Some(KeyCode::Down),
        "Left" => Some(KeyCode::Left),
        "Right" => Some(KeyCode::Right),
        "PageUp" => Some(KeyCode::PageUp),
        "PageDown" => Some(KeyCode::PageDown),
        "F5" => Some(KeyCode::F(5)),
        _ => {
            let mut chars = name.chars();
            let ch = chars.next()?;
            (chars.next().is_none() && !ch.is_control() && (ch == ' ' || !ch.is_whitespace()))
                .then_some(KeyCode::Char(ch))
        }
    }
}

#[test]
fn collision_names_both_actions() {
    let err = Keys::new(BTreeMap::from([("mute".into(), "a".into())]))
        .err()
        .unwrap()
        .to_string();
    assert_eq!(err, "key a conflicts between mute and arm");
}

#[test]
fn a_literal_space_binds_like_the_named_key() {
    let keys = Keys::new(BTreeMap::from([("step.toggle".into(), " ".into())])).unwrap();
    assert_eq!(keys.action(KeyCode::Char(' ')), Some("step.toggle"));
    assert!(key_code("\t").is_none());
}
