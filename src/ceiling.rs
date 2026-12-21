//! The most 胡 a hand can still win with, if every card it wants comes.
//!
//! A win is 21 cards: the exposed melds, the concealed cards that are
//! kept, and the cards that come from outside, one per meld they complete
//! (`doc/hu-ceiling.md`).  The ceiling asks for the best layout of that
//! kind and ignores who could supply the cards and in what order, so it
//! is an upper bound on the 胡 the hand ends at.

use crate::rules::Rules;
use core::hash::{BuildHasherDefault, Hasher};
use std::collections::HashMap;
use susik::{Card, Hand, Meld, Rank, Values, completions};

/// The most 胡 `hand` can win with beside `exposed`, if every card in
/// `live` came when wanted and at most `generals` generals came from
/// outside; `None` if no layout of 21 cards exists
///
/// `live` is the cards not yet seen, none of them in `hand`.  A general
/// never leaves the hand, and from outside it is only eaten alone or into
/// 將士象, never paired or ponged.  Three or four identical cards kept are a
/// triplet, a quad, or a kong with the fourth from outside, which does not
/// count against `generals`; where a win may split them
/// ([`Rules::belly`]) they are laid out freely too, a claim's lock
/// overlooked, which only raises the bound.
#[must_use]
pub fn ceiling(
    rules: &Rules,
    exposed: &[Meld],
    hand: Hand,
    live: Hand,
    generals: usize,
) -> Option<u32> {
    let shown: usize = exposed.iter().map(Meld::size).sum();
    let base: u32 = exposed.iter().map(|meld| rules.exposed.score(meld)).sum();
    reach(rules, shown, hand, live, generals).map(|hu| hu + base)
}

/// The most 胡 the kept cards of `hand` and the cards from outside add
/// beside `shown` exposed cards, as [`ceiling`] but without the exposed
/// melds' own 胡
pub(crate) fn reach(
    rules: &Rules,
    shown: usize,
    hand: Hand,
    live: Hand,
    generals: usize,
) -> Option<u32> {
    Reach::new(rules).get(shown, hand, live, generals)
}

/// The nine sets of cards that only meld among themselves, as the bits of a
/// [`Hand`]: each colour's 將士象 and 車馬炮, and the soldiers
pub(crate) const BLOCKS: [u128; 9] = {
    let mut blocks = [0; 9];
    let mut color = 0;
    while color < 4 {
        blocks[2 * color] = 0xFFF << (28 * color);
        blocks[2 * color + 1] = 0xFFF << (28 * color + 12);
        blocks[8] |= 0xF << (28 * color + 24);
        color += 1;
    }
    blocks
};

/// How many cards a block of [`BLOCKS`] has: four soldiers, or three
pub(crate) const fn members(block: usize) -> usize {
    if block < 8 { 3 } else { 4 }
}

/// The [`Card::index`] of the `i`th card of a block of [`BLOCKS`]
pub(crate) const fn member(block: usize, i: usize) -> usize {
    if block < 8 {
        7 * (block / 2) + 3 * (block % 2) + i
    } else {
        7 * i + 6
    }
}

/// Where the cards of `hand` in a block sit in a table of every block's:
/// 125 slots a block, the counts of its cards in base 5, and the soldiers'
/// 625 last, [`SLOTS`] in all
pub(crate) fn slot(block: usize, hand: Hand) -> usize {
    let count = |i| (hand.to_bits() >> (4 * member(block, i))) as usize & 0xF;
    125 * block
        + (0..members(block))
            .rev()
            .fold(0, |slot, i| 5 * slot + count(i))
}

/// How many [`slot`]s there are
pub(crate) const SLOTS: usize = 125 * 8 + 625;

/// The block of `card` and its place there: [`member`]'s inverse
pub(crate) const fn place(card: Card) -> (usize, usize) {
    let (color, rank) = (card.color as usize, card.rank as usize);
    match rank {
        0..3 => (2 * color, rank),
        3..6 => (2 * color + 1, rank - 3),
        _ => (8, color),
    }
}

/// A hash map for the memos, whose keys are hands and small numbers
pub(crate) type Memo<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

/// A multiply and a rotation a word, where SipHash was most of a lookup;
/// the memos are only ever looked up, so their order shows nowhere
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Mix(u64);

impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = self
            .0
            .wrapping_add(word)
            .wrapping_mul(0xf135_7aea_2e62_a9c5);
    }

    fn write_u128(&mut self, words: u128) {
        self.write_u64(words as u64);
        self.write_u64((words >> 64) as u64);
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(word.into());
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }

    /// The product's high bits are its best, and a table reads the low
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}

