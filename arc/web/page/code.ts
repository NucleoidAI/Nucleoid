const token =
  /(#[^\n]*)|("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*')|(\$[A-Za-z_]\w*)|(@[A-Za-z_]\w*)|\b(\d+(?:\.\d+)?)\b|\b(class|if|else|elif|is|of|for|in|and|or|not|then|when|let|this|self|new|return|true|false|null|unknown|throw)\b/g;

const kinds: readonly string[] = [
  "comment",
  "string",
  "reference",
  "selector",
  "number",
  "keyword",
];

export function highlight(source: string): DocumentFragment {
  const fragment: DocumentFragment = document.createDocumentFragment();
  let index = 0;
  for (const match of source.matchAll(token)) {
    fragment.append(source.slice(index, match.index));
    const kind: number = match
      .slice(1)
      .findIndex((group: string | undefined) => group !== undefined);
    const span: HTMLElement = document.createElement("span");
    span.className = `tok-${kinds[kind] ?? "text"}`;
    span.textContent = match[0];
    fragment.append(span);
    index = match.index + match[0].length;
  }
  fragment.append(source.slice(index));
  return fragment;
}
