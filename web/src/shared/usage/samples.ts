import type { Schemas } from "../api/client";
import { withGaps, type Timeline, type Values } from "../charts";

export type ContainerStats = Schemas["ContainerStatsDto"];

export interface Sample {
  at: number;
  containers: ContainerStats[];
}

type Counter = "received_bytes" | "sent_bytes";

function perSecond(samples: Sample[], id: string, counter: Counter): Values {
  const find = (sample: Sample | undefined): number | undefined =>
    sample?.containers.find((container) => container.id === id)?.[counter];
  return samples.map((sample, index) => {
    const before = samples[index - 1];
    const [now, earlier] = [find(sample), find(before)];
    if (before === undefined || now === undefined || earlier === undefined || now < earlier || sample.at <= before.at) {
      return null;
    }
    return (now - earlier) / (sample.at - before.at);
  });
}

export function containerTimeline(samples: Sample[], id: string, stepSeconds: number): Timeline {
  const own = samples.map((sample) => sample.containers.find((container) => container.id === id));
  const columns = [
    own.map((container) => container?.cpu_percent ?? null),
    own.map((container) => container?.memory_bytes ?? null),
    perSecond(samples, id, "received_bytes"),
    perSecond(samples, id, "sent_bytes"),
  ];
  return withGaps({ times: samples.map((sample) => sample.at), columns }, stepSeconds);
}

export function busiestFirst(containers: ContainerStats[]): ContainerStats[] {
  return containers.toSorted((a, b) => b.memory_bytes - a.memory_bytes);
}
