import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SegmentedControl, TextField } from "@/shared/ui";

import { requestsQuery, useSwitchRequestLog, type RequestLog } from "./api";
import { OUTCOMES } from "./outcomes";
import { RequestList } from "./RequestList";
import { RequestSummary } from "./RequestSummary";

const TYPING_PAUSE_MS = 300;

function useSettled(value: string): string {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), TYPING_PAUSE_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return settled;
}

interface FiltersProps {
  outcome: string;
  text: string;
  onOutcome: (outcome: string) => void;
  onText: (text: string) => void;
}

function Filters({ outcome, text, onOutcome, onText }: FiltersProps) {
  const { t } = useTranslation("applications");
  return (
    <div className="flex flex-wrap items-end gap-3">
      <SegmentedControl
        label={t("requests.outcome")}
        value={outcome}
        onChange={onOutcome}
        segments={[
          { value: "all", label: t("requests.all") },
          ...OUTCOMES.map(({ key }) => ({ value: key, label: t(`requests.outcomes.${key}`) })),
        ]}
      />
      <TextField
        label={t("requests.search")}
        type="search"
        className="min-w-56 flex-1"
        placeholder={t("requests.searchHint")}
        value={text}
        onChange={(event) => onText(event.target.value)}
      />
    </div>
  );
}

function Entries({ log, filtered }: { log: RequestLog; filtered: boolean }) {
  const { t } = useTranslation("applications");
  if (log.entries.length > 0) {
    return <RequestList requests={log.entries} />;
  }
  return (
    <p className="rounded-panel border border-border bg-surface px-4 py-6 text-muted">
      {t(filtered ? "requests.noMatch" : "requests.empty")}
    </p>
  );
}

export function RequestsPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const [outcome, setOutcome] = useState("all");
  const [text, setText] = useState("");
  const search = useSettled(text.trim());
  const statusClass = OUTCOMES.find(({ key }) => key === outcome)?.statusClass ?? null;
  const requests = useQuery(requestsQuery(applicationId, { statusClass, text: search }));
  const toggle = useSwitchRequestLog(applicationId);
  const log = requests.data;
  const error = toggle.error ?? requests.error;

  return (
    <section className="flex flex-col gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h2 className="text-lg text-text">{t("requests.title")}</h2>
          <p className="max-w-2xl text-muted">{t("requests.description")}</p>
        </div>
        {log ? (
          <Button variant={log.enabled ? "secondary" : "primary"} busy={toggle.isPending} onClick={() => toggle.mutate(!log.enabled)}>
            {t(log.enabled ? "requests.turnOff" : "requests.turnOn")}
          </Button>
        ) : null}
      </header>
      {error ? <InlineAlert tone="danger">{errorMessage(error, t)}</InlineAlert> : null}
      {requests.isPending ? <div aria-hidden className="skeleton h-64" /> : null}
      {log?.enabled ? (
        <>
          <RequestSummary log={log} />
          <Filters outcome={outcome} text={text} onOutcome={setOutcome} onText={setText} />
          <Entries log={log} filtered={statusClass !== null || search !== ""} />
        </>
      ) : null}
    </section>
  );
}
