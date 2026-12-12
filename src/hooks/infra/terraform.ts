import type {
  BlockTree,
  IamDocument,
  IamMatch,
  IamWildcard,
  InfraVerdict,
} from '../../types/hooks/infra.js';
import { namesSecretVariable } from '../secrets/env-files.js';
import { literalSecretVerdictOf } from './secret-name.js';

const OPEN_CIDR =
  /(?:cidr_blocks?|cidr_ipv4|cidr_ipv6)\s{0,16}=\s{0,16}\[?\s{0,16}["'](?:0\.0\.0\.0\/0|::\/0)["']|["']::\/0["']/;

const SENSITIVE_PORTS = [
  22, 23, 25, 135, 139, 445, 1433, 1521, 2049, 2375, 2376, 27017, 3306, 3389,
  5432, 5601, 5984, 6379, 7001, 8020, 9000, 9042, 9200, 9300, 11211,
];

const PORT_ASSIGNMENT =
  /\b(?:from_port|to_port|port)\s{0,16}=\s{0,16}(\d{1,5})\b/g;

/** Protocol "-1" stands for all protocols, opening every port at once */
const OPEN_PROTOCOL = /\b(?:protocol|ip_protocol)\s{0,16}=\s{0,16}["']-1["']/;

const stripBlockComments = (content: string): string => {
  const kept: string[] = [];
  let cursor = 0;

  while (cursor < content.length) {
    const open = content.indexOf('/*', cursor);
    const close = open === -1 ? -1 : content.indexOf('*/', open + 2);

    if (close === -1) break;

    kept.push(content.slice(cursor, open));
    cursor = close + 2;
  }

  kept.push(content.slice(cursor));

  return kept.join(' ');
};

/** Strips HCL comments so braces inside them do not corrupt block matching */
const stripHclComments = (content: string): string =>
  stripBlockComments(content)
    .split('\n')
    .map((line) => line.replace(/#[^\n]*/, '').replace(/(^|[^:])\/\/.*/, '$1'))
    .join('\n');

const balancedSpan = (
  text: string,
  openIndex: number,
  open: string,
  close: string
): string | null => {
  let depth = 0;
  const limit = Math.min(text.length, openIndex + 20000);

  for (let index = openIndex; index < limit; index += 1) {
    if (text[index] === open) depth += 1;
    else if (text[index] === close) {
      depth -= 1;

      if (depth === 0) return text.slice(openIndex, index + 1);
    }
  }

  return null;
};

const topLevelObjects = (list: string): string[] => {
  const objects: string[] = [];
  let index = 0;

  while (index < list.length) {
    if (list[index] !== '{') {
      index += 1;
      continue;
    }

    const object = balancedSpan(list, index, '{', '}');

    if (object === null) break;

    objects.push(object);
    index += object.length;
  }

  return objects;
};

const INGRESS_OPENER =
  /(?:\bingress\b\s{0,16}=?\s{0,16}|dynamic\s{1,16}"ingress"\s{0,16}|"ingress"\s{0,16}:\s{0,16})([{[])/g;

const INGRESS_RULE_RESOURCE =
  /\bresource\s{1,16}"(aws_security_group_rule|aws_vpc_security_group_ingress_rule)"\s{1,16}"[^"]{0,200}"\s{0,16}\{/g;

const INGRESS_TYPE = /\btype\s{0,16}=\s{0,16}["']ingress["']/;

const ingressRuleResources = (stripped: string): string[] =>
  [...stripped.matchAll(INGRESS_RULE_RESOURCE)].flatMap((match) => {
    const body = balancedSpan(
      stripped,
      match.index + match[0].length - 1,
      '{',
      '}'
    );

    if (body === null) return [];
    if (match[1] === 'aws_security_group_rule' && !INGRESS_TYPE.test(body))
      return [];

    return [body];
  });

/** Egress blocks are never extracted, so a safe-port CIDR and a sensitive port in separate blocks cannot combine into a false positive */
const ingressRuleBodies = (content: string): string[] => {
  const stripped = stripHclComments(content);
  const inline = [...stripped.matchAll(INGRESS_OPENER)].flatMap((match) => {
    const open = match[1];
    const start = match.index + match[0].length - 1;
    const block = balancedSpan(stripped, start, open, open === '{' ? '}' : ']');

    if (block === null) return [];

    return open === '[' ? topLevelObjects(block) : [block];
  });

  return [...inline, ...ingressRuleResources(stripped)];
};

const namesSensitivePort = (body: string): boolean =>
  [...body.matchAll(PORT_ASSIGNMENT)].some((match) =>
    SENSITIVE_PORTS.includes(Number(match[1]))
  );

const coversSensitivePort = (body: string): boolean => {
  if (namesSensitivePort(body) || OPEN_PROTOCOL.test(body)) return true;

  const from = /\bfrom_port\s{0,16}=\s{0,16}(\d{1,5})/.exec(body);
  const to = /\bto_port\s{0,16}=\s{0,16}(\d{1,5})/.exec(body);

  if (from === null || to === null) return false;

  const low = Number(from[1]);
  const high = Number(to[1]);

  return SENSITIVE_PORTS.some((port) => low <= port && port <= high);
};

export const hasPublicIngress = (content: string): boolean =>
  ingressRuleBodies(content).some(
    (body) => OPEN_CIDR.test(body) && coversSensitivePort(body)
  );

const ACTION_WILDCARDS = [
  /^[ \t]*actions\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /["']?\bAction\b["']?\s{0,16}[:=]\s{0,16}\[?\s{0,16}["']\*["']/g,
  /^[ \t]*not_actions\s{0,16}=/gim,
  /["']?\bNotAction\b["']?\s{0,16}[:=]/g,
];

const PRINCIPAL_WILDCARDS = [
  /["']?\bPrincipal\b["']?\s{0,16}[:=]\s{0,16}\[?\s{0,16}["']\*["']/g,
  /["']?\bPrincipal\b["']?\s{0,16}[:=]\s{0,16}\{[^}]{0,200}["']\*["']/g,
  /\bidentifiers\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /^[ \t]*not_principals\s{0,16}\{/gim,
  /["']?\bNotPrincipal\b["']?\s{0,16}[:=]/g,
];

const RESOURCE_WILDCARDS = [
  /^[ \t]*resources\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /["']?\bResource\b["']?\s{0,16}[:=]\s{0,16}\[?\s{0,16}["']\*["']/g,
  /^[ \t]*not_resources\s{0,16}=/gim,
  /["']?\bNotResource\b["']?\s{0,16}[:=]/g,
];

const IAM_WILDCARDS: readonly (readonly [IamWildcard, readonly RegExp[]])[] = [
  ['action', ACTION_WILDCARDS],
  ['principal', PRINCIPAL_WILDCARDS],
  ['resource', RESOURCE_WILDCARDS],
];

const STATEMENT_KEY =
  /["']?\b(?:effect|actions|not_actions|resources|not_resources|principals|not_principals|Effect|Action|NotAction|Resource|NotResource|Principal|NotPrincipal)\b["']?\s{0,16}[:={]/;

const EFFECT = /["']?\beffect\b["']?\s{0,16}[:=]\s{0,16}["']?(Allow|Deny)\b/i;

const CONDITION = /["']?\bcondition\b["']?\s{0,16}[:={]/i;

const ACTION_KEY = /["']?\b(?:Action|actions)\b["']?\s{0,16}[:=]\s{0,16}/;

const QUOTED = /"([^"]{1,200})"/g;

const OBJECT_READ = /^s3:GetObject(?:Version)?$/i;

const RESOURCE_HEADER =
  /\bresource\s{1,16}"([\w-]{1,128})"\s{1,16}"[^"]{0,200}"\s{0,16}\{/g;

/** Policies that only cap what IAM grants elsewhere, never granting on their own */
const CAPPING_POLICIES: ReadonlySet<string> = new Set([
  'aws_organizations_policy',
  'aws_vpc_endpoint',
  'aws_vpc_endpoint_policy',
]);

/** In a key policy, "*" as the resource names the key itself */
const KEY_POLICIES: ReadonlySet<string> = new Set([
  'aws_kms_key',
  'aws_kms_key_policy',
  'aws_kms_replica_key',
  'aws_kms_external_key',
  'aws_kms_replica_external_key',
]);

const wildcardsIn = (text: string): IamMatch[] =>
  IAM_WILDCARDS.flatMap(([wildcard, rules]) =>
    rules.flatMap((rule) =>
      [...text.matchAll(rule)].map((match): IamMatch => ({
        wildcard,
        index: match.index,
      }))
    )
  ).toSorted((left, right) => left.index - right.index);

const blockTreeOf = (text: string, matches: readonly IamMatch[]): BlockTree => {
  const tree: BlockTree = {
    parent: new Map(),
    close: new Map(),
    children: new Map([[-1, []]]),
    enclosing: new Map(),
  };
  const stack: number[] = [];
  let next = 0;

  for (let index = 0; index < text.length; index += 1) {
    const top = stack.at(-1) ?? -1;

    for (; next < matches.length && matches[next].index <= index; next += 1)
      tree.enclosing.set(matches[next].index, top);

    if (text[index] === '{') {
      tree.parent.set(index, top);
      tree.children.set(index, []);
      tree.children.get(top)?.push(index);
      stack.push(index);
      continue;
    }

    if (text[index] !== '}') continue;

    const open = stack.pop();

    if (open !== undefined) tree.close.set(open, index);
  }

  return tree;
};

const iamDocumentOf = (
  text: string,
  matches: readonly IamMatch[]
): IamDocument => ({
  text,
  tree: blockTreeOf(text, matches),
  headers: new Map(
    [...text.matchAll(RESOURCE_HEADER)].map((header): [number, string] => [
      header.index + header[0].length - 1,
      header[1],
    ])
  ),
  ownTexts: new Map(),
  statements: new Map(),
  resources: new Map(),
  denials: new Map(),
});

/** The block's text with each nested block reduced to `{}`, so a statement never reads a sibling's effect or condition */
const ownTextOf = (document: IamDocument, open: number): string => {
  if (open === -1) return '';

  const known = document.ownTexts.get(open);

  if (known !== undefined) return known;

  const { text, tree } = document;
  const end = tree.close.get(open) ?? text.length;
  let own = '';
  let cursor = open + 1;

  for (const child of tree.children.get(open) ?? []) {
    own += text.slice(cursor, child + 1);
    cursor = tree.close.get(child) ?? end;
  }

  own += text.slice(cursor, end);
  document.ownTexts.set(open, own);

  return own;
};

/** The nearest block, from `open` outward, that `accepts`, remembered for every block on the way */
const nearestBlock = (
  document: IamDocument,
  memory: Map<number, number>,
  open: number,
  accepts: (block: number) => boolean
): number => {
  const visited: number[] = [];
  let block = open;

  while (block !== -1 && !memory.has(block) && !accepts(block)) {
    visited.push(block);
    block = document.tree.parent.get(block) ?? -1;
  }

  const found = block === -1 ? -1 : (memory.get(block) ?? block);

  for (const passed of [...visited, block]) memory.set(passed, found);

  return found;
};

const statementAt = (document: IamDocument, index: number): number =>
  nearestBlock(
    document,
    document.statements,
    document.tree.enclosing.get(index) ?? -1,
    (block) => STATEMENT_KEY.test(ownTextOf(document, block))
  );

const resourceTypeOf = (
  document: IamDocument,
  statement: number
): string | null =>
  document.headers.get(
    nearestBlock(document, document.resources, statement, (block) =>
      document.headers.has(block)
    )
  ) ?? null;

/** A statement with no effect of its own allows, as an IAM policy document does by default */
const denies = (document: IamDocument, statement: number): boolean =>
  EFFECT.exec(ownTextOf(document, statement))?.[1].toLowerCase() === 'deny';

const isConditioned = (document: IamDocument, statement: number): boolean =>
  CONDITION.test(ownTextOf(document, statement));

const deniesConditionally = (
  document: IamDocument,
  policy: number
): boolean => {
  const known = document.denials.get(policy);

  if (known !== undefined) return known;

  const denial = (document.tree.children.get(policy) ?? []).some(
    (statement) =>
      denies(document, statement) && isConditioned(document, statement)
  );

  document.denials.set(policy, denial);

  return denial;
};

/** The statement's action value, a quoted name or a list of them, read up to its closing quote or bracket */
const actionsOf = (own: string): string[] => {
  const key = ACTION_KEY.exec(own);

  if (key === null) return [];

  const start = key.index + key[0].length;
  const end =
    own[start] === '[' ? own.indexOf(']', start) : own.indexOf('"', start + 1);

  if (end === -1) return [];

  return [...own.slice(start, end + 1).matchAll(QUOTED)].map(
    (match) => match[1]
  );
};

const readsObjectsOnly = (
  document: IamDocument,
  statement: number
): boolean => {
  const actions = actionsOf(ownTextOf(document, statement));

  return (
    actions.length > 0 && actions.every((action) => OBJECT_READ.test(action))
  );
};

/** A condition on the statement, or a conditional Deny beside it, may scope who the wildcard admits */
const principalVerdictOf = (
  document: IamDocument,
  statement: number
): InfraVerdict => {
  if (
    isConditioned(document, statement) ||
    deniesConditionally(document, document.tree.parent.get(statement) ?? -1)
  )
    return 'iam-broad-scope';

  return readsObjectsOnly(document, statement)
    ? 'public-read-policy'
    : 'iam-wildcard';
};

const iamVerdictOf = (
  document: IamDocument,
  wildcard: IamWildcard,
  statement: number
): InfraVerdict | null => {
  if (denies(document, statement)) return null;

  const type = resourceTypeOf(document, statement);

  if (type !== null && CAPPING_POLICIES.has(type)) return null;
  if (wildcard === 'action') return 'iam-wildcard';
  if (wildcard === 'principal') return principalVerdictOf(document, statement);

  return type !== null && KEY_POLICIES.has(type) ? null : 'iam-broad-scope';
};

export const iamVerdictsOf = (content: string): InfraVerdict[] => {
  const text = stripHclComments(content);
  const matches = wildcardsIn(text);

  if (matches.length === 0) return [];

  const document = iamDocumentOf(text, matches);
  const verdicts = IAM_WILDCARDS.flatMap(([wildcard]) => {
    const statements = new Set(
      matches
        .filter((match) => match.wildcard === wildcard)
        .map((match) => statementAt(document, match.index))
    );

    return [...statements].map((statement) =>
      iamVerdictOf(document, wildcard, statement)
    );
  });

  return [...new Set(verdicts.filter((verdict) => verdict !== null))];
};

export const hasUnpinnedModule = (content: string): boolean =>
  content
    .split('\n')
    .some(
      (line) =>
        /\bsource\s{0,16}=\s{0,16}"(?:(?:git::|git@|github\.com\/|bitbucket\.org\/)|https:\/\/(?=[^"]{0,500}\.git))[^"]{0,500}"/i.test(
          line
        ) && !/\?ref=[0-9a-f]{6,40}\b/i.test(line)
    );

/** Infrastructure, double, and host encryption add a layer over the encryption the platform always applies, so switching one off leaves the data encrypted */
const ENCRYPTION_DISABLED = [
  /\b(?:\w{0,40}_)?encrypted\s{0,16}=\s{0,16}false\b/i,
  /\b(?!(?:infrastructure|double|host)_encryption_enabled)\w{0,40}encryption_enabled\s{0,16}=\s{0,16}false\b/i,
  /\bencryption_disabled\s{0,16}=\s{0,16}true\b/i,
  /\b(?:encrypt_at_rest|node_to_node_encryption)\s{0,16}\{[^}]{0,200}\benabled\s{0,16}=\s{0,16}false\b/i,
];

export const disablesEncryption = (content: string): boolean => {
  const stripped = stripHclComments(content);

  return ENCRYPTION_DISABLED.some((pattern) => pattern.test(stripped));
};

const PUBLIC_DATABASE = /\bpublicly_accessible\s{0,16}=\s{0,16}true\b/i;

const PUBLIC_WRITE_ACL =
  /\b(?:acl|predefined_acl)\s{0,16}=\s{0,16}["'](?:public-read-write|publicReadWrite)["']/i;

const PUBLIC_READ_ACL =
  /\b(?:acl|predefined_acl)\s{0,16}=\s{0,16}["'](?:public-read|authenticated-read|publicRead|authenticatedRead)["']/i;

export const exposesDatabase = (content: string): boolean =>
  PUBLIC_DATABASE.test(stripHclComments(content));

export const grantsPublicWrite = (content: string): boolean =>
  PUBLIC_WRITE_ACL.test(stripHclComments(content));

export const grantsPublicRead = (content: string): boolean =>
  PUBLIC_READ_ACL.test(stripHclComments(content));

const ATTRIBUTE = /^[ \t]*([\w-]{1,64})[ \t]*=[ \t]*("[^"\n]{0,4096}")/gm;

const VARIABLE_BLOCK = /\bvariable\s{1,16}"([\w-]{1,128})"\s{0,16}\{/g;

const DEFAULT = /\bdefault\s{0,16}=\s{0,16}("[^"\n]{0,4096}")/;

const defaultVerdictOf = (
  stripped: string,
  variable: RegExpExecArray
): InfraVerdict | null => {
  if (!namesSecretVariable(variable[1])) return null;

  const block = balancedSpan(
    stripped,
    variable.index + variable[0].length - 1,
    '{',
    '}'
  );
  const fallback = block === null ? null : DEFAULT.exec(block);

  return fallback === null
    ? null
    : literalSecretVerdictOf(variable[1], fallback[1]);
};

export const manifestSecretVerdictsOf = (content: string): InfraVerdict[] => {
  const stripped = stripHclComments(content);
  const attributes = [...content.matchAll(ATTRIBUTE)].map((attribute) =>
    literalSecretVerdictOf(attribute[1], attribute[2])
  );
  const defaults = [...stripped.matchAll(VARIABLE_BLOCK)].map((variable) =>
    defaultVerdictOf(stripped, variable)
  );

  return [...attributes, ...defaults].filter((verdict) => verdict !== null);
};
