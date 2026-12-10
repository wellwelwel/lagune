export type AgentVerdict = 'uncapped' | 'safe' | 'undetermined' | 'invalid';

export type CallVerdict = Exclude<AgentVerdict, 'invalid'>;

/** A runtime whose loop runs unbounded unless the call caps it */
export type AgentRuntime = {
  imports: RegExp;
  calls: RegExp;
  uncapped: string;
  undetermined: string;
};

export type RuntimeVerdicts = {
  runtime: AgentRuntime;
  verdicts: CallVerdict[];
};

/** A stretch of the file, from its first offset to the one past its last */
export type CodeSpan = {
  from: number;
  to: number;
  kind: 'arguments' | 'members';
};

/** The file read twice at the same offsets: `code` keeps every string, `bare` blanks them with every comment, and `declarations` maps each name to where its value is written */
export type AgentSource = {
  code: string;
  bare: string;
  declarations: ReadonlyMap<string, readonly CodeSpan[]>;
};

/** The names a call's options may arrive through, and whether some arrive through an expression no declaration names */
export type Carriers = { names: string[]; opaque: boolean };

export type AgentDialect = {
  cap: RegExp;
  declarations: RegExp;
  carriersOf: (source: AgentSource, span: CodeSpan) => Carriers;
};
