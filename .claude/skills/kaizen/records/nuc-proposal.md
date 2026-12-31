# Kaizen record of nuc-proposal

The target is the command `/nuc-proposal` together with its worker, the
`nuc-proposal` agent. A run of the agent works in phases, each begun by a
message of the caller: a prototype with its cases and counterparts, the finished
candidate, and after the improvement pass the recheck and the freeze. All
minutes below are minutes at work, as the history script counts them.

## 2026-12-31

**Progress:** the first visit. The transcripts go back to 25 November and hold
40 runs of the agent. 38 finished, one was cut off, and the one for NUC 282 was
still going. Until 7 December a run took 167 minutes in the median, its first
phase 65 and its last one 41. The ten runs for new NUCs since 25 December took
454, 192 and 129, and were compacted 15 times instead of once. The outcomes did
not improve with that: of the 27 NUCs until 7 December, 22 were Accepted and 5
Automatic-Accepted. Of the ten later ones, 4 were Accepted, 2
Automatic-Accepted, 1 was Rejected, and 3 were still open.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Skill, "Write the compared cases": cases and counterparts are written once and by hand, with a clear lead, and then frozen | The search for shorter accepted programs had no end. It filled most of the first phase of NUCs 268 and 289 and a third of NUC 291's, where settled cases changed again. For NUC 289, about 1.7 million programs ran without a hit | A first phase below about 90 minutes when tokens are compared: NUCs 268, 285, 289 and 291 took 184, 122, 451 and 260. The price to watch is counterpart fairness, which failed in 5 of the 23 NUCs that were compared | open |
| Skill, "Check and hand off" and "Brief and review the workers": one clean run answers a question, an edit repeats only what it can change, and the caller repeats no check of a worker | Checks piled up from NUC to NUC, and each role and phase ran the same ones again. For NUC 258, all 203 deliberate faults ran again in a last phase that changed no code | A last phase of about 40 minutes, as until 7 December: the eight NUCs since then took 21 to 719. No second round of all deliberate faults for one candidate | open |
| Skill, "Preserve syntax compatibility": a table of accepted programs runs as files, at the prompt and beside the new form as soon as the prototype works | Breaks at the prompt, or in a later reading of the parser, came to light in finished candidates. NUCs 244, 259 and 279 were Rejected for one, and NUC 274 went back to work for 410 minutes | No Rejected NUC and no reopened candidate for such a break | open |
| Skill, "Draft and prototype": promise what the request needs, narrow the promise when a wrong answer comes back, and add nothing after the checkpoint | NUC 282 was extended again after its checkpoints, and one late extension broke what had worked. It was open after 2,944 minutes and 35 follow-ups | No follow-up after the preparation checkpoint that adds behavior, and rarely more than five in a run | open |
| Profile: it points to the skill instead of repeating it, and has it read again after each compaction | Six of the ten runs since 25 December read the skill only at their start, although they were compacted 8 to 97 times | A run reads the skill again after each compaction | open |
| `CLAUDE.md` and two rules: the flow is in `arc/agentic/src/flow.ts`, and the examples are in `arc/dataset/` | They named places under `arc/src/`, which is gone | Nothing to measure | done |
| Skill and `proposals.instructions.md`, "Clear build caches after every outcome": a continuous cycle deletes the build output of the NUC it finished without asking, and keeps what an unfinished NUC still needs | No file said how a continuous cycle gets this space back, so all six sessions with a transcript that finished NUCs in such cycles asked about it. The runs for NUCs 268 and 291 ended a phase unfinished for lack of space while finished NUCs held about 95 GB | No session asks about the build output of a finished NUC, against all six so far. No run ends a phase unfinished for lack of space while a finished NUC holds some, against 2 of the 10 for new NUCs since 25 December. `history.ts nuc-proposal` lists the questions that were answered, and `--run` shows the others and the unfinished phases as messages about free space | open |

**Proposals:**

- 2026-12-31, `approved` as drawn, and built the same day: delete a finished NUC's
  build caches in continuous cycles, too, without asking, as after a single round.
  The last row of the table says why, and what it should bring.
