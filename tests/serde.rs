//! The `serde` feature: what a server sends and reads, and a round saved
//! whole.

use rand::SeedableRng as _;
use rand::rngs::StdRng;
use tsap_oo::susik::{Card, Color, Meld};
use tsap_oo::{Claim, Event, Game, HeuristicBot, Phase, Round, Rules, Seat, Strategy as _, View};

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

/// The forms a client meets, pinned: a change here breaks every client.
#[test]
fn wire_forms() {
    let card: Card = "紅帥".parse().unwrap();
    assert_eq!(json(&Seat::ALL[2]), "2");
    assert_eq!(json(&Phase::Discard(Seat::ALL[1])), r#"{"Discard":1}"#);
    assert_eq!(json(&Phase::Finished), r#""Finished""#);
    assert_eq!(json(&Claim::Pass), r#""Pass""#);
    assert_eq!(
        json(&Claim::Eat(Meld::Court(Color::Red))),
        r#"{"Eat":{"Court":"Red"}}"#
    );
    assert_eq!(
        json(&Event::Pong {
            seat: Seat::ALL[3],
            card
        }),
        r#"{"Pong":{"seat":3,"card":"紅帥"}}"#
    );

    let claim: Claim = serde_json::from_str(r#"{"Eat":{"Pair":"RK"}}"#).unwrap();
    assert_eq!(claim, Claim::Eat(Meld::Pair(card)));
    assert!(serde_json::from_str::<Seat>("4").is_err());
}

/// A round played half way, saved and restored, plays on to the same end.
#[test]
fn a_saved_round_plays_on() {
    fn play(round: &mut Round, limit: usize) {
        let mut bot = HeuristicBot::new(round.rules());
        for _ in 0..limit {
            match round.phase() {
                Phase::Claim(seat) => {
                    let options = round.claim_options(seat);
                    let claim = bot.claim(&View::new(round, seat), &options);
                    round.claim(seat, claim).unwrap();
                }
                Phase::Discard(seat) => {
                    let card = bot.discard(&View::new(round, seat));
                    round.discard(seat, card).unwrap();
                }
                Phase::Finished => return,
            }
        }
    }

    let mut round = Round::deal(Rules::new(), Seat::ALL[0], &mut StdRng::seed_from_u64(10));
    play(&mut round, 12);
    let mut restored: Round = serde_json::from_str(&json(&round)).unwrap();
    play(&mut round, usize::MAX);
    play(&mut restored, usize::MAX);
    assert_eq!(round.phase(), Phase::Finished);
    assert_eq!(restored.events(), round.events());
    assert_eq!(restored.result(), round.result());

    let mut game = Game::new(Rules::new(), Seat::ALL[0]);
    game.settle(round.result().unwrap());
    let saved: Game = serde_json::from_str(&json(&game)).unwrap();
    assert_eq!(saved, game);
}
