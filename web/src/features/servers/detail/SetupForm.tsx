import { useState, type FormEvent } from "react";
import { useQueryClient } from "@tanstack/react-query";

import type { Schemas } from "@/shared/api/client";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import type { Server } from "@/shared/servers";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import { useSetUpServer } from "../api";

export function SetupForm({ server }: { server: Server }) {
  const { t } = useTranslation("servers");
  const user = useQueryClient().getQueryData<Schemas["MeResponse"]>(["me"]);
  const [email, setEmail] = useState(user?.email ?? "");
  const setUp = useSetUpServer(server.id);
  const onSubmit = (event: FormEvent): void => {
    event.preventDefault();
    setUp.mutate(server.proxy_enabled ? email : "");
  };

  return (
    <form onSubmit={onSubmit} noValidate className="flex flex-col gap-3">
      {setUp.isError ? <InlineAlert tone="danger">{errorMessage(setUp.error, t)}</InlineAlert> : null}
      <p className="max-w-2xl text-muted">{t("setup.explanation")}</p>
      {server.proxy_enabled ? (
        <TextField
          label={t("setup.email")}
          hint={t("setup.emailHint")}
          type="email"
          className="md:max-w-sm"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
        />
      ) : null}
      <Button type="submit" className="w-fit" busy={setUp.isPending}>
        {t("setup.start")}
      </Button>
    </form>
  );
}
