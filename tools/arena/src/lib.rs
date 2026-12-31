//! Playing games between bots. `main.rs` is the `cargo arena` command; `tools/check-bot` uses this too.

mod bots;
mod game;
mod stats;

pub use bots::{BOTS, Bot, find};
pub use game::{GameId, Played, Trouble, play};
pub use stats::Stats;
