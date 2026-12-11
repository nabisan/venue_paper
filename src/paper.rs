use std::collections::{BTreeMap, VecDeque};
use std::error;
use std::fmt::{self, Write as _};
use std::mem;

use book::{
    Action, Attrib, Book, Books, Change, Depth, Diff, Inferred, Msg, Reason, Shrink, Slot, Spec,
    SpecError, Top,
};
use fixed::Rounding;
use matcher::{Ask, Engine, Kind, Lane, LaneError, MemError, Open, Queue, Sink, What, Why};
use time_ns::{Span, Time};
use venue::budget::Budget;
use venue::orders::{Fact, Gate, Orders};
use venue::{
    Adapter, Address, Amend, Amount, Basis, Caps, Chan, ClientOrderId, Command, Event, ExecId,
    Fault, Fill, Flags, Frame, Instrument, InstrumentId, Kinds, Link, MarketEvent, Order,
    OrderKind, Out, Px, Qty, Reply, SessionEvent, Side, Text, Then, Tif, Ts, VenueOrderId,
};

use crate::fees::Fees;
use crate::store::Store;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listing {
    pub instrument: Instrument,
    pub depth: Depth,
    pub span: u32,
    pub fees: Fees,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub queue: Queue,
    pub latency: Span,
    pub protection: Amount,
    pub ack_timeout: Span,
    pub budget: Budget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Mem(MemError),
    Book(InstrumentId, SpecError),
    Lane(InstrumentId, LaneError),
    Latency,
    Protection,
    Capped(InstrumentId),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Mem(e) => write!(f, "store: {e}"),
            Error::Book(id, e) => write!(f, "{id}: {e}"),
            Error::Lane(id, e) => write!(f, "{id}: {e}"),
            Error::Latency => f.write_str("latency must not be negative"),
            Error::Protection => f.write_str("protection must not be negative"),
            Error::Capped(id) => write!(f, "{id}: the capped part of a fee must not be negative"),
        }
    }
}

impl error::Error for Error {}

#[derive(Debug)]
struct Listed {
    instrument: Instrument,
    fees: Fees,
    lane: Lane,
    traded: Qty,
    last: Option<Px>,
}

#[derive(Clone, Copy, Debug)]
struct Paid {
    value: Amount,
    charged: Amount,
}

fn capped(
    paid: &mut BTreeMap<ClientOrderId, Paid>,
    coid: ClientOrderId,
    fees: &Fees,
    value: Amount,
    done: bool,
) -> Option<Amount> {
    if fees.order.is_zero() {
        return Some(Amount::ZERO);
    }
    let before = paid.get(&coid).copied().unwrap_or(Paid {
        value: Amount::ZERO,
        charged: Amount::ZERO,
    });
    let value = before.value.checked_add(value)?;
    let charged = fees.order.charge(value);
    if done {
        paid.remove(&coid);
    } else {
        paid.insert(coid, Paid { value, charged });
    }
    charged.checked_sub(before.charged)
}

#[derive(Debug, Default)]
struct Outs(Vec<matcher::Out>);

impl Sink for Outs {
    fn put(&mut self, out: matcher::Out) {
        self.0.push(out);
    }
}

enum Seen {
    Book(usize, bool, Ts),
    Trade(usize, Px, Qty, Option<Side>),
    Gap(usize, Ts),
    Ready,
    Down(Ts),
    Other,
}

#[derive(Debug)]
pub struct Paper<'a, A> {
    inner: A,
    engine: Engine<'a>,
    orders: Orders,
    budget: Budget,
    books: Books,
    listed: Vec<Listed>,
    queue: Queue,
    latency: Span,
    protection: Amount,
    ready: bool,
    ring: VecDeque<(Time, Command)>,
    paid: BTreeMap<ClientOrderId, Paid>,
    outs: Outs,
    diff: Diff,
    attrib: Attrib,
    inferred: Vec<Inferred>,
    bids: Vec<book::Level>,
    asks: Vec<book::Level>,
    changes: Vec<Change>,
    shrinks: Vec<Shrink>,
    label: String,
    accepts: u64,
    execs: u64,
}

fn slot(i: usize) -> Slot {
    Slot(u32::try_from(i).expect("fewer than 2^32 listings"))
}

fn code(why: Why) -> i64 {
    match why {
        Why::UnknownLane => 1,
        Why::UnknownOrder => 2,
        Why::Duplicate => 3,
        Why::BadQty => 4,
        Why::BadPx => 5,
        Why::NoMarket => 6,
        Why::WouldTake => 7,
        Why::NoChange => 8,
        Why::Full => 9,
        Why::Through => 10,
        Why::BadGap => 11,
    }
}

