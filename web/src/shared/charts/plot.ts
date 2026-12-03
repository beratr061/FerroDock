import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";

import type { Values } from "./series";

export interface PlotSetup {
  times: number[];
  columns: Values[];
  ceiling: number | null;
  binary: boolean;
  syncKey: string;
  language: string;
  formatValue: (value: number) => string;
  onPoint: (index: number | null) => void;
}

const MINUTE_STEPS = [1, 2, 5, 10, 15, 30, 60, 120, 180, 240].map((minutes) => minutes * 60);
const BINARY_STEPS = Array.from({ length: 44 }, (_, power) => 2 ** power);

function token(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function axis(formatTicks: (splits: number[]) => string[]): uPlot.Axis {
  return {
    font: token("--chart-font"),
    stroke: () => token("--text-subtle"),
    grid: { stroke: () => token("--border"), width: 1 },
    ticks: { show: false },
    values: (_, splits) => formatTicks(splits),
  };
}

function widestLabel(plot: uPlot, labels: string[] | null): number {
  const longest = (labels ?? []).reduce((widest, label) => (label.length > widest.length ? label : widest), "");
  plot.ctx.save();
  plot.ctx.font = token("--chart-font");
  const { width } = plot.ctx.measureText(longest);
  plot.ctx.restore();
  return Math.ceil(width) + 16;
}

export function createPlot(host: HTMLElement, setup: PlotSetup): uPlot {
  const clock = new Intl.DateTimeFormat(setup.language, { hour: "2-digit", minute: "2-digit" });
  const { ceiling } = setup;
  const options: uPlot.Options = {
    width: host.clientWidth,
    height: host.clientHeight,
    legend: { show: false },
    cursor: { y: false, drag: { x: false, y: false }, sync: { key: setup.syncKey } },
    scales: {
      y: { range: (_, __, top) => [0, ceiling ?? Math.max(top * 1.1, 1)] },
    },
    axes: [
      { ...axis((splits) => splits.map((split) => clock.format(split * 1000))), incrs: MINUTE_STEPS, size: 30, gap: 10 },
      {
        ...axis((splits) => splits.map(setup.formatValue)),
        size: widestLabel,
        space: 24,
        ...(setup.binary ? { incrs: BINARY_STEPS } : {}),
      },
    ],
    series: [
      {},
      ...setup.columns.map((_, index) => ({
        stroke: () => token(`--chart-${index + 1}`),
        width: Number(token("--chart-line")),
        points: { show: false },
      })),
    ],
    hooks: { setCursor: [(plot) => setup.onPoint(plot.cursor.idx ?? null)] },
  };
  return new uPlot(options, [setup.times, ...setup.columns], host);
}

export type Plot = uPlot;
