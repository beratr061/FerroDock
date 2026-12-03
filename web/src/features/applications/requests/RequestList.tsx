import { useTranslation } from "@/shared/i18n";
import { formatBytes } from "@/shared/lib/formatBytes";
import { StatusBadge } from "@/shared/ui";

import type { LoggedRequest } from "./api";
import { statusTone } from "./outcomes";

function RequestRow({ request }: { request: LoggedRequest }) {
  const { t, i18n } = useTranslation("applications");
  const time = new Intl.DateTimeFormat(i18n.language, { dateStyle: "short", timeStyle: "medium" });
  const number = new Intl.NumberFormat(i18n.language);
  return (
    <li className="flex flex-col gap-1 border-b border-border px-4 py-2.5 last:border-b-0">
      <div className="flex items-center gap-3">
        <StatusBadge tone={statusTone(request.status)} label={String(request.status)} />
        <span className="min-w-0 flex-1 truncate font-mono text-[13px] text-text" title={`${request.host}${request.path}`}>
          <span className="text-subtle">{request.method}</span> {request.path}
        </span>
        <span className="text-[13px] whitespace-nowrap text-muted tabular-nums">
          {t("requests.milliseconds", { value: number.format(request.duration_ms) })}
        </span>
      </div>
      <p className="flex flex-wrap gap-x-4 text-[12px] text-subtle tabular-nums">
        <time dateTime={request.at}>{time.format(new Date(request.at))}</time>
        <span className="truncate">{request.host}</span>
        <span>{request.client}</span>
        <span>{formatBytes(request.size_bytes, i18n.language)}</span>
      </p>
    </li>
  );
}

export function RequestList({ requests }: { requests: LoggedRequest[] }) {
  return (
    <ul className="max-h-[40rem] overflow-y-auto rounded-panel border border-border bg-surface">
      {requests.map((request, index) => (
        <RequestRow key={`${request.at}-${index}`} request={request} />
      ))}
    </ul>
  );
}
