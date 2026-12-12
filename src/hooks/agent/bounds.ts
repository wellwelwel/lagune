/** A `with` block whose header sets a wall-clock bound on everything inside it */
const TIME_BOUND_HEADER =
  /^[ \t]{0,256}(?:async[ \t]{1,16})?with\b[^\n]{0,512}?\b(?:asyncio[ \t]{0,16}\.[ \t]{0,16}timeout(?:_at)?|anyio[ \t]{0,16}\.[ \t]{0,16}(?:fail_after|move_on_after))[ \t]{0,16}\(/;

const unbounded = (): boolean => false;

const indentOf = (line: string): number => {
  let indent = 0;

  while (line[indent] === ' ' || line[indent] === '\t') indent += 1;

  return indent;
};

/** The index of the line that holds the offset `at`, given where each line starts */
const lineAt = (starts: Uint32Array, at: number): number => {
  let low = 0;
  let high = starts.length - 1;

  while (low < high) {
    const middle = (low + high + 1) >>> 1;

    if (starts[middle] <= at) low = middle;
    else high = middle - 1;
  }

  return low;
};

/** JavaScript sets a time cap only as an option, never as a block around the call */
export const javascriptTimeBounds = (): ((at: number) => boolean) => unbounded;

/** Whether the Python code at an offset runs inside a `with` or `async with` block that bounds it in time */
export const pythonTimeBounds = (bare: string): ((at: number) => boolean) => {
  const lines = bare.split('\n');
  const starts = new Uint32Array(lines.length);
  const bounded = new Uint8Array(lines.length);
  const indents: number[] = [];
  const headers: boolean[] = [];
  let open = 0;
  let offset = 0;

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];

    starts[index] = offset;
    offset += line.length + 1;

    if (line.trim().length === 0) continue;

    const indent = indentOf(line);

    while (indents.length > 0 && indents[indents.length - 1] >= indent) {
      indents.pop();
      if (headers.pop() === true) open -= 1;
    }

    const header = TIME_BOUND_HEADER.test(line);

    bounded[index] = open > 0 || header ? 1 : 0;
    indents.push(indent);
    headers.push(header);
    if (header) open += 1;
  }

  return (at) => bounded[lineAt(starts, at)] === 1;
};
