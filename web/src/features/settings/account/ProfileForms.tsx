import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import type { CurrentUser } from "@/shared/session";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { Panel } from "./Panel";
import { useChangeEmail, useRename } from "./api";

export function NameForm({ user }: { user: CurrentUser }) {
  const { t } = useTranslation("settings");
  const rename = useRename();
  const { register, handleSubmit, formState } = useForm({ values: { name: user.name } });
  const onSubmit = handleSubmit(({ name }) => rename.mutate(name));
  return (
    <Panel title={t("account.profile")}>
      <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3 p-4">
        {rename.isError ? <InlineAlert tone="danger">{errorMessage(rename.error, t)}</InlineAlert> : null}
        <TextField
          label={t("account.name")}
          autoComplete="name"
          className="max-w-sm"
          error={formState.errors.name ? t("validation.required", { ns: "auth" }) : undefined}
          {...register("name", { required: true })}
        />
        <div>
          <Button type="submit" busy={rename.isPending} disabled={!formState.isDirty}>
            {t("account.saveName")}
          </Button>
        </div>
      </form>
    </Panel>
  );
}

export function EmailForm({ user }: { user: CurrentUser }) {
  const { t } = useTranslation("settings");
  const change = useChangeEmail();
  const { register, handleSubmit, formState, reset } = useForm({ defaultValues: { email: "", password: "" } });
  const onSubmit = handleSubmit((values) => change.mutate(values, { onSuccess: () => reset() }));
  const required = t("validation.required", { ns: "auth" });
  return (
    <Panel title={t("account.email")} hint={t("account.emailHint")}>
      <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3 p-4">
        <p className="break-all text-text">{user.email}</p>
        {change.isError ? <InlineAlert tone="danger">{errorMessage(change.error, t)}</InlineAlert> : null}
        <div className="grid gap-3 sm:grid-cols-2">
          <TextField
            label={t("account.newEmail")}
            type="email"
            autoComplete="email"
            error={formState.errors.email ? required : undefined}
            {...register("email", { required: true })}
          />
          <TextField
            label={t("account.currentPassword")}
            type="password"
            autoComplete="current-password"
            error={formState.errors.password ? required : undefined}
            {...register("password", { required: true })}
          />
        </div>
        <div>
          <Button type="submit" busy={change.isPending}>
            {t("account.changeEmail")}
          </Button>
        </div>
      </form>
    </Panel>
  );
}
