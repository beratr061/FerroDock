import { useMemo } from "react";

import { LineChart, withGaps } from "@/shared/charts";
import { useTranslation } from "@/shared/i18n";
import { formatBytes } from "@/shared/lib/formatBytes";

import type { Monitoring } from "./api";

function useHistory({ readings, step_seconds }: Monitoring) {
  const { t } = useTranslation("servers");
  return useMemo(() => {
    const { times, columns } = withGaps(
      {
        times: readings.map((reading) => Date.parse(reading.taken_at) / 1000),
        columns: [
          readings.map((reading) => reading.cpu_percent),
          readings.map((reading) => reading.memory_used),
          readings.map((reading) => reading.disk_used),
          readings.map((reading) => reading.received_per_second ?? null),
          readings.map((reading) => reading.sent_per_second ?? null),
        ],
      },
      step_seconds,
    );
    const [cpu = [], memory = [], disk = [], received = [], sent = []] = columns;
    return {
      times,
      cpu: [{ label: t("usage.cpu"), values: cpu }],
      memory: [{ label: t("usage.memory"), values: memory }],
      disk: [{ label: t("usage.disk"), values: disk }],
      traffic: [
        { label: t("usage.received"), values: received },
        { label: t("usage.sent"), values: sent },
      ],
    };
  }, [readings, step_seconds, t]);
}

export function UsageHistory({ server, monitoring }: { server: string; monitoring: Monitoring }) {
  const { t, i18n } = useTranslation("servers");
  const history = useHistory(monitoring);
  const last = monitoring.readings.at(-1);
  if (!last) {
    return <p className="rounded-panel border border-border bg-surface px-4 py-6 text-muted">{t("usage.empty")}</p>;
  }
  const bytes = (value: number): string => formatBytes(value, i18n.language);
  const percent = new Intl.NumberFormat(i18n.language, { style: "percent", maximumFractionDigits: 1 });
  const shared = { times: history.times, syncKey: `history-${server}` };
  return (
    <div className="grid gap-3 lg:grid-cols-2">
      <LineChart {...shared} title={t("usage.cpu")} series={history.cpu} ceiling={100} formatValue={(value) => percent.format(value / 100)} />
      <LineChart
        key={`memory-${last.memory_total}`}
        {...shared}
        title={t("usage.memoryOf", { total: bytes(last.memory_total) })}
        series={history.memory}
        ceiling={last.memory_total}
        formatValue={bytes}
        binary
      />
      <LineChart
        key={`disk-${last.disk_total}`}
        {...shared}
        title={t("usage.diskOf", { total: bytes(last.disk_total) })}
        series={history.disk}
        ceiling={last.disk_total}
        formatValue={bytes}
        binary
      />
      <LineChart
        {...shared}
        title={t("usage.traffic")}
        series={history.traffic}
        formatValue={(value) => t("usage.perSecond", { size: bytes(value) })}
        binary
      />
    </div>
  );
}
