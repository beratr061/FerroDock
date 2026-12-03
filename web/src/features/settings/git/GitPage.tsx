import { useState } from "react";
import { PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { gitConnectionsQuery } from "@/shared/git";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SegmentedControl } from "@/shared/ui";

import type { GitHostKind } from "./api";
import { ConnectGithub } from "./ConnectGithub";
import { ConnectionRow } from "./ConnectionRow";
import { ConnectTokenHost } from "./ConnectTokenHost";
import { useGithubReturn } from "./useGithubReturn";

type HostKind = GitHostKind | "github";

function AddConnection({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation("settings");
  const [kind, setKind] = useState<HostKind>("github");
  return (
    <div className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      <SegmentedControl<HostKind>
        label={t("git.host")}
        value={kind}
        segments={[
          { value: "github", label: "GitHub" },
          { value: "gitlab", label: "GitLab" },
          { value: "gitea", label: "Gitea / Forgejo" },
        ]}
        onChange={setKind}
      />
      {kind === "github" ? <ConnectGithub onCancel={onDone} /> : <ConnectTokenHost key={kind} kind={kind} onDone={onDone} />}
    </div>
  );
}

function GithubReturn() {
  const { t } = useTranslation("settings");
  const finish = useGithubReturn();
  if (finish.isError) {
    return <InlineAlert tone="danger">{errorMessage(finish.error, t)}</InlineAlert>;
  }
  if (finish.isPending) {
    return <InlineAlert tone="info">{t("git.finishing")}</InlineAlert>;
  }
  return finish.isSuccess ? <InlineAlert tone="success">{t("git.finished")}</InlineAlert> : null;
}

export function GitPage() {
  const { t } = useTranslation("settings");
  const connections = useQuery(gitConnectionsQuery);
  const [adding, setAdding] = useState(false);
  const empty = connections.data?.length === 0 && !adding;

  return (
    <section className="flex flex-col gap-5">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex max-w-xl flex-col gap-1">
          <h2 className="text-lg text-text">{t("git.title")}</h2>
          <p className="text-muted">{t("git.description")}</p>
        </div>
        {adding ? null : (
          <Button icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={() => setAdding(true)}>
            {t("git.new")}
          </Button>
        )}
      </header>
      <GithubReturn />
      {connections.isError ? <InlineAlert tone="danger">{errorMessage(connections.error, t)}</InlineAlert> : null}
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {adding ? <AddConnection onDone={() => setAdding(false)} /> : null}
        {connections.isPending ? <div aria-hidden className="skeleton m-4 h-10" /> : null}
        {empty ? <p className="px-4 py-6 text-muted">{t("git.empty")}</p> : null}
        <ul>
          {connections.data?.map((connection) => (
            <ConnectionRow key={connection.id} connection={connection} />
          ))}
        </ul>
      </div>
    </section>
  );
}
