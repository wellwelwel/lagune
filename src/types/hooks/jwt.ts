import type { LanguageId } from '../scan.js';

export type JwtVerdict = 'unsafe' | 'unpinned' | 'safe' | 'invalid';

/** What an algorithms allowlist proves: unsafe, sound, or held where the file cannot read it */
export type JwtPin = 'unsafe' | 'sound' | 'unresolved';

/** A file's code lines with the names it declares, and the pin already read at each declaration */
export type JwtSource = {
  lines: readonly string[];
  language: LanguageId;
  declarations: ReadonlyMap<string, readonly number[]>;
  pins: Map<number, JwtPin | null>;
};