/// The tables kept before a [`Reach`] forgets them all
// ponytail: a flush, some 50 MB a bot at most.  The tables are kept by what
// they hold and few differ: 100 rounds leave some 4,000 (3 MB) and 5,000
// rounds 30,000.  Evict by age if a long run minds the refill.
const TABLES: usize = 1 << 16;

/// [`reach`] with a memo that outlives the call
///
/// A block's table follows from its cards held and live, and the table of
/// blocks laid side by side from theirs, so each is worked out once: a hand
/// changes by a card or two from one decision to the next, the hands one
/// decision weighs differ by as little, and blocks that hold different
/// cards often come to the same table.  The memo holds for any hand, round
/// and seat under the same rules.
#[derive(Debug, Clone)]
pub(crate) struct Reach {
    concealed: Values,
    exposed: Values,
    belly: bool,
    /// The most outside generals the tables count
    generals: usize,
    /// Every table worked out, each once
    tables: Vec<Table>,
    ids: Memo<Table, u32>,
    /// The table of a block, by its cards held and live.  The blocks share
    /// the memo: two can hold the same cards only by holding none.
    blocks: Memo<(Hand, Hand), u32>,
    /// The table of two laid side by side
    pairs: Memo<(u32, u32), u32>,
    /// Where a table is worked out
    grid: Grid,
}

impl Reach {
    pub(crate) fn new(rules: &Rules) -> Self {
        Self {
            concealed: rules.concealed,
            exposed: rules.exposed,
            belly: rules.belly,
            generals: 0,
            tables: Vec::new(),
            ids: Memo::default(),
            blocks: Memo::default(),
            pairs: Memo::default(),
            grid: Grid::new(0),
        }
    }

    /// [`reach`] under the rules this was made for
    pub(crate) fn get(
        &mut self,
        shown: usize,
        hand: Hand,
        live: Hand,
        generals: usize,
    ) -> Option<u32> {
        if generals > self.generals || self.tables.len() > TABLES {
            // A table holds every count of generals up to its own.
            self.generals = self.generals.max(generals);
            self.tables.clear();
            self.ids.clear();
            self.blocks.clear();
            self.pairs.clear();
            self.grid = Grid::new(self.generals);
        }
        // Discards less outside cards: what brings the count to 21.
        let target = i32::try_from(hand.len() + shown).ok()? - 21;
        let block: [u32; 9] = std::array::from_fn(|i| self.block(i, hand, live));
        // Any order gives the same table; this one has a change to one
        // block leave most of the pairs as they were.
        let colors: [u32; 4] = std::array::from_fn(|i| self.pair(block[2 * i], block[2 * i + 1]));
        let a = self.pair(colors[0], colors[1]);
        let b = self.pair(colors[2], colors[3]);
        let a = self.pair(a, block[8]);
        // The last pair is only read, at the rows that sum to the target.
        let width = self.generals + 1;
        let (a, b) = (&self.tables[a as usize], &self.tables[b as usize]);
        let mut best = None;
        for (i, row) in a.cells.chunks_exact(width).enumerate() {
            let other = usize::try_from(target - a.lo - i as i32 - b.lo)
                .ok()
                .filter(|_| target.abs() <= SPAN)
                .and_then(|j| b.cells.chunks_exact(width).nth(j));
            for (g1, hu1) in row.iter().enumerate() {
                let most = (generals + 1).saturating_sub(g1);
                for hu2 in other.into_iter().flatten().take(most) {
                    if let (Some(hu1), Some(hu2)) = (hu1, hu2) {
                        best = best.max(Some(hu1 + hu2));
                    }
                }
            }
        }
        best
    }

    /// The table of block `block` of `hand` while `live` cards are unseen
    fn block(&mut self, block: usize, hand: Hand, live: Hand) -> u32 {
        let within = |hand: Hand| Hand::from_bits_retain(hand.to_bits() & BLOCKS[block]);
        let key = (within(hand), within(live));
        if let Some(&table) = self.blocks.get(&key) {
            return table;
        }
        self.grid.cells.fill(None);
        let mut lay = Lay {
            concealed: self.concealed,
            exposed: self.exposed,
            belly: self.belly,
            out: &mut self.grid,
        };
        lay.lay(key.0, Hand::EMPTY, key.1, 0, 0, 0);
        let table = self.keep();
        self.blocks.insert(key, table);
        table
    }

