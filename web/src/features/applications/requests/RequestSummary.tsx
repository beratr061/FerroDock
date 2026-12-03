import { useTranslation } from "@/shared/i18n";
import { cx } from "@/shared/lib/cx";

import type { RequestLog } from "./api";
import { shares, type Outcome } from "./outcomes";

const FILLS: Record<Outcome, string> = {
  successful: "fill-success",
  redirected: "fill-info",
  refused: "fill-warning",
  failed: "fill-danger",
};

const DOTS: Record<Outcome, string> = {
  successful: "bg-success",
  redirected: "bg-info",
  refused: "bg-warning",
  failed: "bg-danger",
};

function Duration({ label, value }: { label: string; value: number | null | undefined }) {
  const { t, i18n } = useTranslation("applications");
  return (
    <div className="flex flex-col">
      <dt className="text-[12px] text-subtle">{label}</dt>
      <dd className="text-text tabular-nums">
        {value == null ? "–" : t("requests.milliseconds", { value: new Intl.NumberFormat(i18n.language).format(value) })}
      </dd>
    </div>
  );
}

export function RequestSummary({ log }: { log: RequestLog }) {
  const { t, i18n } = useTranslation("applications");
  const number = new Intl.NumberFormat(i18n.language);
  const parts = shares(log.counts);
  return (
    <div className="flex flex-col gap-4 rounded-panel border border-border bg-surface p-4">
      <svg aria-hidden className="h-2.5 w-full overflow-hidden rounded-pill bg-surface-raised">
        {parts
          .filter((part) => part.count > 0)
          .map((part) => (
            <rect
              key={part.key}
              x={`${part.start}%`}
              width={`${part.percent}%`}
              height="100%"
              className={cx("stroke-surface stroke-2", FILLS[part.key])}
            />
          ))}
      </svg>
      <dl className="flex flex-wrap gap-x-8 gap-y-3">
        {parts.map((part) => (
          <div key={part.key} className="flex flex-col">
            <dt className="flex items-center gap-1.5 text-[12px] text-subtle">
              <span aria-hidden className={cx("size-1.5 rounded-full", DOTS[part.key])} />
              {t(`requests.outcomes.${part.key}`)}
            </dt>
            <dd className="text-text tabular-nums">{number.format(part.count)}</dd>
          </div>
        ))}
        <Duration label={t("requests.typical")} value={log.typical_ms} />
        <Duration label={t("requests.slow")} value={log.slow_ms} />
      </dl>
    </div>
  );
}
