//! Improves weights.bin by playing against Hapi: `cargo run --release -p weights --bin train`
//!
//! Each step nudges all the weights a little at random, plays the same games with the nudge and with its opposite, and
//! moves towards whichever did better. Run it again to go on from where it stopped.

use sunboat::{hapi, *};
use weights::{NUM_WEIGHTS, Weights, choose_with};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/weights.bin");
const STEPS: u64 = 4000;
/// Games per step, for the nudge and for its opposite.
const GAMES: u64 = 60;
const NUDGE: f32 = 0.5;
/// How far to go for each point the nudge is better. It slows down towards the end of a run.
const SPEED: f32 = 0.04;
/// Games for measuring how good the weights have become.
const TEST_GAMES: u64 = 2000;

fn main() -> std::io::Result<()> {
    let mut weights = std::fs::read(FILE).map_or(Weights([0.0; NUM_WEIGHTS]), |bytes| Weights::from_bytes(&bytes));
    let start = std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_nanos() as u64);
    let mut rng = Rng::new(start);
    for step in 1..=STEPS {
        let nudge: [f32; NUM_WEIGHTS] = std::array::from_fn(|_| if rng.below(2) == 0 { NUDGE } else { -NUDGE });
        let seed = rng.next_u64();
        let with = |sign: f32| Weights(std::array::from_fn(|i| weights.0[i] + sign * nudge[i]));
        let better = points(&with(1.0), seed, GAMES) - points(&with(-1.0), seed, GAMES);
        let speed = SPEED * (1.0 - step as f32 / (STEPS + 1) as f32);
        for (weight, nudge) in weights.0.iter_mut().zip(nudge) {
            *weight += speed * better * nudge;
        }
        if step % 500 == 0 {
            println!("Step {step}: {:+.1} points ahead of Hapi", points(&weights, 0, TEST_GAMES));
            let bytes: Vec<u8> = weights.0.iter().flat_map(|weight| weight.to_le_bytes()).collect();
            std::fs::write(FILE, bytes)?;
        }
    }
    Ok(())
}

/// How many points these weights finish ahead of the average Hapi, on average.
fn points(weights: &Weights, seed: u64, games: u64) -> f32 {
    let mut rng = Rng::new(seed);
    let mut lead = 0;
    for i in 0..games as usize {
        let players = 2 + i % 4;
        let table = Table { players, traders: i / 4 % 2 == 1, suns: 1 };
        let me = rng.below(players);
        let mut game = State::new(table);
        while !game.is_over() {
            if game.is_draw() {
                game.draw_random(&mut rng);
            } else if game.current == me {
                game.apply(choose_with(weights, &game, me));
            } else {
                game.apply(hapi::choose(&game));
            }
        }
        let total: i32 = game.players().iter().map(|player| player.score).sum();
        let mine = game.players()[me].score;
        lead += mine - (total - mine) / (players as i32 - 1);
    }
    lead as f32 / games as f32
}
