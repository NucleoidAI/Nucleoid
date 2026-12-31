# Kaizen record of nuc-evaluate

The target is the command `/nuc-evaluate` together with its worker, the
`nuc-evaluate` agent. The caller of a NUC launches the worker once for each
finished candidate, and a run ends with its decision and its evidence. All
minutes below are minutes at work, as the history script counts them.

## 2026-12-31

**Progress:** the first visit. The transcripts go back to 28 November and hold
36 runs of the agent. All of them finished, and none was sent back to work. Until
7 December a run took 50 minutes in the median and was hardly ever compacted. The
nine runs since 25 December took 81, up to 174, and were compacted 33 times. Of
the 27 NUCs until 7 December, 22 were Accepted and 5 Automatic-Accepted. Of the
nine later ones, 5 were Accepted, 2 Automatic-Accepted and 2 Rejected. No fault
that an evaluation missed has come to light since.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Skill, "Begin with what decides": the long runs start first, then the evaluator reads what the change could break, and compares both revisions as files, at the prompt and in sessions with `.undo`, `.redo` and deletions, in a table and one random run. The proposal skill's compatibility table has such sessions, too | The core gate's verdict came after 34 minutes in the median, and until 7 December after 17. The gate types no session, and the breaks that rejected NUCs 279 and 292 both lay in one, which the preparation had not tried | The core gate's verdict within about 20 minutes, counted from the start of the run to the first result that shows how `evaluate_proposal` ended on the candidate, and no NUC Rejected for a break in a typed session. Look at each hit, because replays, trials and the gate's source show similar words | open |
| Skill, "Bring each check to an end": one clean run answers a question, while a new question stays allowed. Deliberate faults and cost tables stay with the proposer, but the evaluator measures once what a change newly keeps, copies or repeats. A failed hard criterion ends the search | NUC 193 waited 90 minutes for 349,468 program runs, which found no break. In eight of the nine later runs, deliberate faults and measurements took about a quarter of the time and decided no outcome. NUCs 279 and 292 went on for 55 and 44 minutes after their break was certain | A median of about 60 minutes and no run above 100, where three of the last nine took more than 130. After a failed criterion, a report within about 20 minutes. The price to watch is a fault that comes to light after an evaluation | open |
| Skill, "Judge the counterparts": what a fair one is, how it is counted, and that it is looked for by hand. Whether a program counts that fits only the case's own data stays open, since it counted for NUCs 63 and 176, and not for 207, 217, 226, 245, 250 and 289 | The skill said nothing about fairness, although the evaluator judges it. Evaluators searched older NUCs for a standard and generated up to about 41 million programs, while the counterparts that decided NUCs 174, 176, 180, 189 and 268 were written by hand | No generated search, and none in older NUCs. The price to watch is a fair, shorter program that an evaluation overlooked | open |
| Skill, "Measure and decide" and "Return the evidence": whether a finding fails a check is the evaluator's judgment, for which the reasons in the NUC index are the precedents. They also say what a finding and an outcome file hold | Nothing said when a finding counts. The evaluators of NUCs 289 and 291 searched older evaluations for it, which had judged the same kinds both ways: memory failed NUCs 67, 221 and 241 and was only recorded for 83, 257 and 258. Five runs looked for the format of the outcome file, which has none | Each finding says whether it fails a check or is only recorded, and why. No search for a standard beyond the index | open |
| Profile: it points to the skill instead of repeating it. This profile and the proposer's have the skill read in the primary checkout, and again after each compaction | After only 5 of the 33 compactions was the skill read again within five minutes. Since 29 December, four evaluators and five proposers began with the copy in the candidate worktree, which can be older | Each run reads the skill in the primary checkout, and again after each compaction | open |
| `CONTRIBUTING.md`: a baseline entry can name `features` as its document, too | The list left it out | Nothing to measure | done |

**Proposals:** none.
