const EVENT_EXPRESSION = /\$\{\{\s{0,16}github\.event\.([^}]{0,400})\}\}/gi;

const EXPRESSION = /\$\{\{([^}]{0,400})\}\}/g;

const HEAD_REF = /\bgithub\.head_ref\b/i;

const UNTRUSTED_EVENT_FIELD =
  /title|body|message|name|email|label|ref|head_ref|head_branch|comment|description|author|default_branch/i;

const TRIGGER_KEY = /^["']?on["']?\s{0,16}:/;

const TOP_LEVEL_KEY = /^[^\s#]/;

const HEAD_REF_EVENT = /\b(?:pull_request(?:_target)?|workflow_call)\b/;

/** Scoped to the bodies a step executes, a `run:` shell or a `script:` such as `actions/github-script` takes, so GitHub's own mitigation (a `github.event` value mapped into `env:` and read as `$VAR`) is not flagged */
const executedBodies = (content: string): string[] => {
  const lines = content.split('\n');
  const bodies: string[] = [];

  for (let index = 0; index < lines.length; index += 1) {
    const match = /^(\s*(?:-\s{0,4})?)(?:run|script)\s{0,16}:(.*)$/.exec(
      lines[index]
    );

    if (match === null) continue;

    const indent = match[1].length;
    const inline = match[2].trim();

    if (inline !== '' && !/^[|>]/.test(inline)) {
      bodies.push(inline);
      continue;
    }

    let body = '';

    for (let next = index + 1; next < lines.length; next += 1) {
      if (lines[next].trim() === '') continue;
      if (lines[next].search(/\S/) <= indent) break;

      body += `${lines[next]}\n`;
    }

    bodies.push(body);
  }

  return bodies;
};

/** GitHub sets github.head_ref only for a pull request event, or for the caller of a reusable workflow, and an action without triggers runs under its caller's */
const setsHeadRef = (content: string): boolean => {
  const lines = content.split('\n');
  const start = lines.findIndex((line) => TRIGGER_KEY.test(line));

  if (start === -1) return true;

  const end = lines.findIndex(
    (line, index) => index > start && TOP_LEVEL_KEY.test(line)
  );
  const triggers = lines.slice(start, end === -1 ? lines.length : end);

  return triggers.some((line) => HEAD_REF_EVENT.test(line));
};

const interpolatesHeadRef = (body: string): boolean =>
  [...body.matchAll(EXPRESSION)].some((match) => HEAD_REF.test(match[1]));

const interpolatesEventField = (body: string): boolean =>
  [...body.matchAll(EVENT_EXPRESSION)].some((match) =>
    UNTRUSTED_EVENT_FIELD.test(match[1])
  );

export const hasScriptInjection = (content: string): boolean => {
  const bodies = executedBodies(content);

  return (
    bodies.some(interpolatesEventField) ||
    (bodies.some(interpolatesHeadRef) && setsHeadRef(content))
  );
};

export const hasUnpinnedUses = (content: string): boolean =>
  content.split('\n').some((line) => {
    const match =
      /^\s*(?:-\s*)?uses\s*:\s*['"]?[\w.-]+\/[\w.-]+@([^\s'"]+)/i.exec(line);

    return match !== null && !/^[0-9a-f]{40}$/i.test(match[1]);
  });
