# Stops and trailing stops

- STATUS: CLOSED
- PRIORITY: 80
- TAGS: stage

Stage 3 of the stops and trails design. matcher v0.2.0 holds and fires them;
the paper venue says so in its caps and maps the two kinds to the engine.

2026-12-11: done. `Kinds.stop` and `Kinds.trail` are true. A basis other
than the last trade is refused with `Deny::Unsupported`. `Then::Market`
takes the market-order band when the order arrives. `What::Triggered`
becomes `OrderEvent::Triggered`. The engine's `Through` and `BadGap` are
venue rejects with codes 10 and 11, like its other reasons; the design page
said `Deny::BadPx` (D15 there). Of the 17 transcripts 16 are unchanged and
`setup` prints the two caps as true. Six new ones: a stop that takes and one
that rests, a stop that becomes a market order on a stock and on an option,
a 5 % trail with fees and the capped part, what is refused, amend, cancel
and a link drop, and a stop under latency with a replay.

A stop fires on a trade from the feed only. venue_upstox emits none yet
(its task 20261210-400006), so on live Upstox books a stop stays held and a
trail gets no trigger.
