import { useState } from "react";
import { CaretDownIcon, CaretRightIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";

import type { AuditEntry } from "./api";

function hasDetails(entry: AuditEntry): boolean {
  const metadata = entry.metadata as Record<string, unknown> | null;
  return metadata != null && Object.keys(metadata).length > 0;
}

export function AuditRow({ entry }: { entry: AuditEntry }) {
  const { t, i18n } = useTranslation("settings");
  const [open, setOpen] = useState(false);
  const when = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" }).format(
    new Date(entry.created_at),
  );
  const expandable = hasDetails(entry);

  return (
    <li className="flex flex-col gap-2 border-b border-border px-4 py-3 last:border-b-0">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <button
          type="button"
          disabled={!expandable}
          aria-expanded={expandable ? open : undefined}
          onClick={() => setOpen((value) => !value)}
          className="inline-flex min-w-0 items-center gap-1.5 text-left font-mono text-[13px] text-text disabled:cursor-default"
        >
          {expandable ? (
            open ? <CaretDownIcon size={12} aria-hidden /> : <CaretRightIcon size={12} aria-hidden />
          ) : (
            <span className="w-3" aria-hidden />
          )}
          <span className="truncate">{entry.action}</span>
        </button>
        <time dateTime={entry.created_at} className="font-mono text-[12px] text-subtle tabular-nums">
          {when}
        </time>
      </div>
      <p className="text-[13px] text-muted">
        {entry.actor_email ?? t("audit.system")}
        {entry.ip_address ? <span className="font-mono text-subtle"> · {entry.ip_address}</span> : null}
      </p>
      {open ? (
        <pre className="enter-settle overflow-x-auto rounded-control border border-border bg-bg p-3 font-mono text-[12px] text-muted">
          {JSON.stringify(entry.metadata, null, 2)}
        </pre>
      ) : null}
    </li>
  );
}
