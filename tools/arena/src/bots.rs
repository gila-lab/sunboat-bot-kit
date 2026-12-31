//! The bots the arena knows. Add your own here: an older version of your bot is a good opponent.

use gila_bot::{Choose, check_meta};
use sunboat::{Table, hapi};

pub struct Bot {
    /// What you call it on the command line.
    pub id: &'static str,
    pub choose: Choose,
    /// Its bot.json, or nothing for a bot that plays at every table.
    pub json: Option<&'static str>,
}

pub const BOTS: &[Bot] = &[
    // Your bot.
    Bot { id: "bot", choose: bot::choose, json: Some(bot::BOT_JSON) },
    // The simplest bot on the site, and one that does anything at all.
    Bot { id: "hapi", choose: |game, _, _| hapi::choose(game), json: None },
    Bot { id: "random", choose: |game, _, rng| *rng.pick(&game.legal_actions()), json: None },
    // The examples.
    Bot { id: "playout", choose: playout::choose, json: Some(playout::BOT_JSON) },
    Bot { id: "weights", choose: weights::choose, json: Some(weights::BOT_JSON) },
];

impl Bot {
    /// Every table it plays at.
    pub fn tables(&self) -> Result<Vec<Table>, String> {
        match self.json {
            Some(json) => Ok(check_meta(json)?.tables()),
            None => Ok((2..=5)
                .flat_map(|players| [false, true].map(|traders| Table { players, traders, suns: 1 }))
                .collect()),
        }
    }
}

pub fn find(id: &str) -> Result<&'static Bot, String> {
    let ids: Vec<&str> = BOTS.iter().map(|bot| bot.id).collect();
    BOTS.iter()
        .find(|bot| bot.id == id)
        .ok_or(format!("there is no bot called \"{id}\". These are: {}", ids.join(", ")))
}
