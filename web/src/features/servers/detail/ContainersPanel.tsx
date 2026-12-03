import { useState } from "react";
import { CubeIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { ApiError } from "@/shared/api/client";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { openTerminal } from "@/shared/terminal";
import { Checkbox, EmptyState, InlineAlert } from "@/shared/ui";

import { containersQuery, engineInfoQuery } from "../api";
import { ContainerRow } from "./ContainerRow";

function ListSkeleton() {
  return (
    <div aria-hidden className="flex flex-col gap-2">
      <div className="skeleton h-16" />
      <div className="skeleton h-16" />
      <div className="skeleton h-16" />
    </div>
  );
}

export function ContainersPanel({ server }: { server: string }) {
  const { t } = useTranslation("servers");
  const [includeStopped, setIncludeStopped] = useState(false);
  const engine = useQuery(engineInfoQuery(server));
  const containers = useQuery(containersQuery(server, includeStopped));
  const forbidden = containers.error instanceof ApiError && containers.error.status === 403;

  return (
    <section className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="font-mono text-[12px] text-subtle">
          {engine.data ? t("engine", { version: engine.data.version, os: engine.data.os, arch: engine.data.arch }) : " "}
        </p>
        <Checkbox
          label={t("showStopped")}
          className="text-muted"
          checked={includeStopped}
          onChange={(event) => setIncludeStopped(event.target.checked)}
        />
      </div>
      {containers.isPending ? <ListSkeleton /> : null}
      {forbidden ? <InlineAlert tone="info">{t("adminOnly")}</InlineAlert> : null}
      {containers.isError && !forbidden ? (
        <InlineAlert tone="danger">{errorMessage(containers.error, t)}</InlineAlert>
      ) : null}
      {containers.data?.length === 0 ? (
        <EmptyState icon={<CubeIcon size={22} aria-hidden />} title={t("empty.title")} description={t("empty.description")} />
      ) : null}
      {containers.data && containers.data.length > 0 ? (
        <ul className="rounded-panel border border-border bg-surface">
          {containers.data.map((container) => (
            <ContainerRow
              key={container.id}
              container={container}
              server={server}
              onTerminal={() => openTerminal({ container: container.id, server }, container.name)}
            />
          ))}
        </ul>
      ) : null}
    </section>
  );
}
