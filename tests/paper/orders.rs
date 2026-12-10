use expect_test::expect;
use time_ns::Span;
use venue::budget::Budget;
use venue::{Amount, Command, Order, Side, Tif};
use venue_paper::{Config, Store};

use crate::common::{Desk, config, id, limit, market, option, stock};

const BOOK: &str = "book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80";

pub(crate) fn not_ready() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.up();
    d.feed(BOOK);
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.limit(2, Side::Buy, "50", "SBIN", "99.95");
    d.own(2);
    d.down();
    println!(
        "  book {:?}",
        d.paper.book(&id("SBIN")).map(book::Book::state)
    );
    d.limit(3, Side::Buy, "50", "SBIN", "100");
    d.cancel(2);
    d.own(2);
    d.up();
    d.feed("book SBIN 100x300 99.95x60 | 100.10x40");
    d.own(2);
    d.cancel(2);
    expect!(
        r"
        t1 c1 buy 50 SBIN limit 100 gtc
            t1 c1 rejected: denied NotReady
        t2 link up
            t2 up
            t2 ready
        t3 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t4 c1 buy 50 SBIN limit 100 gtc
            t4 c1 accepted P1
        t5 c2 buy 50 SBIN limit 99.95 gtc
            t5 c2 accepted P2
          c2: buy 50 @ 99.95, filled 0, ahead 100
        t6 link down
            t6 down: link: lost
          book Some(Cleared(Session))
        t7 c3 buy 50 SBIN limit 100 gtc
            t7 c3 rejected: denied NotReady
        t8 cancel c2
            t8 c2 cancel rejected: denied NotReady
          c2: buy 50 @ 99.95, filled 0, ahead 100
        t9 link up
            t9 up
            t9 ready
        t10 book SBIN 100x300 99.95x60 | 100.10x40
          c2: buy 50 @ 99.95, filled 0, ahead 60
        t11 cancel c2
            t11 c2 canceled
        "
    );
}

pub(crate) fn taking() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed(BOOK);
    d.limit(1, Side::Buy, "70", "SBIN", "100.15");
    d.limit(2, Side::Sell, "500", "SBIN", "99.95");
    d.own(2);
    println!("the same book again fills nothing more");
    d.feed(BOOK);
    d.send(Order {
        tif: Tif::Ioc,
        ..limit(3, Side::Buy, "50", "SBIN", "100.15")
    });
    d.send(Order {
        tif: Tif::Fok,
        ..limit(4, Side::Buy, "90", "SBIN", "100.20")
    });
    d.send(Order {
        tif: Tif::Fok,
        ..limit(5, Side::Buy, "80", "SBIN", "100.20")
    });
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 c1 buy 70 SBIN limit 100.15 gtc
            t3 c1 accepted P1
            t3 c1 filled buy 40 SBIN @ 100.1 taker, fee 4.004 INR, E1 P1, leaves 30
            t3 c1 filled buy 30 SBIN @ 100.15 taker, fee 3.0045 INR, E2 P1, leaves 0
        t4 c2 sell 500 SBIN limit 99.95 gtc
            t4 c2 accepted P2
            t4 c2 filled sell 300 SBIN @ 100 taker, fee 60 INR, E3 P2, leaves 200
            t4 c2 filled sell 100 SBIN @ 99.95 taker, fee 19.99 INR, E4 P2, leaves 100
          c2: sell 500 @ 99.95, filled 400, ahead 0
        the same book again fills nothing more
        t5 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t6 c3 buy 50 SBIN limit 100.15 ioc
            t6 c3 accepted P3
            t6 c3 filled buy 30 SBIN @ 100.15 taker, fee 3.0045 INR, E5 P3, leaves 20
            t6 c3 canceled
        t7 c4 buy 90 SBIN limit 100.2 fok
            t7 c4 accepted P4
            t7 c4 canceled
        t8 c5 buy 80 SBIN limit 100.2 fok
            t8 c5 accepted P5
            t8 c5 filled buy 80 SBIN @ 100.2 taker, fee 8.016 INR, E6 P5, leaves 0
        "
    );
}

