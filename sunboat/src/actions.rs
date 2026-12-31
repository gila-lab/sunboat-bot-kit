//! Everything a player can do, as numbers from 0 to 54. The site sends the same numbers.

use crate::tiles::*;
use std::fmt;

/// A player's action. Make one with the constants and functions here; take one apart with [`Move::from`].
pub type Action = u8;

/// Draw a tile from the bag.
pub const DRAW: Action = 0;
/// Invoke Ra: start an auction.
pub const INVOKE: Action = 1;
/// Don't bid, or stop spending gods.
pub const PASS: Action = 2;
pub const NUM_ACTIONS: usize = 55;

const BID0: Action = 2; // sun 1 would be action 3
const TAKE0: Action = 19;
const LOSE_MONUMENT0: Action = 42;
const LOSE_CIV0: Action = 50;

/// Bid the sun disk with this value (1 to 16).
pub const fn bid(sun: u8) -> Action {
    BID0 + sun
}

/// Spend a god to take this tile from the auction track.
pub const fn take(tile: Tile) -> Action {
    TAKE0 + tile as Action
}

/// Give up this monument or civilization to a disaster.
pub const fn lose(tile: Tile) -> Action {
    if tile < CIV0 { LOSE_MONUMENT0 + tile as Action } else { LOSE_CIV0 + (tile - CIV0) as Action }
}

/// An [`Action`] in a form that is easy to `match` on and to print.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Draw,
    Invoke,
    Pass,
    Bid(u8),
    Take(Tile),
    Lose(Tile),
}

impl From<Action> for Move {
    fn from(action: Action) -> Move {
        match action {
            DRAW => Move::Draw,
            INVOKE => Move::Invoke,
            PASS => Move::Pass,
            3..=18 => Move::Bid(action - BID0),
            19..=41 => Move::Take((action - TAKE0) as Tile),
            42..=49 => Move::Lose((action - LOSE_MONUMENT0) as Tile),
            50..=54 => Move::Lose(CIV0 + (action - LOSE_CIV0) as Tile),
            _ => panic!("there is no action {action}"),
        }
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Move::Draw => write!(f, "draw a tile"),
            Move::Invoke => write!(f, "invoke Ra"),
            Move::Pass => write!(f, "pass"),
            Move::Bid(sun) => write!(f, "bid {sun}"),
            Move::Take(tile) => write!(f, "spend a god to take {}", TILE_NAMES[tile]),
            Move::Lose(tile) => write!(f, "lose {}", TILE_NAMES[tile]),
        }
    }
}
