# Flat charges

- STATUS: CLOSED
- PRIORITY: 50
- TAGS: release

Fees are rates on the value of a fill. Broker charges also have flat parts
per order. Take the rule from the broker's contract note, not from memory.

2026-12-11: done as Fees.order: Capped, min(rate x value filled so far, cap)
per order; a flat charge is a large rate with the charge as the cap. The rule
came from Upstox's charges endpoint, not from a contract note: 32 answers,
brokerage min(rate x value, 30) per order (roundtrip task 20261210-440004).
Transcripts: one fill under the cap, two fills of one order crossing it, one
fill over it, a resting order filled by two trades, the capped part on top
of a value rate, a flat charge, and a negative rate or cap refused. Released
in v0.2.0.
