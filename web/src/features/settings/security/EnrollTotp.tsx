import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, CopyButton, InlineAlert, TextField } from "@/shared/ui";

import { useBeginTotp, useEnableTotp, type TotpEnrollment } from "./api";
import { QrMatrix } from "./QrMatrix";

function grouped(secret: string): string {
  return secret.replace(/(.{4})/g, "$1 ").trim();
}

function ConfirmCode({ enrollment, onEnabled }: { enrollment: TotpEnrollment; onEnabled: (codes: string[]) => void }) {
  const { t } = useTranslation("settings");
  const enable = useEnableTotp();
  const { register, handleSubmit } = useForm<{ code: string }>();
  const onSubmit = handleSubmit(({ code }) => enable.mutate(code, { onSuccess: (result) => onEnabled(result.codes) }));

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-6">
        <QrMatrix rows={enrollment.qr_rows} label={t("security.qrLabel")} />
        <div className="flex min-w-0 flex-1 basis-64 flex-col gap-2">
          <p className="text-muted">{t("security.scan")}</p>
          <p className="font-mono text-[13px] break-all text-text" translate="no">
            {grouped(enrollment.secret)}
          </p>
          <div>
            <CopyButton value={enrollment.secret} />
          </div>
        </div>
      </div>
      <form onSubmit={onSubmit} noValidate className="flex flex-wrap items-end gap-3">
        <TextField
          label={t("security.code")}
          inputMode="numeric"
          autoComplete="one-time-code"
          className="w-44"
          {...register("code", { required: true })}
        />
        <Button type="submit" busy={enable.isPending}>
          {t("security.confirm")}
        </Button>
      </form>
      {enable.isError ? <InlineAlert tone="danger">{errorMessage(enable.error, t)}</InlineAlert> : null}
    </div>
  );
}

export function EnrollTotp({ onEnabled, onCancel }: { onEnabled: (codes: string[]) => void; onCancel: () => void }) {
  const { t } = useTranslation("settings");
  const begin = useBeginTotp();
  const { register, handleSubmit } = useForm<{ password: string }>();
  const onSubmit = handleSubmit(({ password }) => begin.mutate(password));

  if (begin.data) {
    return <ConfirmCode enrollment={begin.data} onEnabled={onEnabled} />;
  }
  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3">
      {begin.isError ? <InlineAlert tone="danger">{errorMessage(begin.error, t)}</InlineAlert> : null}
      <TextField
        label={t("security.password")}
        type="password"
        autoComplete="current-password"
        autoFocus
        className="max-w-sm"
        {...register("password", { required: true })}
      />
      <div className="flex gap-2">
        <Button type="submit" busy={begin.isPending}>
          {t("security.continue")}
        </Button>
        <Button variant="ghost" onClick={onCancel}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
      </div>
    </form>
  );
}
