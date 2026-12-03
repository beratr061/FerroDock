import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { meQuery, switchOrganization, useMembership, type Membership } from "@/shared/session";
import { Button, InlineAlert, StatusBadge, TextField } from "@/shared/ui";

import { useCreateOrganization, useDeleteOrganization, useRenameOrganization } from "./api";

type NameMutation = ReturnType<typeof useCreateOrganization> | ReturnType<typeof useRenameOrganization>;

function NameForm({ mutation, initial, label, submit }: {
  mutation: NameMutation;
  initial: string;
  label: string;
  submit: string;
}) {
  const { t } = useTranslation("settings");
  const { register, handleSubmit } = useForm({ defaultValues: { name: initial } });
  return (
    <form onSubmit={handleSubmit(({ name }) => mutation.mutate(name))} className="flex flex-col gap-3">
      {mutation.isError ? <InlineAlert tone="danger">{errorMessage(mutation.error, t)}</InlineAlert> : null}
      <div className="flex flex-wrap items-end gap-3">
        <TextField label={label} className="w-full sm:w-72" {...register("name", { required: true, maxLength: 100 })} />
        <Button type="submit" variant="secondary" busy={mutation.isPending}>
          {submit}
        </Button>
      </div>
    </form>
  );
}

function OrganizationRow({ membership, active }: { membership: Membership; active: boolean }) {
  const { t } = useTranslation("settings");
  return (
    <li className="flex items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <p className="truncate text-text">{membership.organization_name}</p>
        <p className="text-[13px] text-subtle">{t(`roles.${membership.role}`)}</p>
      </div>
      {active ? (
        <StatusBadge tone="success" label={t("team.active")} />
      ) : (
        <Button variant="ghost" onClick={() => void switchOrganization(membership.organization_id)}>
          {t("team.switch")}
        </Button>
      )}
    </li>
  );
}

function DeleteOrganization() {
  const { t } = useTranslation("settings");
  const remove = useDeleteOrganization();
  const [asking, setAsking] = useState(false);
  return (
    <div className="flex flex-col items-start gap-2">
      {remove.isError ? <InlineAlert tone="danger">{errorMessage(remove.error, t)}</InlineAlert> : null}
      <Button variant="danger" busy={remove.isPending} onClick={() => (asking ? remove.mutate() : setAsking(true))}>
        {t(asking ? "team.confirmDeleteOrganization" : "team.deleteOrganization")}
      </Button>
    </div>
  );
}

export function Organizations() {
  const { t } = useTranslation("settings");
  const me = useQuery(meQuery);
  const current = useMembership();
  const create = useCreateOrganization();
  const rename = useRenameOrganization();
  const owner = current?.role === "owner";

  return (
    <section className="flex flex-col gap-4">
      <div className="flex max-w-xl flex-col gap-1">
        <h3 className="text-text">{t("team.organizations")}</h3>
        <p className="text-muted">{t("team.organizationsNote")}</p>
      </div>
      <ul className="rounded-panel border border-border bg-surface">
        {me.data?.memberships.map((membership) => (
          <OrganizationRow
            key={membership.organization_id}
            membership={membership}
            active={membership.organization_id === current?.organization_id}
          />
        ))}
      </ul>
      {owner ? (
        <NameForm mutation={rename} initial={current.organization_name} label={t("team.organizationName")} submit={t("team.rename")} />
      ) : null}
      {owner && current.owns_panel ? (
        <NameForm mutation={create} initial="" label={t("team.newOrganization")} submit={t("team.create")} />
      ) : null}
      {owner && !current.owns_panel ? <DeleteOrganization /> : null}
    </section>
  );
}
