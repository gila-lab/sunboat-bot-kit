//! bot.json: what a bot is called and where it can play. The site checks the same things when you load your file.

use crate::API;
use serde_json::Value;
use sunboat::Table;

/// bot.json, read and checked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Meta {
    pub name: String,
    pub about: String,
    pub players: Vec<usize>,
    pub traders: Vec<bool>,
    pub suns: Vec<u8>,
}

impl Meta {
    /// Every table the bot plays at.
    pub fn tables(&self) -> Vec<Table> {
        let mut tables = Vec::new();
        for &players in &self.players {
            for &traders in &self.traders {
                if players == 2 {
                    tables.extend(self.suns.iter().map(|&suns| Table { players, traders, suns }));
                } else {
                    tables.push(Table { players, traders, suns: 0 }); // the suns only matter with two players
                }
            }
        }
        tables
    }
}

/// Read bot.json. An error says what to change in it.
pub fn check_meta(json: &str) -> Result<Meta, String> {
    let json: Value = serde_json::from_str(json).map_err(|e| format!("this isn't valid JSON: {e}"))?;
    if !json.is_object() {
        return Err("it must be an object: { … }".into());
    }
    if json["api"].as_u64() != Some(API) {
        return Err(format!("\"api\" must be {API}"));
    }
    if json["game"] != "sunboat" {
        return Err("\"game\" must be \"sunboat\"".into());
    }
    let words = |key: &str| json[key].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let length = |text: &str| text.encode_utf16().count(); // as the site counts
    let name = words("name");
    if !(2..=16).contains(&length(&name)) {
        return Err(format!("\"name\" must have 2 to 16 characters, and \"{name}\" has {}", length(&name)));
    }
    if !name.starts_with(char::is_alphanumeric) || !name.chars().all(|c| c.is_alphanumeric() || " '’.-".contains(c)) {
        return Err("\"name\" can have letters, digits, spaces, apostrophes, dots and hyphens, and must start with a letter or digit".into());
    }
    let about = words("about");
    if length(&about) > 140 {
        return Err(format!("\"about\" can have at most 140 characters, and it has {}", length(&about)));
    }
    let supports = &json["supports"];
    Ok(Meta {
        name,
        about,
        players: some_of(supports, "players", &[2, 3, 4, 5], |v| v.as_u64().map(|n| n as usize))?,
        traders: some_of(supports, "traders", &[false, true], Value::as_bool)?,
        suns: some_of(supports, "suns", &[0, 1], |v| v.as_u64().map(|n| n as u8))?,
    })
}

/// A list under "supports" with at least one of the values the site knows, and none twice.
fn some_of<T: PartialEq + Copy + std::fmt::Debug>(
    supports: &Value,
    key: &str,
    all: &[T],
    read: impl Fn(&Value) -> Option<T>,
) -> Result<Vec<T>, String> {
    let list: Option<Vec<T>> = supports[key].as_array().and_then(|list| list.iter().map(read).collect());
    let picked = |list: &[T]| all.iter().copied().filter(|x| list.contains(x)).collect::<Vec<T>>();
    match list {
        Some(list) if !list.is_empty() && picked(&list).len() == list.len() => Ok(picked(&list)),
        _ => Err(format!("\"supports\": \"{key}\" must list some of {all:?}, each at most once")),
    }
}

/// For a bot's build.rs: stop the build when its bot.json has a mistake.
pub fn check_at_build() {
    println!("cargo::rerun-if-changed=bot.json");
    let checked = std::fs::read_to_string("bot.json").map_err(|e| e.to_string()).and_then(|json| check_meta(&json));
    if let Err(problem) = checked {
        println!("cargo::error=bot.json: {problem}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{ "api": 1, "game": "sunboat", "name": " Slow  Pebble ", "about": "Slow and steady.",
        "supports": { "players": [3, 2], "traders": [false], "suns": [0, 1] } }"#;

    #[test]
    fn reads_a_good_one() {
        let meta = check_meta(GOOD).unwrap();
        assert_eq!((meta.name.as_str(), &meta.players), ("Slow Pebble", &vec![2, 3]));
        assert_eq!(meta.tables().len(), 3);
    }

    #[test]
    fn names_the_mistake() {
        for (from, to, says) in [
            ("\"api\": 1", "\"api\": 2", "\"api\" must be 1"),
            ("sunboat", "chess", "\"game\""),
            (" Slow  Pebble ", "P", "2 to 16"),
            (" Slow  Pebble ", "<b>Pebble", "letters"),
            ("Slow and steady.", &"x".repeat(141), "140"),
            ("[3, 2]", "[3, 3]", "\"players\""),
            ("[3, 2]", "[6]", "\"players\""),
            ("[false]", "[]", "\"traders\""),
            ("[0, 1]", "[2]", "\"suns\""),
            ("} }", "}", "JSON"),
        ] {
            let error = check_meta(&GOOD.replace(from, to)).unwrap_err();
            assert!(error.contains(says), "{error}");
        }
    }
}
