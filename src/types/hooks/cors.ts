export type CorsVerdict = 'wildcard' | 'null' | 'safe';

export type HostReading = { host: string; bounded: boolean };

export type OriginReading = { source: string; hosts: readonly HostReading[] };

export type OriginFlaw = {
  reason: string;
  isIn: (reading: OriginReading) => boolean;
};
