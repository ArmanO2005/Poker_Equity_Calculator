use std::collections::HashMap;
use std::vec;

#[derive(Copy, Clone, Debug)]
pub struct Card {
    pub rank: u8,
    pub suit: u8,
}

impl Card {
    #[inline]
    pub fn new(rank: u8, suit: u8) -> Card {
        Card { rank, suit }
    }

    #[inline]
    pub fn from_str(s: &str) -> Card {
        let b = s.as_bytes();
        let rank = match b[0] {
            b'2'..=b'9' => b[0] - b'0',
            b'T'        => 10,
            b'J'        => 11,
            b'Q'        => 12,
            b'K'        => 13,
            b'A'        => 14,
            _ => panic!("Invalid rank"),
        };
        let suit = match b[1] {
            b'C' => 0,
            b'D' => 1,
            b'H' => 2,
            b'S' => 3,
            _ => panic!("Invalid suit"),
        };
        Card::new(rank, suit)
    }
}

pub fn new_deck() -> [Card; 52] {
    let mut deck = [Card::new(0,0); 52];
    let mut i = 0;
    for suit in 0..4 {
        for rank in 2..=14 {
            deck[i] = Card::new(rank, suit);
            i += 1;
        }
    }
    deck
}

/// A packed 32-bit score:
///   bits 31–24 = category (1=HighCard … 9=StraightFlush)
///   bits 23–16 = primary rank
///   bits 15–8  = secondary rank
///   bits 7–0   = tertiary kicker
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct HandRank(pub u32);

impl HandRank {
    #[inline]
    fn pack(cat: u32, hi: u8, lo: u8, ex: u8) -> HandRank {
        HandRank((cat << 24) | ((hi as u32) << 16) | ((lo as u32) << 8) | (ex as u32))
    }
}

/// Evaluate the best 5-card poker hand from any slice of cards.
pub fn hand_rank(cards: &[Card]) -> HandRank {
    // Count ranks and suits, build bitmaps
    let mut rc = [0u8; 15];
    let mut sc = [0u8; 4];
    let mut bm = 0u16;
    let mut sb = [0u16; 4];
    for &Card { rank, suit } in cards {
        rc[rank as usize] += 1;
        sc[suit as usize] += 1;
        bm |= 1 << rank;
        sb[suit as usize] |= 1 << rank;
    }

    // Helper: find the highest straight in a 16-bit bitmap
    #[inline]
    fn highest_straight(bits: u16) -> Option<u8> {
        // wheel (A-5) mask = (1<<14) | (1<<2) |...| (1<<5)
        if bits & ((1<<14)|(1<<2)|(1<<3)|(1<<4)|(1<<5)) 
            == ((1<<14)|(1<<2)|(1<<3)|(1<<4)|(1<<5)) 
        {
            return Some(5);
        }
        // regular 5-run from high=14 down to 6
        for hi in (6..=14).rev() {
            let mask = 0b1_1111 << (hi - 4);
            if bits & mask == mask {
                return Some(hi);
            }
        }
        None
    }

    // 1) Straight Flush?
    for &suc in &sb {
        if suc.count_ones() >= 5 {
            if let Some(hi) = highest_straight(suc) {
                return HandRank::pack(9, hi, 0, 0);
            }
        }
    }
    // 2) Four of a Kind
    for r in (2..=14).rev() {
        if rc[r as usize] == 4 {
            let kicker = (2..=14)
                .rev()
                .find(|&k| k != r && rc[k as usize] > 0)
                .unwrap();
            return HandRank::pack(8, r, kicker, 0);
        }
    }
    // 3) Full House
    let trips: Vec<u8> = (2..=14).rev().filter(|&r| rc[r as usize] >= 3).collect();
    let pairs: Vec<u8> = (2..=14).rev().filter(|&r| rc[r as usize] >= 2).collect();
    if !trips.is_empty() && (pairs.len() >= 2 || pairs[0] != trips[0]) {
        let three = trips[0];
        let two   = if pairs[0] != three { pairs[0] } else { pairs[1] };
        return HandRank::pack(7, three, two, 0);
    }
    // 4) Flush
    for (s, &cnt) in sc.iter().enumerate() {
        if cnt >= 5 {
            let top5: Vec<u8> = (2..=14)
                .rev()
                .filter(|&r| sb[s] & (1 << r) != 0)
                .take(5)
                .collect();
            return HandRank::pack(6, top5[0], top5[1], top5[2]);
        }
    }
    // 5) Straight
    if let Some(hi) = highest_straight(bm) {
        return HandRank::pack(5, hi, 0, 0);
    }
    // 6) Three of a Kind
    if !trips.is_empty() {
        let three   = trips[0];
        let kickers: Vec<u8> = (2..=14)
            .rev()
            .filter(|&r| r != three && rc[r as usize] > 0)
            .take(2)
            .collect();
        return HandRank::pack(4, three, kickers[0], kickers[1]);
    }
    // 7) Two Pair
    if pairs.len() >= 2 {
        let kicker = (2..=14)
            .rev()
            .find(|&r| rc[r as usize] > 0 && r != pairs[0] && r != pairs[1])
            .unwrap();
        return HandRank::pack(3, pairs[0], pairs[1], kicker);
    }
    // 8) One Pair
    if pairs.len() == 1 {
        let pair    = pairs[0];
        let kickers: Vec<u8> = (2..=14)
            .rev()
            .filter(|&r| r != pair && rc[r as usize] > 0)
            .take(3)
            .collect();
        return HandRank::pack(2, pair, kickers[0], kickers[1]);
    }
    // 9) High Card
    let high5: Vec<u8> = (2..=14)
        .rev()
        .filter(|&r| rc[r as usize] > 0)
        .take(5)
        .collect();
    HandRank::pack(1, high5[0], high5[1], high5[2])
}

/// Compare two hands (1 = hand1 wins, -1 = hand2 wins, 0 = tie)
pub fn better(hand1: &[Card], hand2: &[Card]) -> i32 {
    match hand_rank(hand1).cmp(&hand_rank(hand2)) {
        std::cmp::Ordering::Greater =>  1,
        std::cmp::Ordering::Less    => -1,
        std::cmp::Ordering::Equal   =>  0,
    }
}

fn deal_cards(num_players: i32) -> Vec<Vec<String>> 

fn main() {
    println!("{:?}", hand_rank(vec![
        "2C".to_string(), 
        "3H".to_string(), 
        "4S".to_string(), 
        "5H".to_string(), 
        "5C".to_string(),
        "6H".to_string()
    ]));
}
