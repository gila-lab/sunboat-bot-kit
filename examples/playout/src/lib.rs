//! A bot that tries every action out. For each one it plays the rest of the game many times, with random tiles and
//! with Hapi choosing for everyone, and it picks the action that turned out best on average.

use sunboat::*;

gila_bot::export!(choose);

/// How often to play out each action. More is stronger and slower.
const PLAYOUTS: u64 = 30;

pub fn choose(game: &State, me: usize, rng: &mut Rng) -> Action {
    let legal = game.legal_actions();
    if legal.len() == 1 {
        return legal[0];
    }
    let seed = rng.next_u64();
    let mut best = (legal[0], f64::NEG_INFINITY);
    for action in legal {
        // Every action gets the same random numbers, so that luck doesn't decide between them.
        let value: f64 = (0..PLAYOUTS).map(|i| play_out(game, action, me, Rng::new(seed ^ i))).sum();
        if value > best.1 {
            best = (action, value);
        }
    }
    best.0
}

/// Do this action, play on to the end, and say how well it went for me.
fn play_out(game: &State, action: Action, me: usize, mut rng: Rng) -> f64 {
    let mut game = game.clone();
    game.apply(action);
    while !game.is_over() {
        if game.is_draw() {
            game.draw_random(&mut rng);
        } else {
            game.apply(hapi::choose(&game));
        }
    }
    // Winning is what counts. The points tell apart actions that win equally often.
    let score = |seat: usize| f64::from(game.players()[seat].score);
    let best_other = (0..game.num_players()).filter(|&p| p != me).map(score).fold(0.0, f64::max);
    let won = f64::from(game.ranking()[0] == me);
    won + 0.01 * (score(me) - best_other)
}
