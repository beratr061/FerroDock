import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useSecondFactor } from "./api";

interface TotpStepProps {
  challenge: string;
  onSignedIn: () => void;
  onRestart: () => void;
}

export function TotpStep({ challenge, onSignedIn, onRestart }: TotpStepProps) {
  const { t } = useTranslation("auth");
  const second = useSecondFactor();
  const { register, handleSubmit, formState } = useForm<{ code: string }>();
  const onSubmit = handleSubmit(({ code }) => second.mutate({ challenge, code }, { onSuccess: onSignedIn }));

  return (
    <form className="flex flex-col gap-4" onSubmit={onSubmit} noValidate>
      {second.isError ? <InlineAlert tone="danger">{errorMessage(second.error, t)}</InlineAlert> : null}
      <TextField
        label={t("totp.code")}
        hint={t("totp.hint")}
        inputMode="text"
        autoComplete="one-time-code"
        autoFocus
        spellCheck={false}
        error={formState.errors.code ? t("validation.required") : undefined}
        {...register("code", { required: true })}
      />
      <Button type="submit" busy={second.isPending} className="mt-2 w-full">
        {t("totp.submit")}
      </Button>
      <Button variant="ghost" onClick={onRestart} className="w-full">
        {t("totp.restart")}
      </Button>
    </form>
  );
}
