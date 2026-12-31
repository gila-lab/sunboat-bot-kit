//! A bot whose judgement is a file of numbers. `weights.bin` says what each tile is worth, and `src/bin/train.rs`
//! found those numbers by playing. The file ends up inside the bot file, so this is also how to ship a trained model:
//! any bytes will do, as long as the whole bot file stays under 8 MB.

use sunboat::*;

gila_bot::export!(choose);

/// The numbers, as little-endian 32-bit floats.
static WEIGHTS: &[u8] = include_bytes!("../weights.bin");

/// In each epoch, what a tile is worth when you have none like it, and when you already have one; then the
/// [`Weights::sun_use`] and [`Weights::sun_value`] of that epoch.
pub const PER_EPOCH: usize = 2 * NUM_TILES + 2;
pub const NUM_WEIGHTS: usize = EPOCHS as usize * PER_EPOCH;

pub struct Weights(pub [f32; NUM_WEIGHTS]);

impl Weights {
    pub fn from_bytes(bytes: &[u8]) -> Weights {
        let (numbers, rest) = bytes.as_chunks::<4>();
        assert!(numbers.len() == NUM_WEIGHTS && rest.is_empty(), "weights.bin has the wrong size");
        Weights(std::array::from_fn(|i| f32::from_le_bytes(numbers[i])))
    }

    /// What a tile is worth to a player.
    fn tile(&self, game: &State, player: usize, tile: Tile) -> f32 {
        let have_one = game.players()[player].tiles[tile] > 0;
        self.0[self.epoch(game) + 2 * tile + usize::from(have_one)]
    }

    /// What everything on the auction track is worth to a player.
    fn track(&self, game: &State, player: usize) -> f32 {
        (0..NUM_TILES).map(|t| game.track[t] as f32 * self.tile(game, player, t)).sum()
    }

    /// What it costs to bid a sun: using it up, and swapping it for the one in the centre.
    fn sun(&self, game: &State, sun: u8) -> f32 {
        let [sun_use, sun_value] = [2 * NUM_TILES, 2 * NUM_TILES + 1].map(|i| self.0[self.epoch(game) + i]);
        sun_use + sun_value * (sun as f32 - game.centre_sun as f32)
    }

    fn epoch(&self, game: &State) -> usize {
        (game.epoch as usize - 1) * PER_EPOCH
    }
}

pub fn choose(game: &State, me: usize, _rng: &mut Rng) -> Action {
    choose_with(&Weights::from_bytes(WEIGHTS), game, me)
}

/// Take the action with the highest value.
pub fn choose_with(weights: &Weights, game: &State, me: usize) -> Action {
    let value = |action: Action| match Move::from(action) {
        Move::Draw | Move::Pass => 0.0,
        Move::Invoke => weights.track(game, me) - weights.sun(game, game.players()[me].suns.lowest()),
        Move::Bid(sun) => weights.track(game, me) - weights.sun(game, sun),
        Move::Take(tile) => weights.tile(game, me, tile) - weights.tile(game, me, GOD),
        Move::Lose(tile) => -weights.tile(game, me, tile) * if game.players()[me].tiles[tile] > 1 { 0.5 } else { 1.0 },
    };
    game.legal_actions().into_iter().max_by(|&a, &b| value(a).total_cmp(&value(b))).expect("there is a legal action")
}
