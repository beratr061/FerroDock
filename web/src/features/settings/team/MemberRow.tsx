import { useState } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { meQuery, ROLES, useMembership } from "@/shared/session";
import { Button, InlineAlert, StatusBadge } from "@/shared/ui";

import { projectNamesQuery, useChangeMember, useRemoveMember, type Grant, type Member } from "./api";
import { GrantFields } from "./GrantFields";

function useAccessSummary(projectIds: string[] | null | undefined): string {
  const { t } = useTranslation("settings");
  const projects = useQuery(projectNamesQuery);
  if (!projectIds) {
    return t("team.allProjects");
  }
  const names = projects.data?.filter((project) => projectIds.includes(project.id)).map((project) => project.name);
  return names?.length ? names.join(", ") : t("team.nothing");
}

function MemberEditor({ member, onClose }: { member: Member; onClose: () => void }) {
  const { t } = useTranslation("settings");
  const change = useChangeMember(member.user_id);
  const [grant, setGrant] = useState<Grant>({ role: member.role, project_ids: member.project_ids ?? null });
  return (
    <div className="enter-settle flex flex-col gap-4 sm:col-span-full">
      {change.isError ? <InlineAlert tone="danger">{errorMessage(change.error, t)}</InlineAlert> : null}
      <GrantFields value={grant} onChange={setGrant} />
      <div className="flex gap-2">
        <Button busy={change.isPending} onClick={() => change.mutate(grant, { onSuccess: onClose })}>
          {t("team.save")}
        </Button>
        <Button variant="ghost" onClick={onClose}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
      </div>
    </div>
  );
}

function RemoveMember({ member, self }: { member: Member; self: boolean }) {
  const { t } = useTranslation("settings");
  const remove = useRemoveMember();
  const [asking, setAsking] = useState(false);
  const onRemove = (): void =>
    remove.mutate(member.user_id, { onSuccess: () => (self ? window.location.assign("/projects") : setAsking(false)) });

  return (
    <div className="flex flex-col items-end gap-2">
      <Button variant={asking ? "danger" : "ghost"} busy={remove.isPending} onClick={asking ? onRemove : () => setAsking(true)}>
        {t(asking ? "team.confirmRemove" : self ? "team.leave" : "team.remove")}
      </Button>
      {remove.isError ? <InlineAlert tone="danger">{errorMessage(remove.error, t)}</InlineAlert> : null}
    </div>
  );
}

function useManages(member: Member): boolean {
  const mine = useMembership()?.role;
  return (mine === "admin" || mine === "owner") && ROLES.indexOf(member.role) <= ROLES.indexOf(mine);
}

export function MemberRow({ member }: { member: Member }) {
  const { t } = useTranslation("settings");
  const me = useQuery(meQuery);
  const access = useAccessSummary(member.project_ids);
  const [editing, setEditing] = useState(false);
  const self = me.data?.id === member.user_id;
  const manages = useManages(member);

  return (
    <li className="grid gap-x-6 gap-y-2 border-b border-border px-4 py-3.5 last:border-b-0 sm:grid-cols-[2fr_2fr_auto] sm:items-center">
      <div className="min-w-0">
        <p className="truncate font-medium text-text">{self ? t("team.you", { name: member.name }) : member.name}</p>
        <p className="truncate text-[13px] text-subtle">{member.email}</p>
      </div>
      <div className="flex min-w-0 flex-wrap items-center gap-2 text-muted">
        <span>{t(`roles.${member.role}`)}</span>
        <span className="truncate text-[13px] text-subtle">{access}</span>
        {member.two_factor ? <StatusBadge tone="success" label={t("team.twoFactor")} /> : null}
      </div>
      <div className="flex justify-end gap-2">
        {manages && !editing ? (
          <Button variant="ghost" onClick={() => setEditing(true)}>
            {t("team.edit")}
          </Button>
        ) : null}
        {self || manages ? <RemoveMember member={member} self={self} /> : null}
      </div>
      {editing ? <MemberEditor member={member} onClose={() => setEditing(false)} /> : null}
    </li>
  );
}