pub(crate) fn fee_out_of_range() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed("book SBIN 100x300 | 100.10x200000000");
    println!("a value of 10010000000 does not fit");
    d.limit(1, Side::Buy, "100000000", "SBIN", "100.10");
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 | 100.10x200000000
        a value of 10010000000 does not fit
        t3 c1 buy 100000000 SBIN limit 100.1 gtc
            t3 c1 accepted P1
            t3 c1 filled buy 100000000 SBIN @ 100.1 taker, fee 0 INR, E1 P1, leaves 0
            close all: fault: protocol: paper: fee out of range
        "
    );
}

pub(crate) fn market_orders() {
    let mut store = Store::new(8, 1);
    let tight = Config {
        protection: Amount::lit("0.001"),
        ..config()
    };
    let mut d = Desk::new(&mut store, &[stock("SBIN")], tight);
    d.up();
    d.send(market(1, Side::Buy, "10", "SBIN", Tif::Ioc));
    d.feed(BOOK);
    println!("0.1 % of the best ask 100.10 is 0.1001, a band of 0.10");
    d.send(market(2, Side::Buy, "200", "SBIN", Tif::Ioc));
    d.feed(BOOK);
    d.feed("trade SBIN 5 @ 100.05 -");
    println!("after a trade the band is measured from the last price");
    d.send(market(3, Side::Sell, "350", "SBIN", Tif::Ioc));
    println!("a market order that may rest waits at the band price");
    d.feed("book SBIN 99.90x10 | 100.10x40");
    d.send(market(4, Side::Sell, "30", "SBIN", Tif::Gtc));
    d.own(4);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 c1 buy 10 SBIN market ioc
            t2 c1 rejected: venue 6 no market
        t3 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        0.1 % of the best ask 100.10 is 0.1001, a band of 0.10
        t4 c2 buy 200 SBIN market ioc
            t4 c2 accepted P1
            t4 c2 filled buy 40 SBIN @ 100.1 taker, fee 4.004 INR, E1 P1, leaves 160
            t4 c2 filled buy 60 SBIN @ 100.15 taker, fee 6.009 INR, E2 P1, leaves 100
            t4 c2 filled buy 80 SBIN @ 100.2 taker, fee 8.016 INR, E3 P1, leaves 20
            t4 c2 canceled
        t5 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t6 trade SBIN 5 @ 100.05 -
        after a trade the band is measured from the last price
        t7 c3 sell 350 SBIN market ioc
            t7 c3 accepted P2
            t7 c3 filled sell 300 SBIN @ 100 taker, fee 60 INR, E4 P2, leaves 50
            t7 c3 filled sell 50 SBIN @ 99.95 taker, fee 9.995 INR, E5 P2, leaves 0
        a market order that may rest waits at the band price
        t8 book SBIN 99.90x10 | 100.10x40
        t9 c4 sell 30 SBIN market gtc
            t9 c4 accepted P3
          c4: sell 30 @ 99.95, filled 0, ahead 0
        "
    );
}

pub(crate) fn resting() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], config());
    d.up();
    d.feed(BOOK);
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.own(1);
    d.feed("trade SBIN 100 @ 100 sell");
    d.own(1);
    d.feed("trade SBIN 230 @ 100 sell");
    d.own(1);
    d.feed("trade SBIN 500 @ 100 sell");
    println!("an ask joins the queue and the market comes to it");
    d.limit(2, Side::Sell, "25", "SBIN", "100.10");
    d.own(2);
    d.feed("book SBIN 100.10x30 100x300 | 100.15x60 100.20x80");
    d.own(2);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 c1 buy 50 SBIN limit 100 gtc
            t3 c1 accepted P1
          c1: buy 50 @ 100, filled 0, ahead 300
        t4 trade SBIN 100 @ 100 sell
          c1: buy 50 @ 100, filled 0, ahead 200
        t5 trade SBIN 230 @ 100 sell
            t5 c1 filled buy 30 SBIN @ 100 maker, fee 1.5 INR, E1 P1, leaves 20
          c1: buy 50 @ 100, filled 30, ahead 0
        t6 trade SBIN 500 @ 100 sell
            t6 c1 filled buy 20 SBIN @ 100 maker, fee 1 INR, E2 P1, leaves 0
        an ask joins the queue and the market comes to it
        t7 c2 sell 25 SBIN limit 100.1 gtc
            t7 c2 accepted P2
          c2: sell 25 @ 100.1, filled 0, ahead 40
        t8 book SBIN 100.10x30 100x300 | 100.15x60 100.20x80
            t8 c2 filled sell 25 SBIN @ 100.1 maker, fee -0.25025 INR, E3 P2, leaves 0
          c2: not open
        "
    );
}

