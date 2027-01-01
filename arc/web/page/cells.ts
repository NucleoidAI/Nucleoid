export interface Cell {
  text: string;
  width: number;
}

const emoji = /\p{RGI_Emoji}/gv;
const printable = /^[\x20-\x7e]*$/;

const wide: readonly (readonly [number, number])[] = [
  [0x1100, 0x115f],
  [0x2329, 0x232a],
  [0x2e80, 0x303e],
  [0x3040, 0x3247],
  [0x3250, 0x4dbf],
  [0x4e00, 0xa4c6],
  [0xa960, 0xa97c],
  [0xac00, 0xd7a3],
  [0xf900, 0xfaff],
  [0xfe10, 0xfe19],
  [0xfe30, 0xfe6b],
  [0xff01, 0xff60],
  [0xffe0, 0xffe6],
  [0x1b000, 0x1b001],
  [0x1f200, 0x1f251],
  [0x20000, 0x3fffd],
];

function widthOfCodePoint(code: number): number {
  if (code <= 0x1f || (code >= 0x7f && code <= 0x9f)) {
    return 0;
  }
  if (code >= 0x300 && code <= 0x36f) {
    return 0;
  }
  return wide.some(([from, to]) => code >= from && code <= to) ? 2 : 1;
}

export function isPrintable(text: string): boolean {
  return printable.test(text);
}

export function cellsOf(text: string): Cell[] {
  const cells: Cell[] = [];
  const spell = (part: string): void => {
    for (const character of part) {
      const width: number = widthOfCodePoint(character.codePointAt(0) ?? 0);
      const last: Cell | undefined = cells.at(-1);
      if (width > 0) {
        cells.push({ text: character, width });
      } else if (last) {
        last.text += character;
      }
    }
  };
  let index = 0;
  for (const match of text.matchAll(emoji)) {
    spell(text.slice(index, match.index));
    cells.push({ text: match[0], width: 2 });
    index = match.index + match[0].length;
  }
  spell(text.slice(index));
  return cells;
}

export function widthOf(text: string): number {
  return isPrintable(text)
    ? text.length
    : cellsOf(text).reduce((sum: number, cell: Cell) => sum + cell.width, 0);
}
