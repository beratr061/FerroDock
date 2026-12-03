import { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";

import { ApiError } from "../api/client";
import { LineChart } from "../charts";
import { useTranslation } from "../i18n";
import { cx } from "../lib/cx";
import { errorMessage } from "../lib/errors";
import { formatBytes } from "../lib/formatBytes";
import { InlineAlert } from "../ui";
import { LIVE_STEP_SECONDS, liveUsageQuery, type UsageOwner } from "./api";
import { busiestFirst, containerTimeline, type ContainerStats, type Sample } from "./samples";

function usePercent(): (value: number) => string {
  const { i18n } = useTranslation();
  const format = new Intl.NumberFormat(i18n.language, { style: "percent", maximumFractionDigits: 1 });
  return (value) => format.format(value / 100);
}

function ContainerCharts({ samples, container }: { samples: Sample[]; container: ContainerStats }) {
  const { t, i18n } = useTranslation();
  const percent = usePercent();
  const { times, columns } = useMemo(() => containerTimeline(samples, container.id, LIVE_STEP_SECONDS), [samples, container.id]);
  const [cpu, memory, received, sent] = useMemo(
    () =>
      (["cpu", "memory", "received", "sent"] as const).map((name, index) => ({
        label: t(`usage.${name}`),
        values: columns[index] ?? [],
      })),
    [columns, t],
  );
  const cpuSeries = useMemo(() => (cpu ? [cpu] : []), [cpu]);
  const memorySeries = useMemo(() => (memory ? [memory] : []), [memory]);
  const trafficSeries = useMemo(() => (received && sent ? [received, sent] : []), [received, sent]);
  const bytes = (value: number): string => formatBytes(value, i18n.language);
  const shared = { times, syncKey: `live-${container.id}` };
  return (
    <div className="grid gap-3 lg:grid-cols-3">
      <LineChart {...shared} title={t("usage.cpuOfCore")} series={cpuSeries} formatValue={percent} />
      <LineChart {...shared} title={t("usage.memoryOf", { limit: bytes(container.memory_limit_bytes) })} series={memorySeries} formatValue={bytes} binary />
      <LineChart {...shared} title={t("usage.traffic")} series={trafficSeries} formatValue={(value) => t("usage.perSecond", { size: bytes(value) })} binary />
    </div>
  );
}

interface ContainerListProps {
  containers: ContainerStats[];
  selected: string;
  onSelect: (id: string) => void;
}

function ContainerList({ containers, selected, onSelect }: ContainerListProps) {
  const { t, i18n } = useTranslation();
  const percent = usePercent();
  return (
    <ul aria-label={t("usage.containers")} className="max-h-96 overflow-y-auto rounded-panel border border-border bg-surface">
      {containers.map((container) => (
        <li key={container.id} className="border-b border-border last:border-b-0">
          <button
            type="button"
            aria-pressed={container.id === selected}
            onClick={() => onSelect(container.id)}
            className={cx(
              "grid w-full grid-cols-[minmax(0,1fr)_5rem_6rem] items-center gap-3 px-4 py-2.5 text-left transition-colors duration-150",
              container.id === selected ? "bg-surface-active" : "hover:bg-surface-hover",
            )}
          >
            <span className="truncate font-mono text-[13px] text-text">{container.name}</span>
            <span className="text-right text-[13px] text-muted tabular-nums">{percent(container.cpu_percent)}</span>
            <span className="text-right text-[13px] text-muted tabular-nums">{formatBytes(container.memory_bytes, i18n.language)}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function LiveContainers({ samples }: { samples: Sample[] }) {
  const { t } = useTranslation();
  const [chosen, setChosen] = useState<string | null>(null);
  const containers = busiestFirst(samples.at(-1)?.containers ?? []);
  const selected = containers.find((container) => container.id === chosen) ?? containers[0];
  if (!selected) {
    return <p className="text-muted">{t("usage.nothingRuns")}</p>;
  }
  return (
    <>
      <ContainerCharts key={selected.id} samples={samples} container={selected} />
      {containers.length > 1 ? <ContainerList containers={containers} selected={selected.id} onSelect={setChosen} /> : null}
    </>
  );
}

export function LiveUsage({ owner }: { owner: UsageOwner }) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const usage = useQuery(liveUsageQuery(owner, queryClient));
  if (owner.kind !== "application" && usage.error instanceof ApiError && usage.error.status === 403) {
    return null;
  }

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("usage.live")}</h2>
        <p className="max-w-2xl text-muted">{t("usage.liveDescription")}</p>
      </header>
      {usage.isPending ? <div aria-hidden className="skeleton h-52" /> : null}
      {usage.isError ? <InlineAlert tone="danger">{errorMessage(usage.error, t)}</InlineAlert> : null}
      {usage.data ? <LiveContainers samples={usage.data} /> : null}
    </section>
  );
}
