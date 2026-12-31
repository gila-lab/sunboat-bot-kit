//! One game between one bot and copies of another.

use crate::Bot;
use gila_bot::Input;
use std::fmt;
use std::str::FromStr;
use std::time::{Duration, Instant};
use sunboat::*;

/// Everything needed to play the same game again. Written like `3t0-hapi-17-2`: 3 players with Traders (`p` without)
/// and starting suns 0, against Hapi, game 17, the bot in seat 2.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GameId {
    pub table: Table,
    pub opponent: String,
    pub number: u64,
    pub seat: usize,
}

impl fmt::Display for GameId {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Table { players, traders, suns } = self.table;
        let traders = if traders { 't' } else { 'p' };
        write!(f, "{players}{traders}{suns}-{}-{}-{}", self.opponent, self.number, self.seat)
    }
}

impl FromStr for GameId {
    type Err = String;
    fn from_str(text: &str) -> Result<GameId, String> {
        let read = || {
            let [table, opponent, number, seat] = text.split('-').collect::<Vec<_>>().try_into().ok()?;
            let [players, traders, suns] = table.chars().collect::<Vec<_>>().try_into().ok()?;
            let table = Table {
                players: players.to_digit(10).filter(|n| (2..=5).contains(n))? as usize,
                traders: matches!(traders, 't' | 'p').then_some(traders == 't')?,
                suns: suns.to_digit(2)? as u8,
            };
            let seat = seat.parse().ok().filter(|&seat| seat < table.players)?;
            Some(GameId { table, opponent: opponent.into(), number: number.parse().ok()?, seat })
        };
        read().ok_or(format!("\"{text}\" isn't a game. They look like 3t0-hapi-17-2"))
    }
}

/// A finished game.
pub struct Played {
    pub won: bool,
    /// How often the bot had to decide something, how long that took altogether, and how long the slowest took.
    pub moves: u32,
    pub time: Duration,
    pub slowest: Duration,
}

/// A bot broke the rules.
#[derive(Debug)]
pub struct Trouble {
    pub what: String,
    /// What the bot was asked.
    pub input: Input,
}

/// Play a game. `ask` gets the question the site would send, and the game it describes. `watch` hears about everything
/// that happens, before it does.
pub fn play(
    id: &GameId,
    opponent: &Bot,
    mut ask: impl FnMut(&Input, &State) -> Result<u32, String>,
    mut watch: impl FnMut(&State, usize, &str),
) -> Result<Played, Trouble> {
    // The tiles and the bots' random numbers come from the game's number, and not from the seat: every seat gets to
    // play the same game.
    let mut seeds = Rng::new(id.number);
    let mut tiles = Rng::new(seeds.next_u64());
    let mut game = State::new(id.table);
    let mut events = Vec::new();
    let mut played = Played { won: false, moves: 0, time: Duration::ZERO, slowest: Duration::ZERO };
    while !game.is_over() {
        let seat = game.current;
        if game.is_draw() {
            let before = game.clone();
            let tile = game.draw_random(&mut tiles);
            watch(&before, seat, &format!("drew {}", TILE_NAMES[tile]));
            events.push(tile as u8);
            continue;
        }
        let seed = seeds.next_u64();
        let action = if seat == id.seat {
            let input = Input { table: id.table, seat, seed, events, legal: game.legal_actions() };
            let start = Instant::now();
            let answer = ask(&input, &game);
            let time = start.elapsed();
            played.moves += 1;
            played.time += time;
            played.slowest = played.slowest.max(time);
            let action = match answer {
                Ok(action) if input.legal.iter().any(|&a| u32::from(a) == action) => action as Action,
                Ok(action) => {
                    let what = format!("answered {action}, which isn't one of the legal actions {:?}", input.legal);
                    return Err(Trouble { what, input });
                }
                Err(what) => return Err(Trouble { what, input }),
            };
            events = input.events;
            action
        } else {
            (opponent.choose)(&game, seat, &mut Rng::new(seed))
        };
        watch(&game, seat, &Move::from(action).to_string());
        game.apply(action);
        events.push(action);
    }
    played.won = game.ranking()[0] == id.seat;
    Ok(played)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_read_back() {
        for text in ["3t0-hapi-17-2", "2p1-random-0-1"] {
            assert_eq!(text.parse::<GameId>().unwrap().to_string(), text);
        }
        for text in ["", "3t0-hapi-17", "6t0-hapi-1-0", "3t0-hapi-1-3", "3x0-hapi-1-0"] {
            assert!(text.parse::<GameId>().is_err(), "{text}");
        }
    }
}
