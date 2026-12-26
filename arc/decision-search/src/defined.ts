export function defined<V>(value: V | undefined): V {
  if (value === undefined) throw new TypeError("An expected value is missing");
  return value;
}
