import { describe, expect, it } from "vitest";

import { highest, latest, withGaps } from "./series";

describe("chart series", () => {
  it("breaks the line where measurements are missing", () => {
    const timeline = withGaps({ times: [0, 60, 121, 600], columns: [[1, 2, 3, 4], [5, null, 7, 8]] }, 60);
    expect(timeline.times).toEqual([0, 60, 121, 181, 600]);
    expect(timeline.columns).toEqual([
      [1, 2, 3, null, 4],
      [5, null, 7, null, 8],
    ]);
  });

  it("finds the latest and the highest value", () => {
    expect([latest([1, 4, null]), highest([1, 4, 2, null])]).toEqual([4, 4]);
    expect([latest([null]), highest([])]).toEqual([null, null]);
  });
});
