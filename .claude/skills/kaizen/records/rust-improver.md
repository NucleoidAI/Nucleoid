# Kaizen record of rust-improver

The target is the `rust-improver` agent. It has no command of its own: the
session that changed code launches it once, before its final validation. In the
NUC flow, its pass stands between the proposer's finished candidate and the last
recheck. All minutes below are minutes at work, as the history script counts
them.

## 2026-12-31

**Progress:** the first visit. The transcripts go back to 27 November and hold
42 runs. 39 finished, two were cut off, and the one for NUC 294 was still going.
Until 7 December a pass took 25 minutes in the median and was never compacted.
The nine passes for new NUCs from 25 to 30 December took 77 and were compacted
15 times. The agent's own work took hardly longer, 21 minutes instead of 18, but
it waited 56 minutes for its commands instead of 7. The size of the candidates
explains only a part of that: NUC 195 added 184 lines of production code and its
pass took 28 minutes, NUC 291 added 145 and its pass took 125.

The pass is worth its place. 17 of the 27 that finished until 7 December
strengthened a test that could not show what it claimed, and passes found real
faults in the candidates of NUCs 181, 187, 189, 224, 274 and 283. Of the 210
NUCs on `main` that record a pass and add lines to `src/`, 39 say that it
changed nothing at all, neither code nor a test. 28 of these are among the 64
that add at most 60 lines, unit tests included. A rule that skips small changes
would have lost the other 36 passes, which did change something.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Profile, "Validation and completion", and the rule for the caller: the pass checks its own edits, and the caller asks for no more, since the final validation covers the whole change. An edit repeats only what it can change, and time is measured only where a cost may grow or an edit changes it | The briefs have always ordered the full suite, which took about 5 minutes until 7 December and 4 to 24 since. Since 25 December they have also ordered the caller's own checks, replays or generated programs. The proposer, the evaluator and the caller ran the suite, the lints and the replays again after the pass. No full suite and no comparison ever showed a fault in a pass's own edits, which Clippy and the compiler caught. In NUCs 258, 279, 289 and 291, a small late edit started a round of checks anew | A median of at most 50 minutes, which is what the late passes come to without the checks that are now left out, no full `cargo test` in a pass, and no second round of checks. The second pass for NUC 292, with a smaller scope and a brief that left the full suite to the proposer, took 39 minutes, where the first had taken 134. The price to watch is a fault of a pass that only the final validation finds | open |
| Profile, "Improvements": which tests prove nothing, how a doubt is settled, and how a planted fault is taken out again | Tests that prove nothing are the fault that the passes find most often, and the profile did not name them. What a failed `try` can prove stood only in 14 briefs between NUCs 169 and 195. That a file copied back can leave the faulty build in use, which misled the tests of NUCs 105 and 224, stood only in briefs as well, and the newest ones leave it out | At least every second pass strengthens or adds a test, and no evaluation finds one that cannot fail | open |
| Profile, "Scope": a large change is taken in parts, after its diff | Eight of the eleven passes since 25 December that worked on a NUC's code were compacted before their first edit in `src/`, and then read 109,000 to 456,000 characters more before it | No compaction before the first edit | open |
| Profile, last point: the handoff names every renamed, moved, or removed item | Every brief on a NUC's code asked for these items or for the statements that a change makes wrong, because the NUC names functions and tests | Nothing to measure | done |
| Profile: the rule alone says which tasks skip the pass, and the rules, which are in every agent's context, are not to be read again | The profile repeated the rule, and no run opened the rules as it asked | Nothing to measure | done |

**Proposals:** none.
