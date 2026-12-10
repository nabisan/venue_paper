use expect_test::expect;
use matcher::Queue;
use time_ns::Span;
use venue::{Command, Out, Side, Stream, SubKey, Tif};
use venue_paper::{Config, Paper, Store};

use crate::common::{Desk, Script, at, config, id, market, option, stock};

const CE: &str = "NIFTY-24500-CE";

fn state(d: &Desk<'_>, s: &str) {
    println!("  book {:?}", d.paper.book(&id(s)).map(book::Book::state));
}

pub(crate) fn deltas() {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[option(CE)], config());
    d.up();
    println!("a delta before any snapshot is not a book");
    d.feed("delta NIFTY-24500-CE 120x750 | 120.10x750");
    state(&d, CE);
    d.feed("book NIFTY-24500-CE 120x750 119.95x1500 | 120.10x750 120.20x1500");
    d.limit(1, Side::Buy, "75", CE, "120");
    d.own(1);
    d.feed("delta NIFTY-24500-CE 120x600 119.90x300 |");
    d.own(1);
    d.feed("trade NIFTY-24500-CE 600 @ 120 sell");
    d.own(1);
    d.feed("trade NIFTY-24500-CE 75 @ 120 sell");
    println!("a level leaves, an ask comes down to a resting bid");
    d.limit(2, Side::Buy, "150", CE, "120.05");
    d.feed("delta NIFTY-24500-CE 120x0 | 120.10x0 120.05x75");
    d.own(2);
    println!("a gap clears the book, orders stay");
    d.feed("gap NIFTY-24500-CE");
    state(&d, CE);
    d.send(market(3, Side::Buy, "75", CE, Tif::Ioc));
    d.feed("delta NIFTY-24500-CE 120x600 |");
    state(&d, CE);
    d.feed("book NIFTY-24500-CE 120x750 | 120.10x750");
    state(&d, CE);
    d.own(2);
    println!("a delta the book cannot take leaves it stale");
    d.feed("delta NIFTY-24500-CE 120.02x75 |");
    state(&d, CE);
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        a delta before any snapshot is not a book
        t2 delta NIFTY-24500-CE 120x750 | 120.10x750
          book Some(Empty)
        t3 book NIFTY-24500-CE 120x750 119.95x1500 | 120.10x750 120.20x1500
        t4 c1 buy 75 NIFTY-24500-CE limit 120 gtc
            t4 c1 accepted P1
          c1: buy 75 @ 120, filled 0, ahead 750
        t5 delta NIFTY-24500-CE 120x600 119.90x300 |
          c1: buy 75 @ 120, filled 0, ahead 600
        t6 trade NIFTY-24500-CE 600 @ 120 sell
          c1: buy 75 @ 120, filled 0, ahead 0
        t7 trade NIFTY-24500-CE 75 @ 120 sell
            t7 c1 filled buy 75 NIFTY-24500-CE @ 120 maker, fee 0 INR, E1 P1, leaves 0
        a level leaves, an ask comes down to a resting bid
        t8 c2 buy 150 NIFTY-24500-CE limit 120.05 gtc
            t8 c2 accepted P2
        t9 delta NIFTY-24500-CE 120x0 | 120.10x0 120.05x75
            t9 c2 filled buy 75 NIFTY-24500-CE @ 120.05 maker, fee 0 INR, E2 P2, leaves 75
          c2: buy 150 @ 120.05, filled 75, ahead 0
        a gap clears the book, orders stay
        t10 gap NIFTY-24500-CE
          book Some(Cleared(Gap))
        t11 c3 buy 75 NIFTY-24500-CE market ioc
            t11 c3 accepted P3
            t11 c3 canceled
        t12 delta NIFTY-24500-CE 120x600 |
          book Some(Cleared(Gap))
        t13 book NIFTY-24500-CE 120x750 | 120.10x750
          book Some(Live)
          c2: buy 150 @ 120.05, filled 75, ahead 0
        a delta the book cannot take leaves it stale
        t14 delta NIFTY-24500-CE 120.02x75 |
          book Some(Stale(OffTick { px: Fixed<9>(120.020000000) }))
        "
    );
}

fn shrinks(queue: Queue) {
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &[stock("SBIN")], Config { queue, ..config() });
    println!("{queue:?}");
    d.up();
    d.feed("book SBIN 100x100 | 100.10x40");
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.feed("book SBIN 100x300 | 100.10x40");
    d.own(1);
    println!("60 leave with no trade");
    d.feed("book SBIN 100x240 | 100.10x40");
    d.own(1);
    println!("60 trade, then the book shows them gone");
    d.feed("trade SBIN 60 @ 100 sell");
    d.own(1);
    d.feed("book SBIN 100x180 | 100.10x40");
    d.own(1);
}

