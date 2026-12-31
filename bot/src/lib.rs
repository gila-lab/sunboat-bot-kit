//! Your bot. The site calls [`choose`] whenever it is your turn to decide something.
//!
//! It starts out playing by the same simple rules as Hapi, the simplest bot on the site. Change anything you like, but
//! keep the `gila_bot::export!` line and the first line of `choose`: the site needs those.

use sunboat::*;

gila_bot::export!(choose);

/// What using up a sun costs, in points.
const SUN_USE: f32 = 3.0;
/// What one point of a sun's value is worth, in points.
const SUN_VALUE: f32 = 0.35;
/// How good a lot must be before you invoke Ra for it.
const INVOKE_MARGIN: f32 = 2.5;
/// How much it counts to keep a lot from the opponent who wants it most.
const DENY: f32 = 0.3;

/// Decide what to do. Return one of `game.legal_actions()`.
///
/// * `game`: everything there is to know about the game. Clone it to try things out.
/// * `me`: your seat. `game.players()[me]` is you.
/// * `rng`: random numbers, if you want any.
pub fn choose(game: &State, me: usize, _rng: &mut Rng) -> Action {
    let legal = game.legal_actions();
    if legal.len() == 1 {
        return legal[0];
    }
    match game.phase {
        Phase::Turn | Phase::Gods => turn(game, me, &legal),
        Phase::Auction => auction(game, me),
        Phase::Disaster => disaster(game, me, &legal),
        Phase::Draw | Phase::Over => unreachable!("there is nothing to decide"),
    }
}

/// Your turn: draw, invoke Ra or spend a god.
fn turn(game: &State, me: usize, legal: &[Action]) -> Action {
    // Spend a god if there is a tile that is clearly worth more than the god (about 2.5 points).
    let mut best = (PASS, 1.0);
    for &action in legal {
        if let Move::Take(tile) = action.into() {
            let mut lot = [0; NUM_TILES];
            lot[tile] = 1;
            let value = gain(game, me, &lot) - 2.5;
            if value > best.1 {
                best = (action, value);
            }
        }
    }
    if best.0 != PASS || game.phase == Phase::Gods {
        return best.0;
    }
    if !legal.contains(&DRAW) {
        return INVOKE;
    }
    // Invoke Ra if the lot is worth more than my lowest sun. Be less picky as the Ra track fills up.
    let value = minus_sun(game, me, game.players()[me].suns.lowest(), gain(game, me, &game.track));
    let pickiness = INVOKE_MARGIN * (1.0 - 0.6 * ra_track_filled(game));
    if value >= pickiness { INVOKE } else { DRAW }
}

/// An auction: bid or pass.
fn auction(game: &State, me: usize) -> Action {
    // The lowest sun that beats the bid so far.
    let mut suns = game.players()[me].suns.iter();
    let sun = suns.find(|&sun| sun > game.high_bid()).expect("only players who can bid are asked");
    if game.must_bid() {
        return bid(sun);
    }
    let others = (0..game.num_players()).filter(|&p| p != me && game.players()[p].suns.highest() > game.high_bid());
    let best_other = others.map(|p| gain(game, p, &game.track)).fold(0.0, f32::max);
    let value = minus_sun(game, me, sun, gain(game, me, &game.track) + DENY * best_other);
    if value > 0.0 { bid(sun) } else { PASS }
}

/// An Earthquake or a War: choose what to lose.
fn disaster(game: &State, me: usize, legal: &[Action]) -> Action {
    // Lose the tile that leaves the best position.
    let mut best = (legal[0], f32::NEG_INFINITY);
    for &action in legal {
        let mut after = game.clone();
        after.apply(action);
        let value = worth(&after, me);
        if value > best.1 {
            best = (action, value);
        }
    }
    best.0
}

/// How much better off a player is with these tiles, in points.
fn gain(game: &State, player: usize, lot: &Tiles) -> f32 {
    worth(&game.if_received(player, lot), player) - worth(game, player)
}

/// Roughly how many points a player's tiles and suns are worth, now and in the epochs to come.
fn worth(game: &State, player: usize) -> f32 {
    let tiles = &game.players()[player].tiles;
    let epochs_left = (EPOCHS - game.epoch) as f32;
    let mut value = game.tile_points(player) as f32;
    value += game.pharaoh_points(player) as f32 * (1.0 + 0.6 * epochs_left);
    value += tiles[PHARAOH] as f32 * 0.15 * epochs_left;
    value += tiles[NILE] as f32 * 0.7 * epochs_left;
    value += tiles[GOD] as f32 * 0.5;
    value += game.monument_points(player) as f32;
    if epochs_left > 0.0 {
        // Monuments that can still grow into a set.
        for &n in game.players()[player].monuments() {
            let hope = [0.0, 0.4, 1.6, 1.0, 0.8, 0.0][n as usize];
            value += hope * (epochs_left / 2.0 + 0.5);
        }
    }
    value + game.sun_points(player) as f32 * if epochs_left > 0.0 { 0.4 } else { 1.0 }
}

/// `value` minus what it costs to bid this sun: one bid fewer this epoch, and swapping it for the sun in the centre.
fn minus_sun(game: &State, player: usize, sun: u8, value: f32) -> f32 {
    let suns_left = game.players()[player].suns.len() as f32;
    let use_it = SUN_USE * (0.5 + (1.0 - ra_track_filled(game))) * (1.0 + 0.1 * (4.0 - suns_left).max(0.0));
    value - use_it - SUN_VALUE * (sun as f32 - game.centre_sun as f32)
}

/// From 0 (empty) to 1 (full).
fn ra_track_filled(game: &State) -> f32 {
    game.ra_count as f32 / game.ra_spaces() as f32
}
