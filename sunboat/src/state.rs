//! A game in progress: the table, the players, whose turn it is, and what each action does.

use crate::actions::*;
use crate::rng::Rng;
use crate::tiles::*;
use std::cmp::Reverse;
use std::fmt;

pub const MAX_PLAYERS: usize = 5;
/// Spaces on the auction track. When they are all taken, nobody may draw.
pub const TRACK_SPACES: usize = 8;
pub const EPOCHS: u8 = 3;

/// Points for having 0, 1, 2, 3, 4 or 5 different kinds of civilization, every epoch.
pub const CIV_POINTS: [i32; 6] = [-5, 0, 0, 5, 10, 15];
/// Points for 0 to 5 monuments of one kind, at the end of the game.
pub const MONUMENT_SET_POINTS: [i32; 6] = [0, 0, 0, 5, 10, 15];
/// Points for having 0 to 8 different kinds of monument, at the end of the game.
pub const MONUMENT_KIND_POINTS: [i32; 9] = [0, 1, 2, 3, 4, 5, 6, 10, 15];

/// What was chosen before the game: everything that doesn't change while it is played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Table {
    /// 2 to 5.
    pub players: usize,
    /// Whether the Traders expansion is in.
    pub traders: bool,
    /// The sun disks two players start with: 0 for 9-6-5-2 and 8-7-4-3, 1 for the balanced 9-5-4-3 and 8-7-6-2.
    /// New two-player games on the site use 1. With 3 to 5 players it makes no difference.
    pub suns: u8,
}

impl Table {
    /// The sun disks each seat starts with. Sun 1 starts in the centre.
    pub fn starting_suns(&self) -> &'static [&'static [u8]] {
        match (self.players, self.suns) {
            (2, 0) => &[&[9, 6, 5, 2], &[8, 7, 4, 3]],
            (2, 1) => &[&[9, 5, 4, 3], &[8, 7, 6, 2]],
            (3, 0 | 1) => &[&[13, 8, 5, 2], &[12, 9, 6, 3], &[11, 10, 7, 4]],
            (4, 0 | 1) => &[&[13, 6, 2], &[12, 7, 3], &[11, 8, 4], &[10, 9, 5]],
            (5, 0 | 1) => &[&[16, 7, 2], &[15, 8, 3], &[14, 9, 4], &[13, 10, 5], &[12, 11, 6]],
            _ => panic!("there is no table with {} players and starting suns {}", self.players, self.suns),
        }
    }

    /// Spaces on the Ra track. The Ra that fills the last one ends the epoch.
    pub fn ra_spaces(&self) -> u8 {
        [6, 8, 9, 10][self.players - 2]
    }
}

impl fmt::Display for Table {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} players", self.players)?;
        if self.players == 2 {
            write!(f, ", suns {}", self.suns)?;
        }
        if self.traders { write!(f, ", Traders") } else { Ok(()) }
    }
}

/// A set of sun disks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Suns(u32); // bit v is set when sun v is in the set

