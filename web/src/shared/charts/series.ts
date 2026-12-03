export type Values = (number | null)[];

export interface Timeline {
  times: number[];
  columns: Values[];
}

const GAP_TOLERANCE = 1.8;

export function withGaps({ times, columns }: Timeline, stepSeconds: number): Timeline {
  const kept: Timeline = { times: [], columns: columns.map(() => []) };
  times.forEach((time, index) => {
    const previous = times[index - 1];
    if (previous !== undefined && time - previous > stepSeconds * GAP_TOLERANCE) {
      kept.times.push(previous + stepSeconds);
      kept.columns.forEach((column) => column.push(null));
    }
    kept.times.push(time);
    kept.columns.forEach((column, position) => column.push(columns[position]?.[index] ?? null));
  });
  return kept;
}

export function latest(values: Values): number | null {
  return values.findLast((value) => value !== null) ?? null;
}

export function highest(values: Values): number | null {
  return values.reduce((top, value) => (value !== null && (top === null || value > top) ? value : top), null);
}
