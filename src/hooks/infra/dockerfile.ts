import type { InfraVerdict } from '../../types/hooks/infra.js';
import { literalSecretVerdictOf } from './secret-name.js';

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

const joinContinuations = (content: string): string =>
  content.replace(/\\\s{0,16}\n/g, ' ');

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
export const imageSecretVerdictsOf = (content: string): InfraVerdict[] =>
  joinContinuations(content)
    .split('\n')
    .flatMap((line) => {
      const instruction = line.trimStart();
      const keyword = ARG_OR_ENV.exec(instruction);

      if (keyword === null) return [];

      return declaredPairs(keyword[1], instruction.slice(4))
        .map(([name, value]) => literalSecretVerdictOf(name, value))
        .filter((verdict) => verdict !== null);
    });

const DOWNLOADER = /\b(?:curl|wget)\b/;

/** An interpreter runs the script it reads from standard input only when no -c or -e hands it code of its own */
const SHELL_STAGE =
  /^\s{0,16}(?:sudo(?:\s{1,16}-[\w-]{1,32}){0,8}\s{1,16})?(?:(?:\/usr)?\/bin\/|\/usr\/bin\/env\s{1,16})?(?:(?:sh|bash|zsh|dash|ash)\b|(?:python[\d.]{0,8}|php|perl|ruby|node)(?=\s{0,16}(?:-{1,2}(?:\s|$)|$)))/;

const SHELL_RUNS_DOWNLOAD =
  /\b(?:sh|bash|zsh|dash|ash)\s{1,16}-c\s{1,16}["']?\$\([^)]{0,400}\b(?:curl|wget)\b|\b(?:sh|bash|zsh|dash|ash|source)\s{1,16}<\(\s{0,16}(?:curl|wget)\b/;

const COMMAND_SEPARATOR = /&&|\|\||;/;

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
  joinContinuations(content)
    .split('\n')
    .some((line) =>
      line
        .split(COMMAND_SEPARATOR)
        .some(
          (command) =>
            pipesDownloadIntoShell(command) || SHELL_RUNS_DOWNLOAD.test(command)
        )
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
