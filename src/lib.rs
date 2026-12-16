#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

pub mod ceiling;
pub mod driver;
pub mod eval;
pub mod expect;
pub mod game;
pub mod giveaway;
pub mod heuristic;
#[cfg(feature = "rand")]
pub mod montecarlo;
pub mod round;
pub mod rules;
pub mod strategy;
pub mod view;

pub use ceiling::ceiling;
pub use driver::{Step, Table};
pub use eval::Eval;
pub use expect::{Discards, ExpectBot, Graph, Outlook, Payoff, Prune};
pub use game::Game;
pub use giveaway::{Evidence, Giveaway};
pub use heuristic::{HeuristicBot, Terms};
#[cfg(feature = "rand")]
pub use montecarlo::MonteCarloBot;
pub use round::{
    Claim, ClaimOptions, DealError, Event, Offer, Phase, Round, RoundError, RoundResult,
    discardable,
};
pub use rules::Rules;
pub use strategy::Strategy;
pub use susik;
pub use view::View;

use core::fmt;

/// A seat at the table, numbered from 0 in turn order
///
/// Seats carry no compass points: the next player (下家) is the next number,
/// wrapping around after the last of the [`Rules::players`] at the table.
/// [`Seat::COUNT`] is the most; seats beyond the table stay empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seat(u8);

impl Seat {
    /// The most players at a table
    pub const COUNT: usize = 4;

    /// Seats in turn order
    pub const ALL: [Self; Self::COUNT] = {
        let mut all = [Self(0); Self::COUNT];
        let mut i = 0;
        while i < Self::COUNT {
            all[i] = Self(i as u8);
            i += 1;
        }
        all
    };

    /// The position in turn order, an index into [`Seat::ALL`]
    #[must_use]
    #[inline]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The seat `n` places along in turn order at a table of `players`
    #[must_use]
    #[inline]
    pub const fn advance(self, n: usize, players: usize) -> Self {
        Self::ALL[(self.index() + n) % players]
    }

    /// The next player, 下家, at a table of `players`
    #[must_use]
    #[inline]
    pub const fn next(self, players: usize) -> Self {
        self.advance(1, players)
    }
}

/// The position in turn order, counted from 0 as [`Seat::index`] is
#[cfg(feature = "serde")]
impl serde::Serialize for Seat {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0)
    }
}

/// Fails on a number that is no seat of [`Seat::ALL`]
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Seat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = <u8 as serde::Deserialize>::deserialize(deserializer)?;
        Self::ALL.get(usize::from(index)).copied().ok_or_else(|| {
            serde::de::Error::custom(format_args!("{index} is not a seat: expected 0 to 3"))
        })
    }
}

/// The seat number counted from 1
impl fmt::Display for Seat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.index() + 1)
    }
}
