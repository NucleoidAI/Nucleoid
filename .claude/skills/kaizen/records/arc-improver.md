# Kaizen record of arc-improver

The target is the command `/arc-improver` together with its worker, the
`arc-improver` agent. The command takes one cause after another, and for each a
fresh agent changes the solver in `arc/agentic/` and measures the change with paid
runs. A run of the agent is good when the change it leaves in the checkout solves
more puzzles than chance explains, or as many at clearly less effort, and when it
has disturbed no other session's runs. A run of the solver matches when its
prediction is an exact match.

## 2026-12-31

**Progress:** the first visit. The agent was added on 24 December and has never
run. Its work was done in ordinary sessions instead: seven of them, which this
visit read, made the ten commits that changed the solver's code on 25 and 26
December. Six times they compared two versions, with 31 to 102 runs of each, and
no difference in matches was larger than chance explains. The progress records
of the 72 rounds of `/arc-dataset` since then hold 162 suggestions for the
solver, many of them for the same cause, and none has been taken up. In these
rounds, 607 of 676 runs matched, and 62 of the 72 scored ones, but only 6 of the
last 12 scored ones. The records of the other 6 find the cause in cells that the
solver's model typed or drew wrongly, not in the rules of the datasets.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Profile, "How to work" and "Run a copy": both versions run side by side from copies, through a module hook that the profile now holds, and only a change that is kept reaches the checkout | The profile brought each change into the checkout before it was measured. Other sessions run the solver from the same files, and on 25 December the scored run of one of them used another one's code before that was measured. A copy has no key, so three sessions first had to set up such a hook | No unmeasured change in the checkout and no scored run that meets one. The price to watch is a hook that no longer fits the way the solver starts | open |
| Profile, "Runs" and "Decide": two groups of 30 puzzles without a dataset, or two groups of eight and seven with one on which runs fail. The logs of the second group stay closed until the decision, and a lead counts when a permutation test gives it at most one chance in ten | The profile kept a change when more runs matched on at least twelve puzzles, run at least twice with each version. In a simulation of the smallest such measurement, with the spread of the recorded runs, a change that does nothing led in matches in 41 of 100 cases, and a true gain of 10 points stood out from chance in only 23. It also measured only on puzzles without a dataset, while the scored runs now fail on puzzles with one | In simulations of the new sizes, the lead of a change that does nothing counts in 6 to 7 of 100 cases, a true gain of 10 points on puzzles without a dataset in about 65, and one of 15 points on puzzles with one in about 60. There, a gain that exists only where the agent read the logs counts in 23 of 100 cases, and in 62 when it reads them all. The price to watch is the size: 170 to 290 runs for a change, and a gain of 5 points on puzzles without a dataset is still missed in about 70 of 100 cases | open |
| Profile, "A refused run is no result": stop at the key's limit, leave the refused runs out, make them up with both versions after the reset, and hand back when that is far away | The limit ended three measurements on 25 December, one of them with 24 runs that never got an answer. The profile did not say what to do then | No refused run in a comparison, as many runs with both versions, and a handoff that names the missing runs and the time of the reset | open |
| Profile, "See what is known", "Change", "Replay recorded runs" and the documents: begin with the suggestions in the progress records and the README's Verification, replay recorded runs, try a change on two or three puzzles before its measurement, and write down each measurement, also of a change taken back | The profile did not mention the progress records. One session found by reading its earlier runs, not by measuring, that the model took a bare refusal for a judgement on its work: 79 new declarations came too early in 60 runs, and 47 of them were never sent again | The first change is aimed at a cause that several records name, a replay shows how many recorded runs it would have changed, and Verification has a few lines on each measurement | open |
| Profile, "What stays as it is" and "Where to improve": it names the search, the new start when calls go in circles and the random kind names as decisions of the user, and it lists the files of today's solver | The solver got these parts after the profile was written. It did not say that they stay, and it left out the four files that hold them and the open checks | No change that takes one of these parts out | open |
| Skill `arc-improver`, new, and the passages that name it: only the user starts the command. It takes the cause that most progress records name, gives each to a fresh agent, waits at the key's limit, and reports each change with a patch of its own | Nothing started the agent. The 72 rounds of `/arc-dataset` wrote 162 suggestions for the solver into their records, and none was taken up. With one more round, 37 of 73 records name the same cause, a wrong drawing that no check notices | Causes measured and changes kept: the entries under Verification in `arc/agentic/README.md` name both, and none comes from this agent today. More of the scored runs in the newest 12 records of `arc/docs/` match, by the difference under Runs: today 6. The price to watch is the key that the rounds share, with 170 to 290 runs for a cause | open |

The profile grew from 2,126 to 3,198 words, 133 of them the code of the hook. The
new skill has 1,385.

**Proposals:**

- 2026-12-31, `approved` as drawn, and built the same day: a command
  `/arc-improver` that picks the cause, gives each one to a fresh agent, waits
  when the key is at its limit and reports after each cause. The last row of the
  table says why, and what it should bring. A drawing of 25 December, which
  replaces the agent with a loop, a harness and a dataset improver, is still
  undecided. The command would fit it as well.