pub(crate) fn pro_rata() {
    shrinks(Queue::Behind);
    shrinks(Queue::ProRata);
    expect!(
        r"
        Behind
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x100 | 100.10x40
        t3 c1 buy 50 SBIN limit 100 gtc
            t3 c1 accepted P1
        t4 book SBIN 100x300 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 100
        60 leave with no trade
        t5 book SBIN 100x240 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 100
        60 trade, then the book shows them gone
        t6 trade SBIN 60 @ 100 sell
          c1: buy 50 @ 100, filled 0, ahead 40
        t7 book SBIN 100x180 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 40
        ProRata
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x100 | 100.10x40
        t3 c1 buy 50 SBIN limit 100 gtc
            t3 c1 accepted P1
        t4 book SBIN 100x300 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 100
        60 leave with no trade
        t5 book SBIN 100x240 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 80
        60 trade, then the book shows them gone
        t6 trade SBIN 60 @ 100 sell
          c1: buy 50 @ 100, filled 0, ahead 20
        t7 book SBIN 100x180 | 100.10x40
          c1: buy 50 @ 100, filled 0, ahead 20
        "
    );
}

pub(crate) fn passes_through() {
    let mut store = Store::new(8, 1);
    let script = Script::new(Some(at(20)));
    let mut d = Desk::with(script, &mut store, &[stock("SBIN")], config());
    d.market = true;
    let key = SubKey {
        instrument: id("SBIN"),
        stream: Stream::Book { depth: 5 },
    };
    d.up();
    d.cmd(Command::Subscribe(key));
    d.cmd(Command::Snapshot);
    d.deadline();
    d.feed("book SBIN 100x300 | 100.10x40");
    d.limit(1, Side::Sell, "10", "SBIN", "100.05");
    d.deadline();
    println!("the feed's events come first, then what they did to our orders");
    d.feed("book SBIN 100.05x25 100x300 | 100.10x40");
    println!("an instrument that is not listed");
    d.feed("book TCS 3000x10 | 3001x10");
    d.feed("trade TCS 5 @ 3000 sell");
    d.wait(20);
    d.tick();
    d.deadline();
    d.cmd(Command::Unsubscribe(key));
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 subscribe SBIN
            -> chan 0: sub SBIN
        t3 snapshot
            -> chan 0: snapshot
          deadline t20
        t4 book SBIN 100x300 | 100.10x40
            t4 book SBIN, 2 levels
        t5 c1 sell 10 SBIN limit 100.05 gtc
            t5 c1 accepted P1
          deadline t20
        the feed's events come first, then what they did to our orders
        t6 book SBIN 100.05x25 100x300 | 100.10x40
            t6 book SBIN, 3 levels
            t6 c1 filled sell 10 SBIN @ 100.05 maker, fee -0.10005 INR, E1 P1, leaves 0
        an instrument that is not listed
        t7 book TCS 3000x10 | 3001x10
            t7 book TCS, 2 levels
        t8 trade TCS 5 @ 3000 sell
            t8 trade TCS 5 @ 3000
        t29 tick
            -> chan 0: ping
          deadline t2005
        t30 unsubscribe SBIN
            -> chan 0: unsub SBIN
        "
    );
}

pub(crate) fn replays() {
    let listings = [stock("SBIN")];
    let slow = Config {
        latency: Span::milliseconds(3),
        ..config()
    };
    let mut store = Store::new(8, 1);
    let mut d = Desk::new(&mut store, &listings, slow);
    d.up();
    d.feed("book SBIN 100x300 99.95x100 | 100.10x40 100.15x60");
    d.limit(1, Side::Buy, "50", "SBIN", "100");
    d.limit(2, Side::Buy, "60", "SBIN", "100.15");
    d.wait(3);
    d.tick();
    d.feed("trade SBIN 320 @ 100 sell");
    d.amend(1, Some("100.15"), None);
    d.feed("book SBIN 100x300 99.95x100 | 100.15x40");
    d.wait(5);
    d.tick();
    d.cancel(1);
    d.down();
    d.wait(5);
    d.tick();
    let mut again = Store::new(8, 1);
    let mut fresh = Paper::new(Script::new(None), &mut again, &listings, slow).expect("paper");
    let mut out = Out::default();
    venue::replay(&mut fresh, d.tape.iter().map(|i| i.as_ref()), &mut out);
    println!(
        "{} inputs replayed, {} events, same as live: {}",
        d.tape.len(),
        out.events.len(),
        out.events == d.events
    );
    expect!(
        r"
        t1 link up
            t1 up
            t1 ready
        t2 book SBIN 100x300 99.95x100 | 100.10x40 100.15x60
        t3 c1 buy 50 SBIN limit 100 gtc
        t4 c2 buy 60 SBIN limit 100.15 gtc
        t8 tick
            t6 c1 accepted P1
            t7 c2 accepted P2
            t7 c2 filled buy 40 SBIN @ 100.1 taker, fee 4.004 INR, E1 P2, leaves 20
            t7 c2 filled buy 20 SBIN @ 100.15 taker, fee 2.003 INR, E2 P2, leaves 0
        t9 trade SBIN 320 @ 100 sell
            t9 c1 filled buy 20 SBIN @ 100 maker, fee 1 INR, E3 P1, leaves 30
        t10 amend c1 px 100.15 qty -
        t11 book SBIN 100x300 99.95x100 | 100.15x40
        t17 tick
            t13 c1 amended 50 @ 100.15
            t13 c1 filled buy 20 SBIN @ 100.15 taker, fee 2.003 INR, E4 P1, leaves 10
        t18 cancel c1
        t19 link down
            t19 down: link: lost
        t25 tick
            t21 c1 canceled
        12 inputs replayed, 14 events, same as live: true
        "
    );
}