pub(crate) fn rules() {
    let mut store = Store::new(2, 2);
    let two = [stock("SBIN"), option("NIFTY-24500-CE")];
    let mut d = Desk::new(&mut store, &two, config());
    d.up();
    d.feed(BOOK);
    d.feed("book NIFTY-24500-CE 120x750 | 120.10x750");
    println!("denied before the venue sees them");
    d.limit(1, Side::Buy, "10", "TCS", "100");
    d.send(Order {
        reduce_only: true,
        ..limit(1, Side::Buy, "10", "SBIN", "100")
    });
    d.limit(1, Side::Buy, "10", "SBIN", "100.12");
    d.limit(1, Side::Buy, "0", "SBIN", "100");
    d.limit(1, Side::Buy, "50", "NIFTY-24500-CE", "120");
    d.send(Order {
        post_only: true,
        ..market(1, Side::Buy, "10", "SBIN", Tif::Ioc)
    });
    d.limit(1, Side::Buy, "75", "NIFTY-24500-CE", "120");
    d.limit(1, Side::Buy, "10", "SBIN", "100");
    d.amend(9, Some("100"), None);
    d.cancel(9);
    d.amend(1, None, None);
    d.amend(1, Some("120.02"), None);
    d.amend(1, None, Some("50"));
    println!("refused by the venue");
    d.send(Order {
        post_only: true,
        ..limit(2, Side::Buy, "10", "SBIN", "100.10")
    });
    d.limit(3, Side::Buy, "10", "SBIN", "0");
    d.limit(4, Side::Buy, "10", "SBIN", "99.95");
    println!("both places in the store are taken");
    d.limit(5, Side::Buy, "10", "SBIN", "99.90");
    d.send(Order {
        tif: Tif::Ioc,
        ..limit(6, Side::Buy, "10", "SBIN", "100.10")
    });
    println!("a finished order");
    d.cancel(6);
    d.amend(6, Some("100"), None);
    d.limit(6, Side::Buy, "10", "SBIN", "100");
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 book NIFTY-24500-CE 120x750 | 120.10x750
        denied before the venue sees them
        t4 c1 buy 10 TCS limit 100 gtc
            t4 c1 rejected: denied UnknownInstrument
        t5 c1 buy 10 SBIN limit 100 gtc reduce-only
            t5 c1 rejected: denied Unsupported
        t6 c1 buy 10 SBIN limit 100.12 gtc
            t6 c1 rejected: denied BadPx
        t7 c1 buy 0 SBIN limit 100 gtc
            t7 c1 rejected: denied BadQty
        t8 c1 buy 50 NIFTY-24500-CE limit 120 gtc
            t8 c1 rejected: denied BadQty
        t9 c1 buy 10 SBIN market ioc post-only
            t9 c1 rejected: denied BadPx
        t10 c1 buy 75 NIFTY-24500-CE limit 120 gtc
            t10 c1 accepted P1
        t11 c1 buy 10 SBIN limit 100 gtc
            t11 c1 rejected: denied Duplicate
        t12 amend c9 px 100 qty -
            t12 c9 amend rejected: denied UnknownOrder
        t13 cancel c9
            t13 c9 cancel rejected: denied UnknownOrder
        t14 amend c1 px - qty -
            t14 c1 amend rejected: denied NoChange
        t15 amend c1 px 120.02 qty -
            t15 c1 amend rejected: denied BadPx
        t16 amend c1 px - qty 50
            t16 c1 amend rejected: denied BadQty
        refused by the venue
        t17 c2 buy 10 SBIN limit 100.1 gtc post-only
            t17 c2 rejected: venue 7 would take
        t18 c3 buy 10 SBIN limit 0 gtc
            t18 c3 rejected: venue 5 bad px
        t19 c4 buy 10 SBIN limit 99.95 gtc
            t19 c4 accepted P2
        both places in the store are taken
        t20 c5 buy 10 SBIN limit 99.9 gtc
            t20 c5 rejected: venue 9 full
        t21 c6 buy 10 SBIN limit 100.1 ioc
            t21 c6 accepted P3
            t21 c6 filled buy 10 SBIN @ 100.1 taker, fee 1.001 INR, E1 P3, leaves 0
        a finished order
        t22 cancel c6
            t22 c6 cancel rejected: denied NotLive
        t23 amend c6 px 100 qty -
            t23 c6 amend rejected: denied NotLive
        t24 c6 buy 10 SBIN limit 100 gtc
            t24 c6 rejected: denied Duplicate
        "
    );
}

