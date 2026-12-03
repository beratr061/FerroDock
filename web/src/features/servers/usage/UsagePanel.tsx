import { useState } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { InlineAlert, SegmentedControl } from "@/shared/ui";
import { LiveUsage } from "@/shared/usage";

import { monitoringQuery, SPANS, type Span } from "./api";
import { LimitsPanel } from "./LimitsPanel";
import { UsageHistory } from "./UsageHistory";

export function UsagePanel({ server, owner }: { server: string; owner: boolean }) {
  const { t } = useTranslation("servers");
  const [span, setSpan] = useState<Span>("1h");
  const monitoring = useQuery(monitoringQuery(server, span));
  const data = monitoring.data;
  return (
    <>
      <section className="flex flex-col gap-3">
        <header className="flex flex-wrap items-end justify-between gap-3">
          <div className="flex flex-col gap-1">
            <h2 className="text-lg text-text">{t("usage.title")}</h2>
            <p className="max-w-2xl text-muted">{t("usage.description")}</p>
          </div>
          <SegmentedControl
            label={t("usage.span")}
            value={span}
            onChange={setSpan}
            segments={SPANS.map((value) => ({ value, label: t(`usage.spans.${value}`) }))}
          />
        </header>
        {data && !data.settings.enabled ? <InlineAlert tone="info">{t("usage.off")}</InlineAlert> : null}
        {monitoring.isPending ? <div aria-hidden className="skeleton h-96" /> : null}
        {monitoring.isError ? <InlineAlert tone="danger">{errorMessage(monitoring.error, t)}</InlineAlert> : null}
        {data ? <UsageHistory server={server} monitoring={data} /> : null}
      </section>
      <LiveUsage owner={{ kind: "server", id: server }} />
      {owner && data ? <LimitsPanel key={server} server={server} settings={data.settings} /> : null}
    </>
  );
}
