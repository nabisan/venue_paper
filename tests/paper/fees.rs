use expect_test::expect;
use venue::{Amount, Side};
use venue_paper::{Capped, Fees, Listing, Paper, Store};

use crate::common::{Desk, Script, config, fees, stock};

const BOOK: &str = "book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80";

fn capped_at(rate: &str, cap: &str) -> Capped {
    Capped {
        rate: Amount::lit(rate),
        cap: Amount::lit(cap),
    }
}

fn listing(s: &str, fees: Fees) -> Listing {
    Listing { fees, ..stock(s) }
}

fn made(order: Capped) -> String {
    let mut store = Store::new(8, 1);
    let fees = Fees {
        order,
        ..Fees::ZERO
    };
    match Paper::new(
        Script::new(None),
        &mut store,
        &[listing("SBIN", fees)],
        config(),
    ) {
        Ok(_) => "ok".to_owned(),
        Err(e) => e.to_string(),
    }
}

pub(crate) fn capped() {
    let order = capped_at("0.001", "5");
    let only = Fees {
        order,
        ..Fees::ZERO
    };
    let both = Fees { order, ..fees() };
    let mut store = Store::new(8, 2);
    let listings = [listing("SBIN", only), listing("TCS", both)];
    let mut d = Desk::new(&mut store, &listings, config());
    d.up();
    d.feed(BOOK);
    println!("SBIN: 0.1 % of the order's value so far, 5 at most, no other fee");
    println!("one fill under the cap");
    d.limit(1, Side::Buy, "10", "SBIN", "100.10");
    println!("two fills of one order pay 5 between them");
    d.limit(2, Side::Buy, "80", "SBIN", "100.15");
    println!("one fill over the cap");
    d.limit(3, Side::Sell, "300", "SBIN", "100");
    println!("a resting order filled by two trades");
    d.limit(4, Side::Buy, "100", "SBIN", "100.05");
    d.feed("trade SBIN 40 @ 100.05 sell");
    d.feed("trade SBIN 60 @ 100.05 sell");
    println!("TCS: the same capped part on top of a taker buy rate of 0.1 %");
    d.feed("book TCS 3000x10 | 3001x10");
    d.limit(5, Side::Buy, "1", "TCS", "3001");
    d.limit(6, Side::Buy, "9", "TCS", "3001");
    println!("rate 0.001, cap 5: {}", made(order));
    println!("a flat 20 per order: {}", made(capped_at("1000", "20")));
    println!("cap -5: {}", made(capped_at("0.001", "-5")));
    println!("rate -0.001: {}", made(capped_at("-0.001", "5")));
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        SBIN: 0.1 % of the order's value so far, 5 at most, no other fee
        one fill under the cap
        t3 c1 buy 10 SBIN limit 100.1 gtc
            t3 c1 accepted P1
            t3 c1 filled buy 10 SBIN @ 100.1 taker, fee 1.001 INR, E1 P1, leaves 0
        two fills of one order pay 5 between them
        t4 c2 buy 80 SBIN limit 100.15 gtc
            t4 c2 accepted P2
            t4 c2 filled buy 30 SBIN @ 100.1 taker, fee 3.003 INR, E2 P2, leaves 50
            t4 c2 filled buy 50 SBIN @ 100.15 taker, fee 1.997 INR, E3 P2, leaves 0
        one fill over the cap
        t5 c3 sell 300 SBIN limit 100 gtc
            t5 c3 accepted P3
            t5 c3 filled sell 300 SBIN @ 100 taker, fee 5 INR, E4 P3, leaves 0
        a resting order filled by two trades
        t6 c4 buy 100 SBIN limit 100.05 gtc
            t6 c4 accepted P4
        t7 trade SBIN 40 @ 100.05 sell
            t7 c4 filled buy 40 SBIN @ 100.05 maker, fee 4.002 INR, E5 P4, leaves 60
        t8 trade SBIN 60 @ 100.05 sell
            t8 c4 filled buy 60 SBIN @ 100.05 maker, fee 0.998 INR, E6 P4, leaves 0
        TCS: the same capped part on top of a taker buy rate of 0.1 %
        t9 book TCS 3000x10 | 3001x10
        t10 c5 buy 1 TCS limit 3001 gtc
            t10 c5 accepted P5
            t10 c5 filled buy 1 TCS @ 3001 taker, fee 6.002 INR, E7 P5, leaves 0
        t11 c6 buy 9 TCS limit 3001 gtc
            t11 c6 accepted P6
            t11 c6 filled buy 9 TCS @ 3001 taker, fee 32.009 INR, E8 P6, leaves 0
        rate 0.001, cap 5: ok
        a flat 20 per order: ok
        cap -5: SBIN: the capped part of a fee must not be negative
        rate -0.001: SBIN: the capped part of a fee must not be negative
        "
    );
}

pub(crate) fn flat() {
    let fees = Fees {
        order: capped_at("1000", "20"),
        ..Fees::ZERO
    };
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[listing("SBIN", fees)], config());
    d.up();
    d.feed(BOOK);
    println!("a rate of 1000 reaches the cap of 20 on the first fill");
    d.limit(1, Side::Buy, "70", "SBIN", "100.15");
    d.limit(2, Side::Sell, "1", "SBIN", "100");
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        a rate of 1000 reaches the cap of 20 on the first fill
        t3 c1 buy 70 SBIN limit 100.15 gtc
            t3 c1 accepted P1
            t3 c1 filled buy 40 SBIN @ 100.1 taker, fee 20 INR, E1 P1, leaves 30
            t3 c1 filled buy 30 SBIN @ 100.15 taker, fee 0 INR, E2 P1, leaves 0
        t4 c2 sell 1 SBIN limit 100 gtc
            t4 c2 accepted P2
            t4 c2 filled sell 1 SBIN @ 100 taker, fee 20 INR, E3 P2, leaves 0
        "
    );
}
