# Kaizen record of arc-dataset

The target is the command `/arc-dataset` together with its worker, the
`arc-dataset` agent. The command takes one puzzle after another through its
dataset, one scored run of the solver and its progress record. A round was good
when one rule set, inferred from the training pairs alone, reproduces every pair
and the scored run is an exact match. The minutes of a run are minutes at work,
as the history script counts them. Those of a whole round lie between its commit
and the one before.

## 2026-12-31

**Progress:** the first visit. The transcripts hold 30 runs of the agent, from 25
to 27 December. 29 wrote their dataset, and a usage limit cut the last one off.
None asked for an enhancement, and none was sent back for a fault. A run took 26
minutes in the median and was compacted once. The command has finished 71 rounds
since 26 December. The 43 since 28 December are known only from their commits
and records, and two of these records tell of a dataset that was sent back. A
round took 36 minutes in the median until then and 75 since. The scored run was
an exact match in 61 rounds, and 599 of all 665 runs were. From the 61st round to
the 70th, with grids of 56 to 64 cells, only 4 scored runs matched. The records
of the other 6 find the cause in the matrices that the solver's model types, not
in the rules of the datasets. No dataset needed a NUC. The first round proposed
the quote-free NUC 279, which was Rejected.

| Change | Cause | What it should bring | Outcome |
| --- | --- | --- | --- |
| Profile, "Write the rules" and "Validate only what the rules assume", and the skill's check of a handoff: one rule decides each object's kind from its properties, a validation of that kind may follow, then the transformation, and an object of no kind is not drawn. Two datasets of this form are the models | The profile still had each implementation pass the kind and forbade a rule that assigns one. Since 24 December the rules decide it, so all 30 runs were told at their start to set that part of the profile aside | No launch message that overrides the profile, and every new dataset opens with one statement that decides the kind | open |
| Profile, "Follow the existing datasets" and "Document and hand off": a run reads the two models and two or three related datasets, which it finds by the titles of the progress records, and skips the README's text above the entries. It adds one entry of about 300 words and nothing above the entries, where it corrects a sentence that became untrue so that it stays true | The profile had each run read the README's section on the datasets, which now has 102,000 words. The README took over a third of all characters that the runs read and 18 % of their time. A round made it 1,338 words longer in the median, and 654 since 28 December, counted as the words of `arc/README.md` in the round's commit less those in its parent. The lines that these commits add hold 1,480 and 892 words, because they repeat sentences that were only wrapped anew | No run reads what stands above the entries, and a round makes the README 200 to 400 words longer, counted in the same way: about 300 for its entry, and hardly any above the entries. Where the entry is a page in `arc/docs/datasets/`, its words count together with those of `arc/README.md`. The price to watch is a new dataset whose form departs from the others | open |
| Profile, "Check": at most three candidates, about twenty random orders and a few dozen wrong descriptions settle the rules, then the list follows once on the final file. One command in the checkout is the loader check, and scripts go into files. What the runs looked up in the solver's source stands in the profile | Checks took 31 % of the runs' time, 257 minutes. In about 105 of these, the agent waited for rule orders, divisions and wrong descriptions, and no run that tried every order found two results. 8 runs built a copy of `arc/` for the loader check, an inline script hung for 20 minutes, and all 30 read the solver's source, for 9 % of the time | At most 20 minutes for a run in the median, of which it waits about 4 for its commands instead of 7, each command counted from its call to its result. No copy of `arc/` and no hanging script. The price to watch is a fault of a dataset that the smaller checks miss | open |
| Skill, "Write the dataset", "Run the puzzle" and "Suggest solver changes": the caller neither repeats the agent's checks nor replays other datasets, further runs start together, at most six at a time, and a suggestion rests on its own round and measures nothing | From the handoffs to the commits of 27 rounds, analyses of the solver took 117 of 275 minutes. All 71 records suggest solver changes, and none has been made since. In each of the 43 rounds since 28 December, the caller also replayed the saved states of all datasets, up to 1,120, and never found a difference, and in 28 of them it had worked out the rules itself. These rounds made ten further runs in the median, two at a time. Together the runs took 18 minutes in the median, from the first start to the last end in the record's table, while the longest single one took 3. Before that, five at once met no limit of the provider | Up to six further runs take hardly longer than the longest of them, and ten about 5 minutes in the median instead of 18. A dataset is committed about 5 minutes after its handoff instead of 8 to 9. The price to watch is a run that the provider refuses because of the others | open |
| `nuc.md`, a new file beside the skill, holds what only a round with a NUC needs. The ARC rule links to it and to the proposal rules instead of repeating them | The loop reads its skill again before each round and after each compaction. About 1,900 of its 6,787 words concerned NUCs, which no dataset of the 71 rounds needed. The rule, which every agent loads, said a part of it once more | A skill of about 4,650 words, and a round that does need a NUC reads `nuc.md` before it drafts one | open |
| Profile: the commands that print the training and the test pairs work in Git Bash, too | With backslashes they fail there, so the runs that used it had to rewrite them | Nothing to measure | done |

**Proposals:** none.
