import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { Panel } from "./Panel";
import { useChangePassword } from "./api";

const EMPTY = { current: "", fresh: "", repeated: "" };

export function PasswordForm({ email }: { email: string }) {
  const { t } = useTranslation("settings");
  const change = useChangePassword();
  const { register, handleSubmit, formState, reset } = useForm({ defaultValues: EMPTY });
  const required = t("validation.required", { ns: "auth" });
  const onSubmit = handleSubmit(({ current, fresh }) =>
    change.mutate({ current_password: current, new_password: fresh }, { onSuccess: () => reset() }),
  );
  return (
    <Panel title={t("account.password")} hint={t("account.passwordHint")}>
      <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3 p-4">
        <input type="text" name="username" autoComplete="username" value={email} readOnly hidden />
        {change.isError ? <InlineAlert tone="danger">{errorMessage(change.error, t)}</InlineAlert> : null}
        <div className="grid gap-3 sm:grid-cols-3">
          <TextField
            label={t("account.currentPassword")}
            type="password"
            autoComplete="current-password"
            error={formState.errors.current ? required : undefined}
            {...register("current", { required: true })}
          />
          <TextField
            label={t("account.newPassword")}
            type="password"
            autoComplete="new-password"
            error={formState.errors.fresh ? required : undefined}
            {...register("fresh", { required: true })}
          />
          <TextField
            label={t("account.repeatPassword")}
            type="password"
            autoComplete="new-password"
            error={formState.errors.repeated ? t("account.mismatch") : undefined}
            {...register("repeated", { validate: (value, form) => value === form.fresh })}
          />
        </div>
        <div>
          <Button type="submit" busy={change.isPending}>
            {t("account.changePassword")}
          </Button>
        </div>
      </form>
    </Panel>
  );
}
