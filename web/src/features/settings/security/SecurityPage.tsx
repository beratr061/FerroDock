import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, CopyButton, InlineAlert, StatusBadge, TextField } from "@/shared/ui";

import { twoFactorQuery, useDisableTotp } from "./api";
import { EnrollTotp } from "./EnrollTotp";

function RecoveryCodes({ codes, onDone }: { codes: string[]; onDone: () => void }) {
  const { t } = useTranslation("settings");
  return (
    <div className="flex flex-col gap-3">
      <InlineAlert tone="warning">{t("security.recoveryWarning")}</InlineAlert>
      <ul className="grid grid-cols-2 gap-2 font-mono text-[13px] text-text sm:grid-cols-5" translate="no">
        {codes.map((code) => (
          <li key={code}>{code}</li>
        ))}
      </ul>
      <div className="flex gap-2">
        <CopyButton value={codes.join("\n")} />
        <Button onClick={onDone}>{t("security.saved")}</Button>
      </div>
    </div>
  );
}

function DisableTotp() {
  const { t } = useTranslation("settings");
  const disable = useDisableTotp();
  const { register, handleSubmit } = useForm<{ password: string }>();
  const onSubmit = handleSubmit(({ password }) => disable.mutate(password));
  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-wrap items-end gap-3">
      <TextField
        label={t("security.password")}
        type="password"
        autoComplete="current-password"
        className="w-64"
        {...register("password", { required: true })}
      />
      <Button type="submit" variant="danger" busy={disable.isPending}>
        {t("security.disable")}
      </Button>
      {disable.isError ? <p className="w-full text-[13px] text-danger">{errorMessage(disable.error, t)}</p> : null}
    </form>
  );
}

interface BodyProps {
  enabled: boolean;
  codesLeft: number;
}

function TwoFactorBody({ enabled, codesLeft }: BodyProps) {
  const { t } = useTranslation("settings");
  const [enrolling, setEnrolling] = useState(false);
  const [codes, setCodes] = useState<string[] | null>(null);
  if (codes) {
    return <RecoveryCodes codes={codes} onDone={() => setCodes(null)} />;
  }
  if (enabled) {
    return (
      <>
        <p className="text-muted">{t("security.codesLeft", { count: codesLeft })}</p>
        <DisableTotp />
      </>
    );
  }
  if (enrolling) {
    const onEnabled = (fresh: string[]): void => {
      setEnrolling(false);
      setCodes(fresh);
    };
    return <EnrollTotp onEnabled={onEnabled} onCancel={() => setEnrolling(false)} />;
  }
  return (
    <div>
      <Button onClick={() => setEnrolling(true)}>{t("security.enable")}</Button>
    </div>
  );
}

export function SecurityPage() {
  const { t } = useTranslation("settings");
  const status = useQuery(twoFactorQuery);
  const enabled = status.data?.enabled === true;

  return (
    <section className="flex flex-col gap-4">
      <header className="flex max-w-2xl flex-col gap-1">
        <h2 className="flex items-center gap-2 text-lg text-text">
          {t("security.title")}
          {status.data ? (
            <StatusBadge tone={enabled ? "success" : "neutral"} label={t(enabled ? "security.on" : "security.off")} />
          ) : null}
        </h2>
        <p className="text-muted">{t("security.description")}</p>
      </header>
      {status.isError ? <InlineAlert tone="danger">{errorMessage(status.error, t)}</InlineAlert> : null}
      {status.data ? (
        <div className="flex flex-col gap-3 rounded-panel border border-border bg-surface p-4">
          <TwoFactorBody enabled={enabled} codesLeft={status.data.recovery_codes_left} />
        </div>
      ) : null}
    </section>
  );
}
