import { useEffect, useEffectEvent, useRef, useState } from "react";

import { useTranslation } from "../i18n";
import { cx } from "../lib/cx";
import type { Plot } from "./plot";
import { highest, latest, type Values } from "./series";

export interface ChartSeries {
  label: string;
  values: Values;
}

interface LineChartProps {
  title: string;
  times: number[];
  series: ChartSeries[];
  formatValue: (value: number) => string;
  ceiling?: number;
  binary?: boolean;
  syncKey: string;
}

const KEY_COLORS = ["bg-chart-1", "bg-chart-2"];

function usePlot({ times, series, formatValue, ceiling, binary, syncKey }: LineChartProps) {
  const { i18n } = useTranslation();
  const host = useRef<HTMLDivElement>(null);
  const plot = useRef<Plot | null>(null);
  const [point, setPoint] = useState<number | null>(null);
  const columns = series.map((entry) => entry.values);
  const build = useEffectEvent(async (element: HTMLElement, isCurrent: () => boolean) => {
    const { createPlot } = await import("./plot");
    if (isCurrent()) {
      plot.current = createPlot(element, {
        times,
        columns,
        ceiling: ceiling ?? null,
        binary: binary ?? false,
        syncKey,
        language: i18n.language,
        formatValue,
        onPoint: setPoint,
      });
    }
  });
  const showData = useEffectEvent(() => plot.current?.setData([times, ...columns]));

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return undefined;
    }
    let current = true;
    void build(element, () => current);
    const resize = new ResizeObserver(() =>
      plot.current?.setSize({ width: element.clientWidth, height: element.clientHeight }),
    );
    resize.observe(element);
    const theme = new MutationObserver(() => plot.current?.redraw());
    theme.observe(document.documentElement, { attributeFilter: ["data-theme"] });
    return () => {
      current = false;
      resize.disconnect();
      theme.disconnect();
      plot.current?.destroy();
      plot.current = null;
    };
  }, [i18n.language]);

  useEffect(() => {
    showData();
  }, [times, series]);

  return { host, point };
}

export function LineChart(props: LineChartProps) {
  const { title, times, series, formatValue } = props;
  const { t, i18n } = useTranslation();
  const { host, point } = usePlot(props);
  const shown = (value: number | null | undefined): string => (value == null ? "–" : formatValue(value));
  const time = point === null ? undefined : times[point];
  const clock = new Intl.DateTimeFormat(i18n.language, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  const summary = series
    .map((entry) => t("charts.summary", { label: entry.label, now: shown(latest(entry.values)), top: shown(highest(entry.values)) }))
    .join(" ");

  return (
    <figure className="flex min-w-0 flex-col gap-3 rounded-panel border border-border bg-surface p-4">
      <figcaption className="flex flex-col gap-1">
        <span className="flex items-baseline justify-between gap-3 text-[13px] text-muted">
          {title}
          <span className="text-[12px] text-subtle tabular-nums">{time === undefined ? t("charts.now") : clock.format(time * 1000)}</span>
        </span>
        <span className="flex flex-wrap gap-x-5 gap-y-1">
          {series.map((entry, index) => (
            <span key={entry.label} className="flex items-baseline gap-2">
              <span className="text-lg text-text tabular-nums">
                {shown(point === null ? latest(entry.values) : entry.values[point])}
              </span>
              {series.length > 1 ? (
                <span className="flex items-center gap-1.5 text-[12px] text-subtle">
                  <span aria-hidden className={cx("h-0.5 w-3 rounded-full", KEY_COLORS[index])} />
                  {entry.label}
                </span>
              ) : null}
            </span>
          ))}
        </span>
      </figcaption>
      <div ref={host} role="img" aria-label={`${title}. ${summary}`} className="chart h-36 w-full min-w-0 overflow-hidden" />
    </figure>
  );
}
