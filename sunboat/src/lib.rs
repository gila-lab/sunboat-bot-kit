//! The rules of Sunboat (2 to 5 players, with or without Traders).
//!
//! [`State`] is one moment of a game. It knows what the player to move may do ([`State::legal_actions`]), what happens
//! when they do it ([`State::apply`]), and what everyone's tiles are worth. It is small, so a bot can clone it as often
//! as it likes to try moves out:
//!
//! ```
//! use sunboat::*;
//!
//! let table = Table { players: 3, traders: false, suns: 0 };
//! let mut rng = Rng::new(1);
//! let mut game = State::new(table);
//! while !game.is_over() {
//!     if game.is_draw() {
//!         game.draw_random(&mut rng); // a tile comes out of the bag
//!     } else {
//!         let action = *rng.pick(&game.legal_actions());
//!         game.apply(action);
//!     }
//! }
//! println!("The winner is seat {}", game.ranking()[0]);
//! ```
//!
//! Nothing here does anything random by itself: whoever holds the `State` decides which tile is drawn.

mod actions;
pub mod hapi;
mod rng;
mod state;
mod tiles;

pub use actions::*;
pub use rng::Rng;
pub use state::*;
pub use tiles::*;
