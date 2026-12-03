import { describe, expect, it } from "vitest";

import { containerTimeline, type ContainerStats, type Sample } from "./samples";

function stats(id: string, received: number): ContainerStats {
  return {
    id,
    name: id,
    cpu_percent: 5,
    memory_bytes: 100,
    memory_limit_bytes: 1000,
    received_bytes: received,
    sent_bytes: 0,
  };
}

describe("live container usage", () => {
  it("turns traffic counters into rates", () => {
    const samples: Sample[] = [
      { at: 0, containers: [stats("web", 100)] },
      { at: 5, containers: [stats("web", 600), stats("db", 1)] },
      { at: 10, containers: [stats("web", 50)] },
    ];
    const [cpu, memory, received, sent] = containerTimeline(samples, "web", 10).columns;
    expect(cpu).toEqual([5, 5, 5]);
    expect(memory).toEqual([100, 100, 100]);
    expect(received).toEqual([null, 100, null]);
    expect(sent).toEqual([null, 0, 0]);
  });

  it("leaves a gap while a container is absent", () => {
    const samples: Sample[] = [
      { at: 0, containers: [stats("web", 1)] },
      { at: 5, containers: [] },
      { at: 10, containers: [stats("web", 9)] },
    ];
    const timeline = containerTimeline(samples, "web", 10);
    expect(timeline.columns[0]).toEqual([5, null, 5]);
    expect(timeline.columns[2]).toEqual([null, null, null]);
  });
});
