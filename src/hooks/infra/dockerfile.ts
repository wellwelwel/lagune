import { SECRET_NAME } from './secret-name.js';

const finalStage = (content: string): string => {
  const lines = content.split('\n');
  let start = 0;

  lines.forEach((line, index) => {
    if (/^\s*FROM\s+/i.test(line)) start = index;
  });

  return lines.slice(start).join('\n');
};

/** The last USER of the final stage decides. Without one, the user is the base image's, which the file cannot show */
export const runsAsRoot = (content: string): boolean => {
  const users = [...finalStage(content).matchAll(/^[ \t]*USER[ \t]+(\S+)/gim)];

  if (users.length === 0) return false;

  return /^(?:root|0)\b/i.test(users[users.length - 1][1]);
};

const ARG_OR_ENV = /^(ARG|ENV)[ \t]/i;

const ASSIGNMENT = /(?:^|[ \t])([\w.-]{1,128})=("[^"]*"|'[^']*'|[^\s"']\S*)/g;

const LEGACY_ENV = /^([\w.-]{1,128})[ \t]+(\S.*)$/;

const NOT_A_SECRET_VALUE =
  /_(?:url|uri|path|file|dir|endpoint|host|name|length|ttl|expiry|header)$/i;

const holdsLiteralSecret = (name: string, raw: string): boolean => {
  const value = raw.replace(/^["']|["']$/g, '');

  return (
    SECRET_NAME.test(name) &&
    !NOT_A_SECRET_VALUE.test(name) &&
    value.length >= 6 &&
    !/^[$/]/.test(value)
  );
};

const declaredPairs = (keyword: string, rest: string): [string, string][] => {
  const assignments = [...rest.matchAll(ASSIGNMENT)].map(
    (match): [string, string] => [match[1], match[2]]
  );

  if (assignments.length > 0 || keyword.toUpperCase() !== 'ENV')
    return assignments;

  const legacy = LEGACY_ENV.exec(rest.trim());

  return legacy === null ? [] : [[legacy[1], legacy[2]]];
};

/** An ARG or ENV value stays in the image's history and config, readable by anyone who pulls the image */
export const bakesSecretIntoImage = (content: string): boolean =>
  content.split('\n').some((line) => {
    const instruction = line.trimStart();
    const keyword = ARG_OR_ENV.exec(instruction);

    return (
      keyword !== null &&
      declaredPairs(keyword[1], instruction.slice(4)).some(([name, value]) =>
        holdsLiteralSecret(name, value)
      )
    );
  });

const DOWNLOADER = /\b(?:curl|wget)\b/;

const SHELL_STAGE =
  /^\s{0,16}(?:sudo\s{1,16})?(?:(?:\/usr)?\/bin\/|\/usr\/bin\/env\s{1,16})?(?:sh|bash|zsh|dash|ash)\b/;

const SHELL_RUNS_DOWNLOAD =
  /\b(?:sh|bash|zsh|dash|ash)\s{1,16}-c\s{1,16}["']?\$\([^)]{0,400}\b(?:curl|wget)\b|\b(?:sh|bash|zsh|dash|ash|source)\s{1,16}<\(\s{0,16}(?:curl|wget)\b/;

const VERIFIED =
  /\b(?:sha(?:1|256|384|512)sum|shasum|b2sum)\b[^|;&]{0,200}\s(?:-c|--check)\b|\bgpg\b[^|;&]{0,200}\s--verify\b|\bcosign\s{1,8}verify(?:-blob)?\b|\bminisign\b[^|;&]{0,200}\s-V\b/i;

const pipesDownloadIntoShell = (line: string): boolean =>
  line
    .split('|')
    .some(
      (stage, index, stages) =>
        index > 0 &&
        SHELL_STAGE.test(stage) &&
        stages.slice(0, index).some((earlier) => DOWNLOADER.test(earlier))
    );

export const hasCurlPipe = (content: string): boolean =>
  content
    .replace(/\\\s{0,16}\n/g, ' ')
    .split('\n')
    .some(
      (line) =>
        (pipesDownloadIntoShell(line) || SHELL_RUNS_DOWNLOAD.test(line)) &&
        !VERIFIED.test(line)
    );

const finalImage = (content: string): string | null => {
  const lines = content.split('\n');
  let image: string | null = null;

  for (const line of lines) {
    const match = /^\s*FROM\s+(\S+)/i.exec(line);

    if (match !== null) image = match[1];
  }

  return image;
};

export const hasMutableFrom = (content: string): boolean => {
  const image = finalImage(content);

  if (image === null) return false;

  return !/@sha256:/.test(image) && !/^scratch$/i.test(image);
};
