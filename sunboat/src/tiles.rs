//! The tiles, as numbers from 0 to 23. The site sends the same numbers.

/// A kind of tile. Use it as an index into [`Tiles`].
pub type Tile = usize;

/// How many of each kind of tile: a player's collection, the auction track, the bag.
pub type Tiles = [u8; NUM_TILES];

/// Monuments are tiles 0 to 7.
pub const MONUMENT0: Tile = 0;
pub const NUM_MONUMENTS: usize = 8;
/// Civilizations are tiles 8 to 12.
pub const CIV0: Tile = 8;
pub const NUM_CIVS: usize = 5;
pub const PHARAOH: Tile = 13;
pub const NILE: Tile = 14;
pub const FLOOD: Tile = 15;
pub const GOLD: Tile = 16;
pub const GOD: Tile = 17;
/// Only in games with the Traders expansion.
pub const TRADER: Tile = 18;
/// Lose 2 monuments of your choice.
pub const EARTHQUAKE: Tile = 19;
/// Lose 2 civilizations of your choice.
pub const WAR: Tile = 20;
/// Lose 2 Pharaohs.
pub const FUNERAL: Tile = 21;
/// Lose 2 Floods; Niles make up the rest.
pub const DROUGHT: Tile = 22;
/// Goes on the Ra track and starts an auction. Never on the auction track.
pub const RA: Tile = 23;
pub const NUM_TILES: usize = 24;

pub const TILE_NAMES: [&str; NUM_TILES] = [
    "Sphinx",
    "Pyramids",
    "Obelisks",
    "Statues",
    "Mortuary",
    "Shrine",
    "Temple",
    "Step Pyramid", // monuments
    "Art",
    "Religion",
    "Writing",
    "Agriculture",
    "Astronomy", // civilizations
    "Pharaoh",
    "Nile",
    "Flood",
    "Gold",
    "God",
    "Trader",
    "Earthquake",
    "War",
    "Funeral",
    "Drought", // disasters
    "Ra",
];

/// Whether a tile is an Earthquake, a War, a Funeral or a Drought.
pub fn is_disaster(tile: Tile) -> bool {
    (EARTHQUAKE..=DROUGHT).contains(&tile)
}

/// What is in the bag when a game starts: 180 tiles, or 200 with Traders.
pub fn full_bag(traders: bool) -> Tiles {
    let mut bag = [5; NUM_TILES]; // every monument, every civilization and gold
    bag[PHARAOH] = 25;
    bag[NILE] = 25;
    bag[FLOOD] = 12;
    bag[GOD] = 8;
    bag[TRADER] = if traders { 20 } else { 0 };
    bag[EARTHQUAKE] = 2;
    bag[WAR] = 4;
    bag[FUNERAL] = 2;
    bag[DROUGHT] = 2;
    bag[RA] = 30;
    bag
}
