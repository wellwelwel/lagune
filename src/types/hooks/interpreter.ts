export type InterpreterVerdict = 'careful' | 'safe';

/** A call that is a sink unless the argument passed by keyword, or else the one at its position, is exactly a name `safe` accepts */
export type GuardedCallRule = {
  call: RegExp;
  keyword: RegExp;
  position: number;
  safe: RegExp;
  detail: string;
};

/** A call that is a sink unless the file proves its receiver harmless: a `literal`, a name a `binding` declares, or a name a `construction` builds from one. `call` captures a named receiver, else the dot of an unnamed one, else the name of a bare call */
export type ReceiverCallRule = {
  call: RegExp;
  literal: RegExp;
  binding: RegExp;
  boundName: RegExp;
  construction: RegExp;
  detail: string;
};