    /// The table of two laid side by side
    fn pair(&mut self, a: u32, b: u32) -> u32 {
        if let Some(&table) = self.pairs.get(&(a, b)) {
            return table;
        }
        self.grid.cells.fill(None);
        let width = self.generals + 1;
        let (left, right) = (&self.tables[a as usize], &self.tables[b as usize]);
        for (i, hu1) in left.cells.iter().enumerate() {
            for (j, hu2) in right.cells.iter().enumerate() {
                if let (Some(hu1), Some(hu2)) = (hu1, hu2) {
                    let dm = left.lo + (i / width) as i32 + right.lo + (j / width) as i32;
                    self.grid.raise(dm, i % width + j % width, hu1 + hu2);
                }
            }
        }
        let table = self.keep();
        self.pairs.insert((a, b), table);
        table
    }

    /// The table in the grid, kept once
    fn keep(&mut self) -> u32 {
        let width = self.generals + 1;
        let mut rows = self.grid.cells.chunks_exact(width);
        let first = rows.position(|row| row.iter().any(Option::is_some));
        let table = first.map_or(Table::default(), |first| {
            let last = first
                + rows
                    .rposition(|row| row.iter().any(Option::is_some))
                    .map_or(0, |n| n + 1);
            Table {
                lo: first as i32 - SPAN,
                cells: self.grid.cells[first * width..(last + 1) * width].to_vec(),
            }
        });
        if let Some(&id) = self.ids.get(&table) {
            return id;
        }
        let id = u32::try_from(self.tables.len()).expect("tables fit in u32");
        self.tables.push(table.clone());
        self.ids.insert(table, id);
        id
    }
}

/// How far discards less outside cards may run either way
const SPAN: i32 = 32;

/// The most 胡 by (discards − outside cards, outside generals used), over
/// the rows that hold any: the first is `lo`
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
struct Table {
    lo: i32,
    cells: Vec<Option<u32>>,
}

/// A [`Table`] of every row, to fill
#[derive(Debug, Clone)]
struct Grid {
    generals: usize,
    cells: Vec<Option<u32>>,
}

impl Grid {
    fn new(generals: usize) -> Self {
        Self {
            generals,
            cells: vec![None; (2 * SPAN as usize + 1) * (generals + 1)],
        }
    }

    /// Record `hu` at the cell if it beats what is there
    fn raise(&mut self, dm: i32, g: usize, hu: u32) {
        let row = usize::try_from(dm + SPAN)
            .ok()
            .filter(|&row| row <= 2 * SPAN as usize);
        if let Some(row) = row
            && g <= self.generals
        {
            let cell = &mut self.cells[row * (self.generals + 1) + g];
            *cell = Some(cell.map_or(hu, |best| best.max(hu)));
        }
    }
}

/// Enumerates the layouts of one block
struct Lay<'a> {
    concealed: Values,
    exposed: Values,
    /// Whether a win may split a set
    belly: bool,
    out: &'a mut Grid,
}

