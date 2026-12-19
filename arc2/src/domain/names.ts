/** Names the objects of a run in the order they are met: `o000000000000`, `o000000000001`, … */
export class InstanceNames {
  private index = 0;

  next(): string {
    const name = `o${String(this.index).padStart(12, "0")}`;
    this.index += 1;
    return name;
  }
}