impl Suns {
    pub fn contains(self, sun: u8) -> bool {
        self.0 >> sun & 1 == 1
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }
    /// The highest sun, or 0 if there is none.
    pub fn highest(self) -> u8 {
        self.0.checked_ilog2().unwrap_or(0) as u8
    }
    /// The lowest sun, or 0 if there is none.
    pub fn lowest(self) -> u8 {
        if self.is_empty() { 0 } else { self.0.trailing_zeros() as u8 }
    }
    /// The suns' values added up.
    pub fn total(self) -> i32 {
        self.iter().map(i32::from).sum()
    }
    /// The suns, lowest first.
    pub fn iter(self) -> impl Iterator<Item = u8> {
        (1..=16).filter(move |&sun| self.contains(sun))
    }
    pub fn with(self, other: Suns) -> Suns {
        Suns(self.0 | other.0)
    }
    pub fn insert(&mut self, sun: u8) {
        self.0 |= 1 << sun;
    }
    pub fn remove(&mut self, sun: u8) {
        self.0 &= !(1 << sun);
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Player {
    /// Face-up suns: the ones this player can bid.
    pub suns: Suns,
    /// Suns won this epoch. They turn face up when the next one starts.
    pub suns_face_down: Suns,
    /// The player's tiles. Disasters and Ra tiles are never in here.
    pub tiles: Tiles,
    /// Cargo crates (Traders).
    pub crates: u16,
    /// Points scored at the end of earlier epochs, and the 10 everyone starts with.
    pub score: i32,
}

impl Player {
    pub fn all_suns(&self) -> Suns {
        self.suns.with(self.suns_face_down)
    }
    pub fn monuments(&self) -> &[u8] {
        &self.tiles[MONUMENT0..MONUMENT0 + NUM_MONUMENTS]
    }
    pub fn civs(&self) -> &[u8] {
        &self.tiles[CIV0..CIV0 + NUM_CIVS]
    }
}

/// How many tiles there are.
pub fn count(tiles: &[u8]) -> u8 {
    tiles.iter().sum()
}

/// How many different kinds of tile there are.
pub fn kinds(tiles: &[u8]) -> usize {
    tiles.iter().filter(|&&n| n > 0).count()
}

/// What the player to move has to decide.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// A normal turn: draw, invoke Ra or spend a god.
    Turn,
    /// Nobody decides: the current player is drawing a tile. See [`State::draw`].
    Draw,
    /// The player has spent a god, and may spend another or pass.
    Gods,
    /// Bid a sun or pass.
    Auction,
    /// Choose a tile to lose to an Earthquake or a War.
    Disaster,
    /// The game is over.
    Over,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuctionKind {
    /// A Ra was drawn. If nobody bids, the tiles stay on the track.
    Drawn,
    /// Ra was invoked. If nobody else bids, the Ra player must.
    Invoked,
    /// Ra was invoked because the track is full. If nobody bids, the tiles are discarded.
    FullTrack,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Auction {
    pub kind: AuctionKind,
    /// Who drew the Ra or invoked it. They bid last.
    pub ra_player: usize,
    /// The highest bid so far, or 0.
    pub high_bid: u8,
    pub high_bidder: Option<usize>,
}

/// One moment of a game. Everything in it is known to every player: Sunboat hides nothing but the order of the tiles.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct State {
    pub table: Table,
    /// 1, 2 or 3.
    pub epoch: u8,
    pub phase: Phase,
    /// The seat (0 for the first) whose decision or draw it is.
    pub current: usize,
    seats: [Player; MAX_PLAYERS],
    /// Tiles on the auction track.
    pub track: Tiles,
    /// Tiles still in the bag.
    pub bag: Tiles,
    /// Ra tiles on the Ra track. See [`State::ra_spaces`].
    pub ra_count: u8,
    pub centre_sun: u8,
    /// The auction going on, also while its winner chooses what to lose to a disaster.
    pub auction: Option<Auction>,
    /// Monuments and civilizations the current player still has to lose.
    pub monuments_to_lose: u8,
    pub civs_to_lose: u8,
}

impl State {
    /// A new game.
    pub fn new(table: Table) -> State {
        let nobody = Player {
            suns: Suns::default(),
            suns_face_down: Suns::default(),
            tiles: [0; NUM_TILES],
            crates: 0,
            score: 10,
        };
        let mut seats = std::array::from_fn(|_| nobody.clone());
        for (seat, suns) in seats.iter_mut().zip(table.starting_suns()) {
            suns.iter().for_each(|&sun| seat.suns.insert(sun));
        }
        let mut game = State {
            table,
            epoch: 1,
            phase: Phase::Turn,
            current: 0,
            seats,
            track: [0; NUM_TILES],
            bag: full_bag(table.traders),
            ra_count: 0,
            centre_sun: 1,
            auction: None,
            monuments_to_lose: 0,
            civs_to_lose: 0,
        };
        game.current = game.highest_sun_seat();
        game
    }

    /// The game after these events: every action and every drawn tile, in order. An error names the first impossible one.
    pub fn replay(table: Table, events: &[u8]) -> Result<State, String> {
        let mut game = State::new(table);
        for (i, &event) in events.iter().enumerate() {
            if game.is_draw() {
                if game.bag.get(event as Tile).is_none_or(|&n| n == 0) {
                    return Err(format!("event {i}: tile {event} isn't in the bag"));
                }
                game.draw(event as Tile);
            } else {
                if !game.is_legal(event) {
                    return Err(format!("event {i}: action {event} isn't legal"));
                }
                game.apply(event);
            }
        }
        Ok(game)
    }

    // ----- looking around -------------------------------------------------

    pub fn num_players(&self) -> usize {
        self.table.players
    }

    /// The players, by seat. The next seat plays after this one.
    pub fn players(&self) -> &[Player] {
        &self.seats[..self.table.players]
    }

    /// The players, to try out "what if they had this tile".
    pub fn players_mut(&mut self) -> &mut [Player] {
        &mut self.seats[..self.table.players]
    }

    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// Whether a tile has to be drawn before anyone can decide anything. See [`State::draw`].
    pub fn is_draw(&self) -> bool {
        self.phase == Phase::Draw
    }

    /// How many tiles are on the auction track (it has 8 spaces).
    pub fn track_len(&self) -> usize {
        count(&self.track) as usize
    }

    /// Spaces on the Ra track at this table. The epoch ends when `ra_count` reaches it.
    pub fn ra_spaces(&self) -> u8 {
        self.table.ra_spaces()
    }

    // ----- actions --------------------------------------------------------

    /// What the current player may do, in ascending order. Empty while a tile is drawn and when the game is over.
    pub fn legal_actions(&self) -> Vec<Action> {
        let range = match self.phase {
            Phase::Turn | Phase::Gods => DRAW..=take(RA),
            Phase::Auction => PASS..=bid(16),
            Phase::Disaster => lose(MONUMENT0)..=lose(CIV0 + NUM_CIVS - 1),
            Phase::Draw | Phase::Over => return Vec::new(),
        };
        range.filter(|&action| self.is_legal(action)).collect()
    }

    pub fn is_legal(&self, action: Action) -> bool {
        if action as usize >= NUM_ACTIONS {
            return false;
        }
        let me = &self.seats[self.current];
        let can_take = |tile| tile != GOD && self.track[tile] > 0 && me.tiles[GOD] > 0;
        match (self.phase, Move::from(action)) {
            (Phase::Turn, Move::Draw) => self.track_len() < TRACK_SPACES && count(&self.bag) > 0,
            (Phase::Turn, Move::Invoke) => true,
            (Phase::Turn | Phase::Gods, Move::Take(tile)) => can_take(tile),
            (Phase::Gods, Move::Pass) => true,
            (Phase::Auction, Move::Pass) => !self.must_bid(),
            (Phase::Auction, Move::Bid(sun)) => me.suns.contains(sun) && sun > self.high_bid(),
            (Phase::Disaster, Move::Lose(tile)) => {
                // Monuments go first when there are both.
                me.tiles[tile] > 0 && (tile < CIV0) == (self.monuments_to_lose > 0)
            }
            _ => false,
        }
    }

    /// The highest bid in the auction going on, or 0.
    pub fn high_bid(&self) -> u8 {
        self.auction.as_ref().map_or(0, |a| a.high_bid)
    }

    /// Whether the current player invoked Ra and everyone else has passed.
    pub fn must_bid(&self) -> bool {
        self.auction
            .as_ref()
            .is_some_and(|a| a.kind == AuctionKind::Invoked && a.ra_player == self.current && a.high_bidder.is_none())
    }

    /// Do an action for the current player. Panics if it isn't legal.
    ///
    /// After [`DRAW`] the state waits for a tile: call [`State::draw`] or [`State::draw_random`] next.
    pub fn apply(&mut self, action: Action) {
        assert!(self.is_legal(action), "action {action} isn't legal here; these are: {:?}", self.legal_actions());
        let me = self.current;
        match Move::from(action) {
            Move::Draw => self.phase = Phase::Draw,
            Move::Invoke => {
                let full = self.track_len() == TRACK_SPACES;
                self.start_auction(if full { AuctionKind::FullTrack } else { AuctionKind::Invoked });
            }
            Move::Pass if self.phase == Phase::Gods => self.end_turn(me),
            Move::Pass => self.next_bidder(),
            Move::Bid(sun) => {
                let auction = self.auction.as_mut().expect("bids are only legal in an auction");
                auction.high_bid = sun;
                auction.high_bidder = Some(me);
                self.next_bidder();
            }
            Move::Take(tile) => {
                self.seats[me].tiles[GOD] -= 1;
                self.track[tile] -= 1;
                let mut lot = [0; NUM_TILES];
                lot[tile] = 1;
                self.receive(me, &lot);
                self.after_receiving();
            }
            Move::Lose(tile) => {
                self.seats[me].tiles[tile] -= 1;
                if tile < CIV0 {
                    self.monuments_to_lose -= 1;
                } else {
                    self.civs_to_lose -= 1;
                }
                self.lose_without_choice(me);
                self.after_receiving();
            }
        }
    }

    // ----- drawing --------------------------------------------------------

    /// Every tile that can be drawn now, with how many of it the bag has: a tile with 10 is twice as likely as one
    /// with 5.
    pub fn draw_outcomes(&self) -> Vec<(Tile, u8)> {
        (0..NUM_TILES).filter(|&t| self.bag[t] > 0).map(|t| (t, self.bag[t])).collect()
    }

    /// Say which tile the current player drew. Panics if the game isn't waiting for one, or the bag has none.
    pub fn draw(&mut self, tile: Tile) {
        assert!(self.is_draw(), "nobody is drawing a tile");
        assert!(self.bag[tile] > 0, "the bag has no {}", TILE_NAMES[tile]);
        self.bag[tile] -= 1;
        if tile != RA {
            self.track[tile] += 1;
            self.end_turn(self.current);
            return;
        }
        self.ra_count += 1;
        if self.ra_count == self.ra_spaces() {
            self.end_epoch();
        } else {
            self.start_auction(AuctionKind::Drawn);
        }
    }

    /// Draw a random tile from the bag, and say which one it was.
    pub fn draw_random(&mut self, rng: &mut Rng) -> Tile {
        let mut left = rng.below(self.bag.iter().map(|&n| n as usize).sum());
        let tile = (0..NUM_TILES)
            .find(|&t| {
                let n = self.bag[t] as usize;
                let found = left < n;
                left = left.saturating_sub(n);
                found
            })
            .expect("the bag has tiles");
        self.draw(tile);
        tile
    }

    // ----- what happens in between ----------------------------------------

    fn highest_sun_seat(&self) -> usize {
        (0..self.num_players()).max_by_key(|&p| self.seats[p].suns.highest()).expect("a game has players")
    }

    /// The turn goes to the next player after `seat` with a face-up sun. If nobody has one, the epoch is over.
    fn end_turn(&mut self, seat: usize) {
        self.auction = None;
        let n = self.num_players();
        match (1..=n).map(|i| (seat + i) % n).find(|&p| !self.seats[p].suns.is_empty()) {
            Some(next) => {
                self.current = next;
                self.phase = Phase::Turn;
            }
            None => self.end_epoch(),
        }
    }

    fn start_auction(&mut self, kind: AuctionKind) {
        self.auction = Some(Auction { kind, ra_player: self.current, high_bid: 0, high_bidder: None });
        self.phase = Phase::Auction;
        // `current` is the Ra player, so the first to be asked is the player to their left.
        self.ask_from(1);
    }

    fn next_bidder(&mut self) {
        let n = self.num_players();
        let ra_player = self.auction.as_ref().expect("there is an auction").ra_player;
        // How many places to the left of the Ra player the last bidder sits. The Ra player bids last, n places on.
        let asked = (self.current + n - ra_player - 1) % n + 1;
        self.ask_from(asked + 1);
    }

    /// Ask the next player who can bid, starting `first` places to the left of the Ra player.
    fn ask_from(&mut self, first: usize) {
        let n = self.num_players();
        let auction = self.auction.as_ref().expect("there is an auction");
        let next =
            (first..=n).map(|i| (auction.ra_player + i) % n).find(|&p| self.seats[p].suns.highest() > auction.high_bid);
        match next {
            Some(p) => self.current = p,
            None => self.finish_auction(),
        }
    }

    fn finish_auction(&mut self) {
        let auction = self.auction.clone().expect("there is an auction");
        if let Some(winner) = auction.high_bidder {
            let seat = &mut self.seats[winner];
            seat.suns.remove(auction.high_bid);
            seat.suns_face_down.insert(self.centre_sun);
            self.centre_sun = auction.high_bid;
            let lot = std::mem::replace(&mut self.track, [0; NUM_TILES]);
            self.current = winner;
            self.receive(winner, &lot);
            self.after_receiving();
        } else {
            if auction.kind == AuctionKind::FullTrack {
                self.track = [0; NUM_TILES];
            }
            self.end_turn(auction.ra_player);
        }
    }

    /// Give tiles to a player: first the good ones, then the disasters.
    fn receive(&mut self, seat: usize, lot: &Tiles) {
        if lot[TRADER] > 0 {
            for (p, other) in self.seats.iter_mut().enumerate() {
                if p != seat {
                    other.crates += lot[TRADER] as u16 * other.tiles[TRADER] as u16;
                }
            }
        }
        let tiles = &mut self.seats[seat].tiles;
        for t in 0..EARTHQUAKE {
            tiles[t] += lot[t];
        }
        tiles[PHARAOH] = tiles[PHARAOH].saturating_sub(2 * lot[FUNERAL]);
        let floods = tiles[FLOOD].min(2 * lot[DROUGHT]);
        tiles[FLOOD] -= floods;
        tiles[NILE] = tiles[NILE].saturating_sub(2 * lot[DROUGHT] - floods);
        self.monuments_to_lose = 2 * lot[EARTHQUAKE];
        self.civs_to_lose = 2 * lot[WAR];
        self.lose_without_choice(seat);
    }

    /// Take the tiles a disaster costs when there is nothing to choose: all of them must go, or all are of one kind.
    fn lose_without_choice(&mut self, seat: usize) {
        let (monuments, rest) = self.seats[seat].tiles.split_at_mut(CIV0);
        let civs = &mut rest[..NUM_CIVS];
        for (tiles, to_lose) in [(monuments, &mut self.monuments_to_lose), (civs, &mut self.civs_to_lose)] {
            if count(tiles) <= *to_lose {
                tiles.fill(0);
                *to_lose = 0;
            } else if kinds(tiles) == 1 {
                tiles.iter_mut().filter(|n| **n > 0).for_each(|n| *n -= *to_lose);
                *to_lose = 0;
            }
        }
    }

    /// The current player has new tiles: let them choose what to lose, or go on.
    fn after_receiving(&mut self) {
        if self.monuments_to_lose > 0 || self.civs_to_lose > 0 {
            self.phase = Phase::Disaster;
        } else if let Some(auction) = &self.auction {
            self.end_turn(auction.ra_player);
        } else {
            // They spent a god, and may spend another if there is one, and something to take.
            self.phase = Phase::Gods;
            if self.legal_actions() == [PASS] {
                self.end_turn(self.current);
            }
        }
    }

    // ----- scoring --------------------------------------------------------

    /// Points a player would get for their own tiles if the epoch ended now: gods, gold, civilizations, Niles, Floods,
    /// traders and crates. The Pharaohs are in [`State::pharaoh_points`], because they depend on everyone's.
    pub fn tile_points(&self, seat: usize) -> i32 {
        let player = &self.seats[seat];
        let n = |tile: Tile| player.tiles[tile] as i32;
        let river = if n(FLOOD) > 0 { n(NILE) + n(FLOOD) } else { 0 };
        2 * n(GOD) + 3 * n(GOLD) + CIV_POINTS[kinds(player.civs())] + river + n(TRADER) + player.crates as i32
    }

    /// Points a player would get for Pharaohs if the epoch ended now: the most +5, the fewest -2.
    pub fn pharaoh_points(&self, seat: usize) -> i32 {
        self.most_and_fewest(seat, |p| p.tiles[PHARAOH] as i32, 5, -2)
    }

    /// Points a player would get for monuments if the game ended now.
    pub fn monument_points(&self, seat: usize) -> i32 {
        let monuments = self.seats[seat].monuments();
        let sets: i32 = monuments.iter().map(|&n| MONUMENT_SET_POINTS[n as usize]).sum();
        sets + MONUMENT_KIND_POINTS[kinds(monuments)]
    }

    /// Points a player would get for sun disks if the game ended now: the highest total +5, the lowest -5.
    pub fn sun_points(&self, seat: usize) -> i32 {
        self.most_and_fewest(seat, |p| p.all_suns().total(), 5, -5)
    }

    /// Ties all count, except when everyone has the same.
    fn most_and_fewest(&self, seat: usize, amount: impl Fn(&Player) -> i32, most: i32, fewest: i32) -> i32 {
        let mine = amount(&self.seats[seat]);
        let (mut lowest, mut highest) = (mine, mine);
        for player in self.players() {
            lowest = lowest.min(amount(player));
            highest = highest.max(amount(player));
        }
        if lowest == highest {
            0
        } else if mine == highest {
            most
        } else if mine == lowest {
            fewest
        } else {
            0
        }
    }

    /// What a player's score would be if the whole game ended now, monuments and suns included.
    pub fn score_if_over_now(&self, seat: usize) -> i32 {
        if self.is_over() {
            return self.seats[seat].score;
        }
        let points =
            self.tile_points(seat) + self.pharaoh_points(seat) + self.monument_points(seat) + self.sun_points(seat);
        (self.seats[seat].score + points).max(0)
    }

    fn end_epoch(&mut self) {
        let last = self.epoch == EPOCHS;
        let points: [i32; MAX_PLAYERS] = std::array::from_fn(|p| {
            if p >= self.num_players() {
                return 0;
            }
            let at_the_end = if last { self.monument_points(p) + self.sun_points(p) } else { 0 };
            self.tile_points(p) + self.pharaoh_points(p) + at_the_end
        });
        for (player, points) in self.seats.iter_mut().zip(points) {
            player.score = (player.score + points).max(0);
            for tile in (CIV0..CIV0 + NUM_CIVS).chain([GOD, GOLD, FLOOD, TRADER]) {
                player.tiles[tile] = 0;
            }
            player.crates = 0;
            player.suns = player.all_suns();
            player.suns_face_down = Suns::default();
        }
        self.track = [0; NUM_TILES];
        self.ra_count = 0;
        self.auction = None;
        if last {
            self.phase = Phase::Over;
        } else {
            self.epoch += 1;
            self.phase = Phase::Turn;
            self.current = self.highest_sun_seat();
        }
    }

    /// The seats from first place to last: by score, and by highest sun when scores are equal.
    pub fn ranking(&self) -> Vec<usize> {
        let mut seats: Vec<usize> = (0..self.num_players()).collect();
        seats.sort_by_key(|&p| Reverse((self.seats[p].score, self.seats[p].all_suns().highest())));
        seats
    }

    /// This state if a player were given these tiles (say, `&game.track`) for nothing. Where a disaster leaves a
    /// choice, tiles come off the biggest piles. Good for judging a lot; not a position to play on from.
    pub fn if_received(&self, seat: usize, lot: &Tiles) -> State {
        let mut after = self.clone();
        after.receive(seat, lot);
        let (monuments, rest) = after.seats[seat].tiles.split_at_mut(CIV0);
        for (tiles, to_lose) in
            [(monuments, &mut after.monuments_to_lose), (&mut rest[..NUM_CIVS], &mut after.civs_to_lose)]
        {
            for _ in 0..std::mem::take(to_lose) {
                *tiles.iter_mut().max().expect("there are tiles to lose") -= 1;
            }
        }
        after
    }
}
