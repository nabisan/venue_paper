# Move to venue v0.4.0

- STATUS: CLOSED
- PRIORITY: 70
- TAGS: release

venue v0.4.0 adds stop and trailing orders and `OrderEvent::Triggered` (its
task 20261206-280004). Pins moved: venue v0.4.0, matcher v0.1.1, book
v0.1.1. The caps gain `stop: false` and `trail: false`, so a stop or a trail
is refused with `Deny::Unsupported` before it reaches the engine. Of the 17
transcripts 16 are unchanged; `setup` prints the caps and shows the two new
fields. The paper venue holds and fires stops in a later release.