fn offered(mut caps: Caps, kind: OrderKind) -> Caps {
    let last = match kind {
        OrderKind::Limit(_) | OrderKind::Market => true,
        OrderKind::Stop { on, .. } | OrderKind::Trail { on, .. } => on == Basis::Last,
    };
    caps.kinds.stop &= last;
    caps.kinds.trail &= last;
    caps
}

fn text(buf: &mut String, prefix: char, n: u64) -> Text {
    buf.clear();
    write!(buf, "{prefix}{n}").expect("String write");
    Text::new(buf).expect("at most 21 bytes")
}

impl<'a, A: Adapter> Paper<'a, A> {
    pub fn new(
        inner: A,
        store: &'a mut Store,
        listings: &[Listing],
        config: Config,
    ) -> Result<Paper<'a, A>, Error> {
        if config.latency < Span::ZERO {
            return Err(Error::Latency);
        }
        if config.protection.is_negative() {
            return Err(Error::Protection);
        }
        let mut engine = Engine::new(
            store.mem(),
            matcher::Config {
                queue: config.queue,
            },
        )
        .map_err(Error::Mem)?;
        let mut books = Books::default();
        let mut listed = Vec::with_capacity(listings.len());
        for l in listings {
            let id = l.instrument.id;
            if l.fees.order.rate.is_negative() || l.fees.order.cap.is_negative() {
                return Err(Error::Capped(id));
            }
            let spec = Spec {
                tick: l.instrument.tick,
                depth: l.depth,
                span: l.span,
            };
            books.add(id, spec).map_err(|e| Error::Book(id, e))?;
            let lane = engine
                .lane(id, l.instrument.tick)
                .map_err(|e| Error::Lane(id, e))?;
            listed.push(Listed {
                instrument: l.instrument,
                fees: l.fees,
                lane,
                traded: Qty::ZERO,
                last: None,
            });
        }
        Ok(Paper {
            inner,
            engine,
            orders: Orders::new(config.ack_timeout),
            budget: config.budget,
            books,
            listed,
            queue: config.queue,
            latency: config.latency,
            protection: config.protection,
            ready: false,
            ring: VecDeque::new(),
            paid: BTreeMap::new(),
            outs: Outs::default(),
            diff: Diff::default(),
            attrib: Attrib::default(),
            inferred: Vec::new(),
            bids: Vec::new(),
            asks: Vec::new(),
            changes: Vec::new(),
            shrinks: Vec::new(),
            label: String::new(),
            accepts: 0,
            execs: 0,
        })
    }

    pub fn inner(&self) -> &A {
        &self.inner
    }

    pub fn book(&self, instrument: &InstrumentId) -> Option<&Book> {
        self.books.slot(instrument).map(|s| self.books.get(s))
    }

    pub fn open(&self, coid: ClientOrderId) -> Option<Open> {
        self.engine.open(coid)
    }

    fn listing(&self, instrument: &InstrumentId) -> Option<usize> {
        self.books
            .slot(instrument)
            .map(|s| usize::try_from(s.0).expect("u32 fits usize"))
    }

    fn listing_of(&self, coid: ClientOrderId) -> Option<usize> {
        self.orders
            .get(coid)
            .and_then(|e| self.listing(&e.order.instrument))
    }

    fn send(&mut self, now: Time, cmd: Command, out: &mut Out) {
        if self.latency == Span::ZERO {
            self.deliver(now, cmd, out);
        } else {
            self.ring.push_back((now + self.latency, cmd));
        }
    }

    fn due(&mut self, now: Time, out: &mut Out) {
        while let Some(&(at, cmd)) = self.ring.front() {
            if at > now {
                break;
            }
            self.ring.pop_front();
            self.deliver(at, cmd, out);
        }
    }

    fn deliver(&mut self, now: Time, cmd: Command, out: &mut Out) {
        match cmd {
            Command::Submit(o) => self.submit(now, &o),
            Command::Amend { coid, px, qty } => {
                if let Some(i) = self.listing_of(coid) {
                    let book = self.books.get(slot(i));
                    self.engine.amend(now, coid, px, qty, book, &mut self.outs);
                }
            }
            Command::Cancel { coid } => self.engine.cancel(now, coid, &mut self.outs),
            Command::CancelAll { instrument: None } => {
                self.engine.cancel_all(now, None, &mut self.outs);
            }
            Command::CancelAll {
                instrument: Some(id),
            } => {
                if let Some(i) = self.listing(&id) {
                    let lane = self.listed[i].lane;
                    self.engine.cancel_all(now, Some(lane), &mut self.outs);
                }
            }
            Command::Subscribe(_) | Command::Unsubscribe(_) | Command::Snapshot => {}
        }
        self.settle(out);
    }

    fn band(&self, i: usize, side: Side) -> Px {
        let l = &self.listed[i];
        let opposite = match side {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        };
        self.engine
            .last(l.lane)
            .or_else(|| self.books.get(slot(i)).best(opposite).map(|v| v.px))
            .and_then(|r| r.mul::<9, 9>(self.protection, Rounding::Down))
            .and_then(|b| b.round_to(l.instrument.tick, Rounding::Down))
            .unwrap_or(Px::ZERO)
    }

    fn then(&self, i: usize, side: Side, then: Then) -> matcher::Then {
        match then {
            Then::Market => matcher::Then::Market {
                band: self.band(i, side),
            },
            Then::Within(d) => matcher::Then::Within(d),
        }
    }

    fn submit(&mut self, now: Time, o: &Order) {
        let Some(i) = self.listing(&o.instrument) else {
            return;
        };
        let kind = match o.kind {
            OrderKind::Limit(px) => Kind::Limit(px),
            OrderKind::Market => Kind::Market {
                band: self.band(i, o.side),
            },
            OrderKind::Stop {
                trigger,
                on: _,
                then,
            } => Kind::Stop {
                trigger,
                then: self.then(i, o.side, then),
            },
            OrderKind::Trail {
                gap,
                step,
                on: _,
                then,
            } => Kind::Trail {
                gap,
                step,
                then: self.then(i, o.side, then),
            },
        };
        let ask = Ask {
            coid: o.coid,
            lane: self.listed[i].lane,
            side: o.side,
            qty: o.qty,
            kind,
            tif: match o.tif {
                Tif::Gtc => matcher::Tif::Gtc,
                Tif::Ioc => matcher::Tif::Ioc,
                Tif::Fok => matcher::Tif::Fok,
            },
            post_only: o.post_only,
        };
        let book = self.books.get(slot(i));
        self.engine.submit(now, &ask, book, &mut self.outs);
    }

    fn settle(&mut self, out: &mut Out) {
        for k in 0..self.outs.0.len() {
            let o = self.outs.0[k];
            let coid = o.coid;
            let fact = match o.what {
                What::Accepted => {
                    self.accepts += 1;
                    Fact::Ack {
                        coid,
                        voi: VenueOrderId(text(&mut self.label, 'P', self.accepts)),
                        venue_ts: None,
                    }
                }
                What::Rejected(why) => Fact::Nack {
                    coid,
                    code: code(why),
                    text: why.to_string(),
                    venue_ts: None,
                },
                What::Filled {
                    px,
                    qty,
                    leaves,
                    liquidity,
                } => {
                    let done = leaves.is_zero();
                    let Some(fill) = self.fill(&o, px, qty, liquidity, done, out) else {
                        continue;
                    };
                    Fact::Fill {
                        coid: Some(coid),
                        fill,
                    }
                }
                What::Amended { px, qty } => Fact::Amended {
                    coid: Some(coid),
                    voi: None,
                    px,
                    qty,
                    venue_ts: None,
                },
                What::AmendRejected(why) => Fact::AmendNack {
                    coid,
                    code: code(why),
                    text: why.to_string(),
                },
                What::Canceled => {
                    self.paid.remove(&coid);
                    Fact::Canceled {
                        coid: Some(coid),
                        voi: None,
                        venue_ts: None,
                    }
                }
                What::CancelRejected(why) => Fact::CancelNack {
                    coid,
                    code: code(why),
                    text: why.to_string(),
                },
                What::Expired => {
                    self.paid.remove(&coid);
                    Fact::Expired {
                        coid: Some(coid),
                        voi: None,
                        venue_ts: None,
                    }
                }
                What::Triggered { trigger } => Fact::Triggered {
                    coid: Some(coid),
                    voi: None,
                    trigger,
                    venue_ts: None,
                },
            };
            self.orders.apply(fact, o.at, out);
        }
        self.outs.0.clear();
    }

    fn fill(
        &mut self,
        o: &matcher::Out,
        px: Px,
        qty: Qty,
        liquidity: venue::Liquidity,
        done: bool,
        out: &mut Out,
    ) -> Option<Fill> {
        let order = self.orders.get(o.coid)?.order;
        let l = &self.listed[self.listing(&order.instrument)?];
        let rated = l.fees.fee(&l.instrument, order.side, liquidity, px, qty);
        let flat = l
            .instrument
            .value
            .value(qty, px)
            .and_then(Amount::checked_abs)
            .and_then(|value| capped(&mut self.paid, o.coid, &l.fees, value, done));
        let fee = rated
            .zip(flat)
            .and_then(|(r, f)| r.checked_add(f))
            .unwrap_or_else(|| {
                out.close_all(venue::Why::Fault(Fault::Protocol(
                    "paper: fee out of range",
                )));
                Amount::ZERO
            });
        self.execs += 1;
        Some(Fill {
            instrument: order.instrument,
            side: order.side,
            voi: None,
            exec: ExecId(text(&mut self.label, 'E', self.execs)),
            px,
            qty,
            fee,
            fee_asset: l.instrument.settle,
            liquidity,
            ts: Ts::local(o.at),
        })
    }

    fn absorb(&mut self, now: Time, start: usize, out: &mut Out) {
        for k in start..out.events.len() {
            match self.read(&out.events[k]) {
                Seen::Book(i, snapshot, ts) => self.update(now, i, snapshot, ts),
                Seen::Trade(i, px, qty, aggressor) => {
                    let l = &mut self.listed[i];
                    l.traded = l.traded.checked_add(qty).unwrap_or(l.traded);
                    l.last = Some(px);
                    let book = self.books.get(slot(i));
                    self.engine
                        .trade(now, l.lane, book, px, qty, aggressor, &mut self.outs);
                }
                Seen::Gap(i, ts) => self.clear(now, i, Reason::Gap, ts),
                Seen::Ready => self.ready = true,
                Seen::Down(ts) => {
                    self.ready = false;
                    for i in 0..self.listed.len() {
                        self.clear(now, i, Reason::Session, ts);
                    }
                }
                Seen::Other => {}
            }
            self.settle(out);
        }
    }

    fn read(&mut self, e: &Event) -> Seen {
        match e {
            Event::Market(MarketEvent::Book {
                instrument,
                snapshot,
                levels,
                ts,
                ..
            }) => {
                let Some(i) = self.listing(instrument) else {
                    return Seen::Other;
                };
                if *snapshot {
                    self.top(levels);
                } else {
                    self.delta(i, levels);
                }
                Seen::Book(i, *snapshot, *ts)
            }
            Event::Market(MarketEvent::Trade {
                instrument,
                px,
                qty,
                aggressor,
                ..
            }) if qty.is_positive() => self
                .listing(instrument)
                .map_or(Seen::Other, |i| Seen::Trade(i, *px, *qty, *aggressor)),
            Event::Market(MarketEvent::Gap { key, ts }) => self
                .listing(&key.instrument)
                .map_or(Seen::Other, |i| Seen::Gap(i, *ts)),
            Event::Session(SessionEvent::Ready { .. }) => Seen::Ready,
            Event::Session(SessionEvent::Down { ts, .. }) => Seen::Down(*ts),
            _ => Seen::Other,
        }
    }

    fn top(&mut self, levels: &[venue::Level]) {
        self.bids.clear();
        self.asks.clear();
        for l in levels {
            let v = book::Level {
                px: l.px,
                qty: l.qty,
                orders: None,
            };
            match l.side {
                Side::Buy => self.bids.push(v),
                Side::Sell => self.asks.push(v),
            }
        }
    }

    fn delta(&mut self, i: usize, levels: &[venue::Level]) {
        let book = self.books.get(slot(i));
        self.changes.clear();
        self.shrinks.clear();
        for l in levels {
            let here = book.level(l.side, l.px);
            let action = match (here, l.qty.is_zero()) {
                (None, true) => continue,
                (None, false) => Action::New,
                (Some(_), true) => Action::Delete,
                (Some(_), false) => Action::Update,
            };
            if let Some(h) = here
                && h.qty > l.qty
            {
                self.shrinks.push(Shrink {
                    side: l.side,
                    px: l.px,
                    by: h.qty - l.qty,
                });
            }
            self.changes.push(Change {
                side: l.side,
                px: l.px,
                qty: l.qty,
                orders: None,
                action,
            });
        }
    }

    fn update(&mut self, now: Time, i: usize, snapshot: bool, ts: Ts) {
        let book = self.books.get_mut(slot(i));
        let ok = if snapshot {
            let top = Top {
                bids: &self.bids,
                asks: &self.asks,
            };
            book.replace(ts, top, &mut self.diff).is_ok()
        } else {
            let m = Msg::Delta {
                instrument: book.instrument(),
                seq: book.seq().map_or(1, |s| s + 1),
                ts,
                changes: &self.changes,
            };
            book.apply(&m).is_ok()
        };
        let (changes, shrinks): (&[Change], &[Shrink]) = match (ok, snapshot) {
            (false, _) => (&[], &[]),
            (true, true) => (self.diff.changes(), self.diff.shrinks()),
            (true, false) => (&self.changes, &self.shrinks),
        };
        let l = &mut self.listed[i];
        let (traded, last) = (mem::take(&mut l.traded), l.last.take());
        let book = self.books.get(slot(i));
        if self.queue == Queue::ProRata
            && self
                .attrib
                .run(shrinks, traded, last, &mut self.inferred)
                .is_ok()
        {
            for inferred in &self.inferred {
                if let Inferred::Cancel { side, px, qty } = *inferred {
                    self.engine.shrink(l.lane, book, side, px, qty);
                }
            }
        }
        self.engine.book(now, l.lane, book, changes, &mut self.outs);
    }

    fn clear(&mut self, now: Time, i: usize, why: Reason, ts: Ts) {
        let book = self.books.get_mut(slot(i));
        let m = Msg::Clear {
            instrument: book.instrument(),
            seq: book.seq().map_or(1, |s| s + 1),
            ts,
            why,
        };
        if book.apply(&m).is_ok() {
            let l = &mut self.listed[i];
            l.traded = Qty::ZERO;
            l.last = None;
            self.engine
                .book(now, l.lane, self.books.get(slot(i)), &[], &mut self.outs);
        }
    }
}

