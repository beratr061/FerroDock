import { useState } from "react";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, CopyButton, InlineAlert, TextField } from "@/shared/ui";

import { useInvite, type Grant } from "./api";
import { GrantFields } from "./GrantFields";

function InviteLink({ token, onDone }: { token: string; onDone: () => void }) {
  const { t } = useTranslation("settings");
  const link = `${window.location.origin}/invite#${token}`;
  return (
    <InlineAlert tone="success">
      <div className="flex flex-col gap-3">
        <p className="font-medium">{t("team.linkReady")}</p>
        <p>{t("team.linkNote")}</p>
        <code className="block overflow-x-auto rounded-control border border-border bg-surface px-3 py-2 text-[13px]">
          {link}
        </code>
        <div className="flex gap-2">
          <CopyButton value={link} />
          <Button variant="ghost" onClick={onDone}>
            {t("team.done")}
          </Button>
        </div>
      </div>
    </InlineAlert>
  );
}

export function InviteForm({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation("settings");
  const invite = useInvite();
  const [grant, setGrant] = useState<Grant>({ role: "developer", project_ids: null });
  const { register, handleSubmit, formState } = useForm<{ email: string }>();

  if (invite.data) {
    return <InviteLink token={invite.data.token} onDone={onClose} />;
  }

  return (
    <form
      onSubmit={handleSubmit(({ email }) => invite.mutate({ email, ...grant }))}
      noValidate
      className="enter-settle flex flex-col gap-4 rounded-panel border border-border bg-surface p-4"
    >
      {invite.isError ? <InlineAlert tone="danger">{errorMessage(invite.error, t)}</InlineAlert> : null}
      <TextField
        label={t("team.email")}
        type="email"
        autoComplete="off"
        autoFocus
        error={formState.errors.email ? t("validation.required", { ns: "auth" }) : undefined}
        {...register("email", { required: true })}
      />
      <GrantFields value={grant} onChange={setGrant} />
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={invite.isPending}>
          {t("team.createLink")}
        </Button>
      </div>
    </form>
  );
}
