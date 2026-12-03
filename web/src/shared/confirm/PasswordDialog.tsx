import { useEffect, useRef } from "react";
import { useMutation } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { api, unwrapEmpty } from "../api/client";
import { useTranslation } from "../i18n";
import { errorMessage } from "../lib/errors";
import { Button, InlineAlert, TextField } from "../ui";
import { answerPassword } from "./store";

export default function PasswordDialog() {
  const { t } = useTranslation();
  const dialog = useRef<HTMLDialogElement>(null);
  const { register, handleSubmit } = useForm<{ password: string }>();
  const confirm = useMutation({
    mutationFn: (body: { password: string }) => unwrapEmpty(api.POST("/api/v1/auth/confirm", { body })),
    onSuccess: () => answerPassword(true),
  });

  useEffect(() => dialog.current?.showModal(), []);

  return (
    <dialog
      ref={dialog}
      onClose={() => answerPassword(false)}
      className="palette-enter m-auto w-[min(26rem,calc(100vw-2rem))] rounded-panel border border-border-strong bg-surface p-5 text-text shadow-overlay"
      aria-labelledby="confirm-title"
    >
      <form onSubmit={handleSubmit((values) => confirm.mutate(values))} className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 id="confirm-title" className="text-lg text-text">
            {t("confirm.title")}
          </h2>
          <p className="text-muted">{t("confirm.description")}</p>
        </div>
        {confirm.isError ? <InlineAlert tone="danger">{errorMessage(confirm.error, t)}</InlineAlert> : null}
        <TextField
          label={t("confirm.password")}
          type="password"
          autoComplete="current-password"
          autoFocus
          {...register("password", { required: true })}
        />
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={() => dialog.current?.close()}>
            {t("actions.cancel")}
          </Button>
          <Button type="submit" busy={confirm.isPending}>
            {t("confirm.submit")}
          </Button>
        </div>
      </form>
    </dialog>
  );
}
