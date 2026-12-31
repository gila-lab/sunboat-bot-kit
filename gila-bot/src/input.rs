//! The question the site asks a bot, one line of JSON:
//!
//! ```json
//! {"api":1,"players":3,"traders":false,"suns":0,"seat":1,"seed":"9f86d081884c7d65","events":[0,23,1,7],"legal":[0,1]}
//! ```
//!
//! `events` is every action and every drawn tile so far; which of the two each number is follows from the rules.

use crate::API;
use serde_json::Value;
use sunboat::{Action, State, Table};

/// The game so far, as the site sends it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input {
    pub table: Table,
    /// The bot's own seat.
    pub seat: usize,
    /// New for every question. Use it for all randomness.
    pub seed: u64,
    pub events: Vec<u8>,
    pub legal: Vec<Action>,
}

impl Input {
    pub fn parse(json: &[u8]) -> Result<Input, String> {
        let json: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let number = |key: &str| json[key].as_u64().ok_or(format!("\"{key}\" isn't a number"));
        let bytes = |key: &str| -> Result<Vec<u8>, String> {
            let list = json[key].as_array().ok_or(format!("\"{key}\" isn't a list"))?;
            list.iter()
                .map(|n| n.as_u64().and_then(|n| n.try_into().ok()).ok_or(format!("\"{key}\" has {n} in it")))
                .collect()
        };
        if number("api")? != API {
            return Err(format!("the site speaks version {} and this bot version {API}", json["api"]));
        }
        let table = Table {
            players: number("players")? as usize,
            traders: json["traders"].as_bool().ok_or("\"traders\" isn't true or false")?,
            suns: number("suns")? as u8,
        };
        let seed = json["seed"].as_str().ok_or("\"seed\" isn't text")?;
        Ok(Input {
            table,
            seat: number("seat")? as usize,
            seed: u64::from_str_radix(seed, 16).map_err(|e| format!("\"seed\": {e}"))?,
            events: bytes("events")?,
            legal: bytes("legal")?,
        })
    }

    pub fn to_json(&self) -> String {
        let Table { players, traders, suns } = self.table;
        let (seat, seed, events, legal) = (self.seat, self.seed, &self.events, &self.legal);
        format!(
            r#"{{"api":{API},"players":{players},"traders":{traders},"suns":{suns},"seat":{seat},"seed":"{seed:016x}","events":{events:?},"legal":{legal:?}}}"#
        )
    }

    /// The game after all the events.
    pub fn state(&self) -> Result<State, String> {
        State::replay(self.table, &self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_example() {
        let json = br#"{ "api": 1, "players": 3, "traders": false, "suns": 0, "seat": 1, "seed": "9f86d081884c7d65",
            "events": [0, 14, 0, 7], "legal": [0, 1] }"#;
        let input = Input::parse(json).unwrap();
        assert_eq!(input.table, Table { players: 3, traders: false, suns: 0 });
        assert_eq!((input.seat, input.seed), (1, 0x9f86_d081_884c_7d65));
        assert_eq!(input.state().unwrap().legal_actions(), input.legal);
        assert_eq!(Input::parse(input.to_json().as_bytes()).unwrap(), input);
    }

    #[test]
    fn says_what_is_wrong() {
        assert!(Input::parse(b"{}").unwrap_err().contains("api"));
        assert!(Input::parse(br#"{"api":2}"#).unwrap_err().contains("version 2"));
    }
}
