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

const IAM_WILDCARD = [
  /^[ \t]*actions\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /^[ \t]*resources\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /["']?\b(?:Action|Resource|Principal)\b["']?\s{0,16}[:=]\s{0,16}\[?\s{0,16}["']\*["']/g,
  /["']?\bPrincipal\b["']?\s{0,16}[:=]\s{0,16}\{[^}]{0,200}["']\*["']/g,
  /\bidentifiers\s{0,16}=\s{0,16}\[\s{0,16}["']\*["']/gim,
  /^[ \t]*not_(?:actions|resources)\s{0,16}=/gim,
  /^[ \t]*not_principals\s{0,16}\{/gim,
  /["']?\bNot(?:Action|Resource|Principal)\b["']?\s{0,16}[:=]/g,
];

const EFFECT = /["']?\beffect\b["']?\s{0,16}[:=]\s{0,16}["']?(Allow|Deny)\b/i;

const enclosingOpen = (text: string, index: number): number => {
  let depth = 0;

  for (let at = index - 1; at >= 0; at -= 1) {
    if (text[at] === '}') depth += 1;
    if (text[at] !== '{') continue;
    if (depth === 0) return at;

    depth -= 1;
  }

  return -1;
};

/** The block's own text, with every nested block dropped, so one statement never reads a sibling's effect */
const ownLevel = (block: string): string => {
  let depth = 0;
  let kept = '';

  for (const char of block) {
    if (char === '{') depth += 1;
    if (depth === 1) kept += char;
    if (char === '}') depth -= 1;
  }

  return kept;
};

/** A statement with no effect of its own allows, as an IAM policy document does by default */
const deniesAt = (text: string, index: number): boolean => {
  for (
    let open = enclosingOpen(text, index);
    open !== -1;
    open = enclosingOpen(text, open)
  ) {
    const block = balancedSpan(text, open, '{', '}');
    const effect = block === null ? null : EFFECT.exec(ownLevel(block));

    if (effect !== null) return effect[1].toLowerCase() === 'deny';
  }

  return false;
};

export const hasIamWildcard = (content: string): boolean => {
  const stripped = stripHclComments(content);

  return IAM_WILDCARD.some((rule) =>
    [...stripped.matchAll(rule)].some(
      (match) => !deniesAt(stripped, match.index)
    )
  );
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

const ENCRYPTION_DISABLED =
  /\b(?:\w{0,40}_)?encrypted\s{0,16}=\s{0,16}false\b|\b\w{0,40}encryption_enabled\s{0,16}=\s{0,16}false\b|\bencrypt_at_rest\s{0,16}\{[^}]{0,200}\benabled\s{0,16}=\s{0,16}false\b/i;

export const disablesEncryption = (content: string): boolean =>
  ENCRYPTION_DISABLED.test(stripHclComments(content));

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

const SECRET_IN_DATA =
  /^[ \t]*[\w-]{0,64}(?:password|secret|token|api_key|access_key|client_secret|private_key)[ \t]*=[ \t]*"(?!\$\{)[^"]{6,4096}"/im;

const VARIABLE_BLOCK = /\bvariable\s{1,16}"([\w-]{1,128})"\s{0,16}\{/g;

const SECRET_NAME =
  /password|secret|token|api_key|access_key|client_secret|private_key/i;

const LITERAL_DEFAULT = /\bdefault\s{0,16}=\s{0,16}"(?!\$\{)[^"]{6,4096}"/;

const hasSecretVariableDefault = (content: string): boolean => {
  const stripped = stripHclComments(content);

  return [...stripped.matchAll(VARIABLE_BLOCK)].some((match) => {
    if (!SECRET_NAME.test(match[1])) return false;

    const block = balancedSpan(
      stripped,
      match.index + match[0].length - 1,
      '{',
      '}'
    );

    return block !== null && LITERAL_DEFAULT.test(block);
  });
};

export const hasSecretInData = (content: string): boolean =>
  SECRET_IN_DATA.test(content) || hasSecretVariableDefault(content);
