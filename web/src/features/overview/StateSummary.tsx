import { useTranslation } from "@/shared/i18n";
import { cx } from "@/shared/lib/cx";
import type { StateCounts } from "@/shared/services";

const CELLS: { key: keyof StateCounts; dot: string }[] = [
  { key: "running", dot: "bg-success" },
  { key: "attention", dot: "bg-danger" },
  { key: "deploying", dot: "bg-info" },
  { key: "idle", dot: "bg-subtle" },
];

export function StateSummary({ counts }: { counts: StateCounts }) {
  const { t } = useTranslation("overview");
  return (
    <dl className="grid grid-cols-2 gap-px overflow-hidden rounded-panel border border-border bg-border lg:grid-cols-4">
      {CELLS.map(({ key, dot }) => (
        <div key={key} className="flex flex-col-reverse justify-end gap-1 bg-surface px-4 py-3.5">
          <dt className="flex items-center gap-2 text-[13px] text-muted">
            <span aria-hidden className={cx("size-1.5 rounded-full", counts[key] > 0 ? dot : "bg-border-strong")} />
            {t(`counts.${key}`)}
          </dt>
          <dd className="text-xl text-text tabular-nums">{counts[key]}</dd>
        </div>
      ))}
    </dl>
  );
}
