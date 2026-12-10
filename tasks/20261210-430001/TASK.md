# Paper venue around the matcher

- STATUS: CLOSED
- PRIORITY: 90
- TAGS: stage

Stage 4 of the matcher design. Paper is an Adapter around a feed adapter:
books from its market data, orders through venue::orders into the matcher,
latency, fees, market-order protection. Transcripts in tests/, and a replay
of the recorded inputs that must equal the live run.
