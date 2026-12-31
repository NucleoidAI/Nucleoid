# Kaizen record of kaizen

The target is the command `/kaizen` together with its worker, the `kaizen`
agent. A run of the agent is one visit to a target. A visit was good when its
caller finds nothing to send back, and when the next visit to that target can
measure what the changes brought. The minutes of a run are minutes at work, as
the history script counts them.

## 2026-12-31

**Progress:** the first visit. The command has been in use since 31 December, for
one round over all targets. This visit is the last of that round and is left out
of the numbers. The five before it finished after 49, 47, 48, 63 and 84 minutes,
with 19 compactions and 1.5 million output tokens in all. They made 28 changes to
the instructions, and too few runs have followed to judge any of them. The caller
sent each visit back once, with 3, 3, 4, 3 and 3 points, counted in the full text
of its follow-ups. Correcting these 16 points took 55 of the 292 minutes, and the
caller's checks another 41. The five agents wrote 210 script files, many of them
for the same questions, which options of `history.ts` could answer.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Profile, "Take facts from the source" and "Try it on the run that failed": a statement about code is looked up or tried out, and a new passage is carried out on the files of the run that failed | 4 of the 16 points. Three statements about code, a setting or a tool were wrong or left something out, and one of them came from a README. A table of tests would have missed the very break it was written for | No such point in a follow-up of the caller | open |
| Profile, "Put it where it is read", "Try it on what went well, too" and "Runs without a transcript", and the skill's check that no passage reaches too far | 5 of the 16 points. A passage stood where its reader does not look, left out what another file says, or forbade too much. One agreed with all 36 runs that have a transcript, but not with at least five of the 277 decided NUCs | At most one such point in a visit. The first two had two each. The caller found all five, so its check stays | open |
| Profile, "The record": own scripts leave out the copies of requests, and a list says where each number comes from | 3 of the 16 points. The copies hold the results of the calls a second time, so a count of their characters comes out about twice as high. All five agents counted numbers again, because two counts differed or no script was kept | No such point, and no number counted again because its source is missing | open |
| Profile, "Prepare", "Lose nothing by accident", the bullet on open proposals and "Record the visit", and in the skill the caller's own copy and "Nothing is lost" | 4 of the 16 points. A rewrite had dropped a demand, a change had no row, a proposal did not name an older one that is still open, and a record told something private. `git diff` mixes a visit with those before it, so four of the five agents and the caller made copies of their own | No such point | open |
| Profile, "Record the visit" and "A target that has never run": a row says how its number is taken, and there is a way to visit a target without a run. Three rows in the records of `nuc-evaluate` and `arc-dataset` now say how they were measured | Of six open rows, tried as the next visit would, three did not say it. How to visit a target without a run stood only in the launch message | The next visit to a target measures each open row from its words alone. Tried once, two of the three rows did not give the numbers that stood in them, and were corrected | open |
| Skill, "Visit all of them", and the command's line in `CLAUDE.md`: `/kaizen all` visits every target that was never visited or has run on a later day than its last visit. A command comes before the agents it launches, `kaizen` comes last, and all proposals are asked about at the end | The command knew one target. The session of the first round had to settle by itself whom to visit, in which order and when to ask. It kept no notes before the third visit was over, although its context was compacted four times in the first five visits | The next round leaves out whoever has not run since, against none of six in the first. Its visits start no further apart than the first ones, 57 minutes in the median by the starts in `history.ts kaizen`. The round after it finds most changes worth keeping, by the Outcome columns of all records, where today 31 of 36 are open | open |

What the visits taught stood only in the launch messages, which grew from 299 to
1,373 words. It stands in the profile now, so the next launch message should need
no advice on how to work. For that, the profile grew from 2,151 to 2,540 words,
and the skill from 794 to 911. With `/kaizen all`, the skill has 1,312.

**Proposals:**

- 2026-12-31, `approved` as drawn, and built the same day: `/kaizen all` visits
  every target that was never visited or has run since, one after another, a
  command before the agents it launches and `kaizen` last. It asks about all
  proposals together after the last visit. The last row of the table says why, and
  what it should bring.
