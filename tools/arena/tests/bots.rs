//! Every bot the arena knows, at every table it supports, plays a whole game without breaking the rules.

use arena::{BOTS, GameId, find, play};
use gila_bot::Input;
use sunboat::{Rng, State};

#[test]
fn bots_play_by_the_rules() {
    let hapi = find("hapi").unwrap();
    for bot in BOTS {
        for table in bot.tables().unwrap() {
            let id = GameId { table, opponent: "hapi".into(), number: 1, seat: table.players - 1 };
            let ask =
                |input: &Input, game: &State| Ok((bot.choose)(game, input.seat, &mut Rng::new(input.seed)).into());
            if let Err(trouble) = play(&id, hapi, ask, |_, _, _| {}) {
                panic!("{} in game {id}: {}", bot.id, trouble.what);
            }
        }
    }
}
