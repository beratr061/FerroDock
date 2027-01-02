import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { relativeTime } from "@/shared/lib/relativeTime";
import { Button, InlineAlert, StatusBadge } from "@/shared/ui";

import { Panel } from "./Panel";
import { sessionsQuery, useEndOtherSessions, useEndSession, type OpenSession } from "./api";
import { readDevice } from "./device";

function SessionRow({ session }: { session: OpenSession }) {
  const { t, i18n } = useTranslation("settings");
  const end = useEndSession();
  const device = readDevice(session.user_agent);
  const used = session.current
    ? t("account.signedIn", { time: relativeTime(session.created_at, i18n.language) })
    : t("account.lastSeen", { time: relativeTime(session.last_seen_at, i18n.language) });
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <p className="text-text">{device ? t("account.device", { ...device }) : t("account.unknownDevice")}</p>
        <p className="text-[13px] break-all text-subtle">
          {session.ip_address ? `${session.ip_address} · ` : null}
          {used}
        </p>
      </div>
      {session.current ? (
        <StatusBadge tone="success" label={t("account.thisDevice")} />
      ) : (
        <Button variant="ghost" busy={end.isPending} onClick={() => end.mutate(session.id)}>
          {t("account.signOut")}
        </Button>
      )}
      {end.isError ? <p className="w-full text-[13px] text-danger">{errorMessage(end.error, t)}</p> : null}
    </li>
  );
}

export function SessionList() {
  const { t } = useTranslation("settings");
  const sessions = useQuery(sessionsQuery);
  const endOthers = useEndOtherSessions();
  const failure = sessions.error ?? endOthers.error;
  const hasOthers = sessions.data?.some((session) => !session.current);
  const action = hasOthers ? (
    <Button variant="secondary" busy={endOthers.isPending} onClick={() => endOthers.mutate()}>
      {t("account.signOutOthers")}
    </Button>
  ) : null;
  return (
    <Panel title={t("account.sessions")} hint={t("account.sessionsHint")} action={action}>
      {failure ? <InlineAlert tone="danger">{errorMessage(failure, t)}</InlineAlert> : null}
      {sessions.isPending ? <div aria-hidden className="skeleton m-4 h-10" /> : null}
      <ul>
        {sessions.data?.map((session) => (
          <SessionRow key={session.id} session={session} />
        ))}
      </ul>
    </Panel>
  );
}
