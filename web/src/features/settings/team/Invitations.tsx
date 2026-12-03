import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui";

import { invitationsQuery, useWithdrawInvitation, type Invitation } from "./api";

function InvitationRow({ invitation }: { invitation: Invitation }) {
  const { t, i18n } = useTranslation("settings");
  const withdraw = useWithdrawInvitation();
  const expires = new Date(invitation.expires_at);
  const when = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" }).format(expires);
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <p className="truncate text-text">{invitation.email}</p>
        <p className="text-[13px] text-subtle">
          {t(`roles.${invitation.role}`)} · {t(expires < new Date() ? "team.expired" : "team.expires", { when })}
        </p>
      </div>
      <Button variant="ghost" busy={withdraw.isPending} onClick={() => withdraw.mutate(invitation.id)}>
        {t("team.withdraw")}
      </Button>
    </li>
  );
}

export function Invitations() {
  const { t } = useTranslation("settings");
  const invitations = useQuery(invitationsQuery);
  if (!invitations.data?.length) {
    return null;
  }
  return (
    <section className="flex flex-col gap-3">
      <h3 className="text-text">{t("team.pending")}</h3>
      <ul className="rounded-panel border border-border bg-surface">
        {invitations.data.map((invitation) => (
          <InvitationRow key={invitation.id} invitation={invitation} />
        ))}
      </ul>
    </section>
  );
}
