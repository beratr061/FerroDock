import { useState } from "react";
import { UserPlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { useMembership } from "@/shared/session";
import { Button, InlineAlert } from "@/shared/ui";

import { membersQuery } from "./api";
import { Invitations } from "./Invitations";
import { InviteForm } from "./InviteForm";
import { MemberRow } from "./MemberRow";
import { Organizations } from "./Organizations";

export function TeamPage() {
  const { t } = useTranslation("settings");
  const members = useQuery(membersQuery);
  const role = useMembership()?.role;
  const [inviting, setInviting] = useState(false);
  const manages = role === "admin" || role === "owner";

  return (
    <div className="flex flex-col gap-8">
      <section className="flex flex-col gap-5">
        <header className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex max-w-xl flex-col gap-1">
            <h2 className="text-lg text-text">{t("team.title")}</h2>
            <p className="text-muted">{t("team.description")}</p>
          </div>
          {manages && !inviting ? (
            <Button icon={<UserPlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setInviting(true)}>
              {t("team.invite")}
            </Button>
          ) : null}
        </header>
        {inviting ? <InviteForm onClose={() => setInviting(false)} /> : null}
        {members.isPending ? <div aria-hidden className="skeleton h-14" /> : null}
        {members.isError ? <InlineAlert tone="danger">{errorMessage(members.error, t)}</InlineAlert> : null}
        {members.data ? (
          <ul className="rounded-panel border border-border bg-surface">
            {members.data.map((member) => (
              <MemberRow key={member.user_id} member={member} />
            ))}
          </ul>
        ) : null}
      </section>
      {manages ? <Invitations /> : null}
      <Organizations />
    </div>
  );
}
