export type InterpreterVerdict = 'careful' | 'safe';

/** A call that is a sink unless the argument passed by keyword, or else the one at its position, is exactly a name `safe` accepts */
export type GuardedCallRule = {
  call: RegExp;
  keyword: RegExp;
  position: number;
  safe: RegExp;
  detail: string;
};