impl<A: Adapter> Adapter for Paper<'_, A> {
    fn caps(&self) -> Caps {
        Caps {
            kinds: Kinds {
                market: true,
                ioc: true,
                fok: true,
                stop: true,
                trail: true,
            },
            flags: Flags {
                post_only: true,
                reduce_only: false,
            },
            amend: Amend::InPlace,
            address: Address::ClientId,
            cancel_all: true,
            sep: self.inner.caps().sep,
        }
    }

    fn channels(&self) -> &[Chan] {
        self.inner.channels()
    }

    fn command(&mut self, now: Time, cmd: Command, out: &mut Out) {
        self.due(now, out);
        let caps = self.caps();
        let ready = self.ready;
        match cmd {
            Command::Submit(o) => {
                let instrument = self
                    .listing(&o.instrument)
                    .map(|i| &self.listed[i].instrument);
                let mut gate = Gate {
                    caps: offered(caps, o.kind),
                    instrument,
                    ready,
                    budget: &mut self.budget,
                };
                if self.orders.submit(now, o, &mut gate, out) {
                    self.send(now, cmd, out);
                }
            }
            Command::Amend { coid, px, qty } => {
                let instrument = self.listing_of(coid).map(|i| &self.listed[i].instrument);
                let mut gate = Gate {
                    caps,
                    instrument,
                    ready,
                    budget: &mut self.budget,
                };
                if self
                    .orders
                    .amend(now, coid, px, qty, &mut gate, out)
                    .is_some()
                {
                    self.send(now, cmd, out);
                }
            }
            Command::Cancel { coid } => {
                let mut gate = Gate {
                    caps,
                    instrument: None,
                    ready,
                    budget: &mut self.budget,
                };
                if self.orders.cancel(now, coid, &mut gate, out).is_some() {
                    self.send(now, cmd, out);
                }
            }
            Command::CancelAll { .. } => self.send(now, cmd, out),
            Command::Subscribe(_) | Command::Unsubscribe(_) | Command::Snapshot => {
                let start = out.events.len();
                self.inner.command(now, cmd, out);
                self.absorb(now, start, out);
            }
        }
    }

    fn frame(&mut self, now: Time, chan: Chan, f: Frame<'_>, out: &mut Out) {
        self.due(now, out);
        let start = out.events.len();
        self.inner.frame(now, chan, f, out);
        self.absorb(now, start, out);
    }

    fn link(&mut self, now: Time, chan: Chan, link: &Link, out: &mut Out) {
        self.due(now, out);
        let start = out.events.len();
        self.inner.link(now, chan, link, out);
        self.absorb(now, start, out);
    }

    fn reply(&mut self, now: Time, id: u64, reply: Reply<'_>, out: &mut Out) {
        self.due(now, out);
        let start = out.events.len();
        self.inner.reply(now, id, reply, out);
        self.absorb(now, start, out);
    }

    fn tick(&mut self, now: Time, out: &mut Out) {
        self.due(now, out);
        self.orders.tick(now, out);
        let start = out.events.len();
        self.inner.tick(now, out);
        self.absorb(now, start, out);
    }

    fn deadline(&self) -> Option<Time> {
        [
            self.inner.deadline(),
            self.orders.deadline(),
            self.ring.front().map(|r| r.0),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}