impl Lay<'_> {
    /// Place `hand`, whose cards in `fixed` have had their discards decided,
    /// with `live` still to come from outside, having so far discarded `dm`
    /// more than taken from outside, used `g` outside generals and scored
    /// `hu`
    fn lay(&mut self, hand: Hand, fixed: Hand, live: Hand, dm: i32, g: usize, hu: u32) {
        let Some(card) = hand.first() else {
            // Outside generals eaten alone
            let kings: u8 = live
                .distinct()
                .filter(|(c, _)| c.rank == Rank::General)
                .map(|(_, n)| n)
                .sum();
            for s in 0..=kings {
                let s = usize::from(s);
                if g + s > self.out.generals {
                    break;
                }
                let dm = dm - i32::try_from(s).expect("under four");
                self.out.raise(
                    dm,
                    g + s,
                    hu + u32::try_from(s).expect("under four") * self.exposed.single,
                );
            }
            return;
        };
        let count = hand.count(card);
        if !fixed.contains(card) {
            // Decide how many copies to discard: no general, and three or
            // four kept are a set, and nothing else if the set is locked.
            let most = if card.rank == Rank::General { 0 } else { count };
            for discarded in 0..=most {
                let kept = count - discarded;
                let rest = (0..discarded).fold(hand, |h, _| h.without(card));
                let dm = dm + i32::from(discarded);
                if kept >= 3 && self.belly {
                    self.lay(rest, fixed.with(card), live, dm, g, hu);
                }
                match kept {
                    0 => self.lay(rest, fixed, live, dm, g, hu),
                    1 | 2 => self.lay(rest, fixed.with(card), live, dm, g, hu),
                    3 => {
                        let gone = rest - Meld::Triplet(card).cards();
                        self.lay(gone, fixed, live, dm, g, hu + self.concealed.triplet);
                        if live.contains(card) {
                            let hu = hu + self.exposed.quad;
                            self.lay(gone, fixed, live.without(card), dm - 1, g, hu);
                        }
                    }
                    _ => {
                        let gone = rest - Meld::Quad(card).cards();
                        self.lay(gone, fixed, live, dm, g, hu + self.concealed.quad);
                    }
                }
            }
            return;
        }
        let rest = hand.without(card);
        for meld in completions(rest, card) {
            let hu = hu + self.concealed.score(&meld);
            self.lay(hand - meld.cards(), fixed, live, dm, g, hu);
        }
        for (outside, _) in live.distinct() {
            if rest.count(outside) >= 4 {
                continue;
            }
            let king = outside.rank == Rank::General;
            let g = g + usize::from(king);
            if g > self.out.generals {
                continue;
            }
            for meld in completions(rest.with(outside), card) {
                let cards = meld.cards();
                // The outside card is in the meld and the rest is held;
                // the hand may hold another copy of it for a later meld
                if !cards.contains(outside) || !cards.without(outside).is_subset(hand) {
                    continue;
                }
                if king && !matches!(meld, Meld::Court(_)) {
                    continue;
                }
                let hu = hu + self.exposed.score(&meld);
                self.lay(
                    hand - cards.without(outside),
                    fixed,
                    live.without(outside),
                    dm - 1,
                    g,
                    hu,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use susik::Color;

    fn hand(s: &str) -> Hand {
        s.parse().unwrap()
    }

    /// The ceiling beside `exposed`, every unseen card live
    fn ceil(exposed: &[Meld], cards: &str, generals: usize) -> Option<u32> {
        let hand = hand(cards);
        let shown = exposed.iter().fold(hand, |h, m| h + m.cards());
        ceiling(&Rules::new(), exposed, hand, Hand::FULL - shown, generals)
    }

    use Color::{Green, Red, White, Yellow};
    use Meld::{Court, Field, Triplet};

    /// Four exposed courts and a ponged white soldier: fifteen cards, 9 胡
    const FIFTEEN: [Meld; 5] = [
        Court(Red),
        Court(Yellow),
        Court(Green),
        Court(White),
        Triplet(Card::new(White, Rank::Soldier)),
    ];

    #[test]
    fn the_old_table_of_loose_cards() {
        // O = 5, two 搭子 and a lone card: two melds
        assert_eq!(ceil(&FIFTEEN, "俥傌.俥傌.車.", 0), Some(11));
        // O = 8, four 搭子 beside four courts: three melds
        assert_eq!(ceil(&FIFTEEN[..4], "俥傌.俥傌.車馬.車馬", 0), Some(11));
    }

    #[test]
    fn a_pair_and_a_lone_card_make_nothing() {
        // 俥傌兵 beside two generals: the eaten 車馬炮 forces 兵 out and the
        // hand is melded short; only pairs fit, or an outside general
        let exposed = [
            Court(Green),
            Court(White),
            Field(Green),
            Field(White),
            Triplet(Card::new(White, Rank::Soldier)),
        ];
        assert_eq!(ceil(&exposed, "帥帥俥傌兵...", 0), Some(7 + 2));
        assert_eq!(ceil(&exposed, "帥帥俥傌兵...", 1), Some(7 + 4));
    }

    #[test]
    fn a_general_beside_a_pair() {
        let exposed = [
            Field(Red),
            Field(Yellow),
            Field(Green),
            Field(White),
            Court(Green),
            Court(White),
        ];
        // 帥仕仕: single and pair for 9, or 帥仕 eats 相 for 10
        assert_eq!(ceil(&exposed, "帥仕仕...", 0), Some(10));
        assert_eq!(ceil(&exposed, "帥仕仕...", 1), Some(10));
    }

    #[test]
    fn three_generals_kong_or_stay_a_triplet() {
        let exposed = [
            Field(Yellow),
            Field(Green),
            Field(White),
            Court(Green),
            Court(White),
        ];
        // Triplet and 俥傌炮 for 11, or the kong, 俥 paired, 傌炮 out for 13
        assert_eq!(ceil(&exposed, "帥帥帥俥傌炮...", 0), Some(13));
        let mut live = Hand::FULL - hand("帥帥帥俥傌炮...");
        live = exposed.iter().fold(live, |h, m| h - m.cards());
        live.remove(Card::new(Red, Rank::General));
        let rules = Rules::new();
        assert_eq!(
            ceiling(&rules, &exposed, hand("帥帥帥俥傌炮..."), live, 0),
            Some(11)
        );
    }

    #[test]
    fn a_fat_belly_reaches_ten_only_on_its_fourth() {
        let exposed = [
            Field(Red),
            Field(Yellow),
            Field(White),
            Court(Red),
            Court(Yellow),
        ];
        let hand = hand("..車車車馬包.");
        let rules = Rules::new();
        let live = exposed.iter().fold(Hand::FULL - hand, |h, m| h - m.cards());
        // The kong, 馬 paired and 炮 out
        assert_eq!(ceiling(&rules, &exposed, hand, live, 0), Some(13));
        // Without the fourth 車 the set must be broken by a discard first:
        // 車炮 eat a 馬 and 車馬 a 炮, two 車馬炮 for 9, short of ten
        let gone = live.without(Card::new(Green, Rank::Chariot));
        assert_eq!(ceiling(&rules, &exposed, hand, gone, 0), Some(9));
    }

    /// With 7 胡 shown and one card to come: 將, 車車 and 車馬 eating the 包,
    /// or 將, 將, 將 and 將士 eating the 象, only under 大肚胡牌
    #[test]
    fn a_set_splits_where_a_win_may_split_it() {
        let exposed = [
            Field(Red),
            Field(Yellow),
            Field(White),
            Court(Red),
            Court(Yellow),
        ];
        for rules in crate::rules::variants() {
            let ceil = |cards, live| ceiling(&rules, &exposed, hand(cards), hand(live), 0);
            let belly = ceil("..將車車車馬.", "..包包包包.");
            assert_eq!(belly, rules.belly.then_some(9), "{rules:?}");
            let generals = ceil("..將將將士.將", "..象象象象.");
            assert_eq!(generals, rules.belly.then_some(12), "{rules:?}");
        }
    }

    #[test]
    fn a_soldier_between_two_others_splits_when_short() {
        // 紅兵 黃兵 黃兵 綠卒 beside 車馬 and 5 胡 shown, a discard owed
        let exposed = [
            Field(Red),
            Field(Yellow),
            Field(Green),
            Field(White),
            Triplet(Card::new(White, Rank::Advisor)),
        ];
        let rules = Rules::new();
        let held = hand("兵.兵兵.卒.車馬");
        let live = exposed.iter().fold(Hand::FULL - held, |h, m| h - m.cards());
        let top = |cards: &str, live| ceiling(&rules, &exposed, hand(cards), live, 0);
        // Red, yellow and yellow, green each eat a third colour and 車馬 go: 5 + 3 + 3
        assert_eq!(top("兵.兵兵.卒.車馬", live), Some(11));
        assert_eq!(top("兵.兵兵.卒.馬", live), Some(11));
        // Without the second 黃兵 the three colours and 車馬炮 make 9; ten
        // takes a white 卒 for four colours and the 車 paired
        assert_eq!(top("兵.兵.卒.車馬", live), Some(10));
        let white = Card::new(White, Rank::Soldier);
        let none = (0..4).fold(live, |h, _| h.without(white));
        assert_eq!(top("兵.兵.卒.車馬", none), Some(9));
    }

    /// A memo that has answered for other hands, and been made over for
    /// more generals, answers as a new one
    #[test]
    fn a_memo_answers_as_a_new_one() {
        let rules = Rules::new();
        let mut memo = Reach::new(&rules);
        // xorshift64, so that the test needs no `rand`
        let mut state = 0x1234_5678_9abc_def1_u64;
        let mut below = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        let deal = |from: Hand, n: usize, below: &mut dyn FnMut(usize) -> usize| -> Hand {
            let mut cards: Vec<Card> = from.iter().collect();
            (0..n.min(cards.len()))
                .map(|_| cards.swap_remove(below(cards.len())))
                .collect()
        };
        let mut reached = 0;
        for _ in 0..4000 {
            let n = below(22);
            let hand = deal(Hand::FULL, n, &mut below);
            let m = below(92);
            let live = deal(Hand::FULL - hand, m, &mut below);
            let shown = 20_usize.saturating_sub(n) + below(2);
            let generals = [0, 1, 1, 1, 2, 5][below(6)];
            let new = reach(&rules, shown, hand, live, generals);
            assert_eq!(
                memo.get(shown, hand, live, generals),
                new,
                "{hand}, live {live}"
            );
            reached += usize::from(new.is_some());
        }
        assert!(reached > 500, "only {reached} hands have a layout");
    }

    #[test]
    fn a_finished_hand_is_its_own_ceiling() {
        // 21 cards, nothing from outside: 4 + 1 + 2 + 1 + 1 + 3
        let exposed = [Field(Red), Field(Yellow), Field(Green), Field(White)];
        assert_eq!(ceil(&exposed, "帥.帥仕相.將.將卒卒卒", 0), Some(12));
    }
}
