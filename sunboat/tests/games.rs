//! Checks the rules against 384 whole games played by the site's own engine, in `games.txt`. One game a line:
//!
//! `players traders suns how scores ranking legal state hapi events`
//!
//! * `how` the players chose: at random, like Hapi, a mix of the two, or mostly drawing tiles.
//! * `legal`, `state` and `hapi` are hashes: of every list of legal actions, of the whole table after every event, and
//!   of what Hapi would do at every decision.
//! * `events`: every action and drawn tile, one character each (0-9, A-Z, a-z).

use sunboat::*;

const GAMES: &str = include_str!("games.txt");

/// FNV-1a.
struct Hash(u64);

impl Hash {
    fn new() -> Hash {
        Hash(0xcbf29ce484222325)
    }
    fn add(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x100000001b3);
        }
    }
}

fn hash_table(game: &State) -> u64 {
    let mut hash = Hash::new();
    let bits = |suns: Suns| suns.iter().map(|sun| 1u32 << sun).sum::<u32>();
    for player in game.players() {
        hash.add(&player.score.to_le_bytes());
        hash.add(&bits(player.suns).to_le_bytes());
        hash.add(&bits(player.suns_face_down).to_le_bytes());
        hash.add(&player.tiles);
        hash.add(&player.crates.to_le_bytes());
    }
    hash.add(&game.track);
    hash.add(&game.bag);
    hash.add(&[game.epoch, game.ra_count, game.centre_sun]);
    hash.0
}

#[test]
fn plays_like_the_site() {
    let mut games = 0;
    for line in GAMES.lines() {
        let [players, traders, suns, _, scores, ranking, legal, state, hapi, events] =
            line.split(' ').collect::<Vec<_>>().try_into().unwrap();
        let table =
            Table { players: players.parse().unwrap(), traders: traders == "traders", suns: suns.parse().unwrap() };
        let events: Vec<u8> = events.chars().map(event).collect();
        let mut game = State::new(table);
        let [mut legal_hash, mut state_hash, mut hapi_hash] = [Hash::new(), Hash::new(), Hash::new()];
        for &event in &events {
            if game.is_draw() {
                game.draw(event as Tile);
            } else {
                legal_hash.add(&[game.current as u8]);
                legal_hash.add(&game.legal_actions());
                legal_hash.add(&[255]);
                hapi_hash.add(&[hapi::choose(&game)]);
                game.apply(event);
            }
            state_hash.add(&hash_table(&game).to_le_bytes());
        }
        let text = |numbers: Vec<String>, between| numbers.join(between);
        assert!(game.is_over(), "{line}");
        assert_eq!(text(game.players().iter().map(|p| p.score.to_string()).collect(), ","), scores, "{line}");
        assert_eq!(text(game.ranking().iter().map(usize::to_string).collect(), ""), ranking, "{line}");
        assert_eq!(format!("{:016x}", legal_hash.0), legal, "legal actions: {line}");
        assert_eq!(format!("{:016x}", state_hash.0), state, "what happens: {line}");
        assert_eq!(format!("{:016x}", hapi_hash.0), hapi, "Hapi: {line}");
        assert_eq!(State::replay(table, &events).unwrap(), game);
        games += 1;
    }
    assert_eq!(games, 384);
}

fn event(c: char) -> u8 {
    match c {
        '0'..='9' => c as u8 - b'0',
        'A'..='Z' => c as u8 - b'A' + 10,
        _ => c as u8 - b'a' + 36,
    }
}

#[test]
fn the_numbers_the_site_uses() {
    assert_eq!([DRAW, INVOKE, PASS, bid(1), bid(16)], [0, 1, 2, 3, 18]);
    assert_eq!([take(0), take(DROUGHT), lose(0), lose(7), lose(8), lose(12)], [19, 41, 42, 49, 50, 54]);
    let tiles = [PHARAOH, NILE, FLOOD, GOLD, GOD, TRADER, EARTHQUAKE, WAR, FUNERAL, DROUGHT, RA];
    assert_eq!(tiles, [13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23]);
    assert_eq!([count(&full_bag(false)), count(&full_bag(true))], [180, 200]);
}

#[test]
fn replay_names_the_impossible_event() {
    let table = Table { players: 2, traders: false, suns: 0 };
    assert_eq!(State::replay(table, &[0, 18]).unwrap_err(), "event 1: tile 18 isn't in the bag");
    assert_eq!(State::replay(table, &[0, 13, 2]).unwrap_err(), "event 2: action 2 isn't legal");
}

#[test]
#[should_panic(expected = "isn't legal here")]
fn illegal_actions_panic() {
    State::new(Table { players: 2, traders: false, suns: 0 }).apply(PASS);
}
