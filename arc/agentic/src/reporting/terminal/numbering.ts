/**
 * Identifies a milestone across its occurrences, so they share one number.
 * A milestone in a loop adds its occurrence, as in `1.3.2`.
 */
export interface MilestoneKey {
  key: string;
  loop?: boolean;
}

interface Counter {
  number: number;
  iteration: number;
}

/**
 * Numbers the milestones of a stage in the order they first appear: `1.1`,
 * `1.2`, and so on, restarting at each stage. Before the first stage, titles
 * stay unnumbered.
 */
export class Numbering {
  private stage = 0;
  private readonly counters = new Map<string, Counter>();

  /** Starts a stage, or with `0` the unnumbered part before the first one. */
  begin(stage: number): void {
    this.stage = stage;
    this.counters.clear();
  }

  title(title: string, milestone?: MilestoneKey): string {
    if (this.stage === 0) {
      return title;
    }
    const key: string = milestone?.key ?? title;
    const counter: Counter = this.counters.get(key) ?? {
      number: this.counters.size + 1,
      iteration: 0,
    };
    counter.iteration += 1;
    this.counters.set(key, counter);
    const iteration: string = milestone?.loop ? `.${counter.iteration}` : "";
    return `${this.stage}.${counter.number}${iteration} ${title}`;
  }
}
