import type { SeverityDetail } from '../scan.js';

export type InfraKind = 'terraform' | 'dockerfile' | 'github-actions';

export type InfraVerdict =
  | 'public-ingress'
  | 'iam-wildcard'
  | 'iam-broad-scope'
  | 'secret-in-data'
  | 'possible-secret'
  | 'encryption-disabled'
  | 'public-database'
  | 'public-write-acl'
  | 'public-read-acl'
  | 'public-read-policy'
  | 'unpinned-module'
  | 'unpinned-action'
  | 'root-user'
  | 'curl-pipe'
  | 'mutable-tag'
  | 'script-injection'
  | 'write-all'
  | 'safe';

/** A file's content beside the verdicts its kind's judge reached, so each judgment runs once per file */
export type InfraReading = {
  content: string;
  judged: ReadonlySet<InfraVerdict>;
};

export type InfraRule = SeverityDetail & {
  tag: InfraVerdict;
  test: (reading: InfraReading) => boolean;
};

export type InfraJudge = (content: string) => InfraVerdict[];

export type IamWildcard = 'action' | 'principal' | 'resource';

export type IamMatch = { wildcard: IamWildcard; index: number };

/** Every block of a text by the index of its opening brace */
export type BlockTree = {
  parent: Map<number, number>;
  close: Map<number, number>;
  children: Map<number, number[]>;
  enclosing: Map<number, number>;
};

/** A policy text read once, with what each block reveals remembered as it is first asked */
export type IamDocument = {
  text: string;
  tree: BlockTree;
  headers: Map<number, string>;
  ownTexts: Map<number, string>;
  statements: Map<number, number>;
  resources: Map<number, number>;
  denials: Map<number, boolean>;
};
