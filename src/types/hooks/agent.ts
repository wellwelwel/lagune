export type AgentVerdict = 'uncapped' | 'safe' | 'undetermined' | 'invalid';

/** What the options a call takes settle: a cap, proof of none, or neither */
export type CapReach = Exclude<AgentVerdict, 'invalid'>;

export type CallVerdict = CapReach | 'unreadable';

/** A name a runtime is called by, and whether its arguments must carry the prompt for the call to be the runtime's */
export type AgentCallee = { pattern: RegExp; takesPrompt: boolean };

/** A runtime whose loop runs unbounded unless the call caps it */
export type AgentRuntime = {
  imports: RegExp;
  callees: readonly AgentCallee[];
  uncapped: string;
  undetermined: string;
  unreadable: string;
  reportedBy: string | null;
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

/** The file read twice at the same offsets: `code` keeps every string, `bare` blanks them with every comment, `declarations` maps each name to the values it is given, and `written` holds the names the file changes in place */
export type AgentSource = {
  code: string;
  bare: string;
  declarations: ReadonlyMap<string, readonly CodeSpan[]>;
  written: ReadonlySet<string>;
};

/** What a carried value is: the arguments a call takes, or its options */
export type CarrierLevel = 'arguments' | 'options';

export type Carrier = { name: string; level: CarrierLevel };

/** The names a call's options may arrive through, whether some arrive through an expression no declaration names, and whether a cap sits among the options read */
export type Carriers = { names: Carrier[]; opaque: boolean; capped: boolean };

export type AgentDialect = {
  declarations: RegExp;
  writes: readonly RegExp[];
  structural: (content: string) => string;
  callCarriers: (source: AgentSource, args: CodeSpan) => Carriers;
  valueCarriers: (
    source: AgentSource,
    value: CodeSpan,
    level: CarrierLevel
  ) => Carriers;
  carriesPrompt: (source: AgentSource, args: CodeSpan) => boolean;
  timeBoundsOf: (bare: string) => (at: number) => boolean;
};
