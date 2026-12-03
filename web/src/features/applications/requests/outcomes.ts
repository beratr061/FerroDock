import type { StatusTone } from "@/shared/ui";

import type { RequestLog } from "./api";

export type Outcome = keyof RequestLog["counts"];

export const OUTCOMES: { key: Outcome; statusClass: number; tone: StatusTone }[] = [
  { key: "successful", statusClass: 2, tone: "success" },
  { key: "redirected", statusClass: 3, tone: "info" },
  { key: "refused", statusClass: 4, tone: "warning" },
  { key: "failed", statusClass: 5, tone: "danger" },
];

export interface Share {
  key: Outcome;
  count: number;
  start: number;
  percent: number;
}

export function shares(counts: RequestLog["counts"]): Share[] {
  const total = OUTCOMES.reduce((sum, { key }) => sum + counts[key], 0);
  let start = 0;
  return OUTCOMES.map(({ key }) => {
    const percent = total === 0 ? 0 : (counts[key] / total) * 100;
    const share = { key, count: counts[key], start, percent };
    start += percent;
    return share;
  });
}

export function statusTone(status: number): StatusTone {
  return OUTCOMES.find(({ statusClass }) => statusClass === Math.floor(status / 100))?.tone ?? "neutral";
}
