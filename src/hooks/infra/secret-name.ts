import type { InfraVerdict } from '../../types/hooks/infra.js';
import { setsSecretVariable } from '../secrets/env-files.js';
import { SIGNATURES } from '../secrets/patterns.js';

const QUOTES = /^["']|["']$/g;

/** The secrets checker's verdict on a variable in an environment file: proven only by a provider's signature, a lead otherwise */
export const literalSecretVerdictOf = (
  name: string,
  raw: string
): InfraVerdict | null => {
  const value = raw.replace(QUOTES, '');

  if (!setsSecretVariable([name, value])) return null;

  return SIGNATURES.some((signature) => signature.regex.test(value))
    ? 'secret-in-data'
    : 'possible-secret';
};