pub(crate) fn budget() {
    let mut store = Store::new(8, 1);
    let limited = Config {
        budget: Budget::new(3, Span::seconds(1), 1),
        ..config()
    };
    let mut d = Desk::new(&mut store, &[stock("SBIN")], limited);
    d.up();
    d.feed(BOOK);
    d.limit(1, Side::Buy, "10", "SBIN", "99.95");
    d.limit(2, Side::Buy, "10", "SBIN", "99.95");
    d.limit(3, Side::Buy, "10", "SBIN", "99.95");
    d.cancel(1);
    d.cancel(2);
    d.wait(1000);
    d.cancel(2);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 c1 buy 10 SBIN limit 99.95 gtc
            t3 c1 accepted P1
        t4 c2 buy 10 SBIN limit 99.95 gtc
            t4 c2 accepted P2
        t5 c3 buy 10 SBIN limit 99.95 gtc
            t5 c3 rejected: denied Budget
        t6 cancel c1
            t6 c1 canceled
        t7 cancel c2
            t7 c2 cancel rejected: denied Budget
        t1008 cancel c2
            t1008 c2 canceled
        "
    );
}

pub(crate) fn amends() {
    let mut store = Store::new(8, 2);
    let two = [stock("SBIN"), stock("INFY")];
    let mut d = Desk::new(&mut store, &two, config());
    d.up();
    d.feed(BOOK);
    d.feed("book INFY 1500x20 | 1500.50x20");
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.feed("trade SBIN 100 @ 100 sell");
    d.own(1);
    println!("a smaller quantity keeps its place, a larger one goes to the back");
    d.amend(1, None, Some("30"));
    d.own(1);
    d.amend(1, None, Some("60"));
    d.own(1);
    println!("a marketable price takes");
    d.amend(1, Some("100.10"), None);
    d.own(1);
    d.amend(1, None, Some("40"));
    d.cancel(1);
    d.cancel(1);
    println!("cancel all");
    d.limit(2, Side::Buy, "10", "SBIN", "99.95");
    d.limit(3, Side::Buy, "5", "INFY", "1500");
    d.limit(4, Side::Sell, "5", "INFY", "1501");
    d.cmd(Command::CancelAll {
        instrument: Some(id("TCS")),
    });
    d.cmd(Command::CancelAll {
        instrument: Some(id("INFY")),
    });
    d.cmd(Command::CancelAll { instrument: None });
    d.cmd(Command::CancelAll { instrument: None });
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60 100.20x80
        t3 book INFY 1500x20 | 1500.50x20
        t4 c1 buy 50 SBIN limit 100 gtc
            t4 c1 accepted P1
        t5 trade SBIN 100 @ 100 sell
          c1: buy 50 @ 100, filled 0, ahead 200
        a smaller quantity keeps its place, a larger one goes to the back
        t6 amend c1 px - qty 30
            t6 c1 amended 30 @ 100
          c1: buy 30 @ 100, filled 0, ahead 200
        t7 amend c1 px - qty 60
            t7 c1 amended 60 @ 100
          c1: buy 60 @ 100, filled 0, ahead 300
        a marketable price takes
        t8 amend c1 px 100.1 qty -
            t8 c1 amended 60 @ 100.1
            t8 c1 filled buy 40 SBIN @ 100.1 taker, fee 4.004 INR, E1 P1, leaves 20
          c1: buy 60 @ 100.1, filled 40, ahead 0
        t9 amend c1 px - qty 40
            t9 c1 amend rejected: denied BadQty
        t10 cancel c1
            t10 c1 canceled
        t11 cancel c1
            t11 c1 cancel rejected: denied NotLive
        cancel all
        t12 c2 buy 10 SBIN limit 99.95 gtc
            t12 c2 accepted P2
        t13 c3 buy 5 INFY limit 1500 gtc
            t13 c3 accepted P3
        t14 c4 sell 5 INFY limit 1501 gtc
            t14 c4 accepted P4
        t15 cancel all TCS
        t16 cancel all INFY
            t16 c3 canceled
            t16 c4 canceled
        t17 cancel all -
            t17 c2 canceled
        t18 cancel all -
        "
    );
}
