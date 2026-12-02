import { useState } from "react";
import { FileTextIcon, PlusIcon } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { filesQuery, useDeleteFile, useReadFile, type ApplicationFile } from "./api";
import { FileForm, type FileDraft } from "./FileForm";

interface FileRowProps {
  applicationId: string;
  file: ApplicationFile;
  onOpen: (draft: FileDraft) => void;
}

function FileRow({ applicationId, file, onOpen }: FileRowProps) {
  const { t, i18n } = useTranslation("applications");
  const read = useReadFile(applicationId);
  const remove = useDeleteFile(applicationId);
  const [confirming, setConfirming] = useState(false);
  const failure = read.error ?? remove.error;
  const size = new Intl.NumberFormat(i18n.language).format(file.size_bytes);
  const open = (): void =>
    read.mutate(file.path, { onSuccess: ({ content }) => onOpen({ path: file.path, content }) });

  return (
    <li className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <p className="truncate font-mono text-[13px] text-text">{file.path}</p>
        <p className="text-[12px] text-subtle">{t("files.size", { size })}</p>
        {failure ? <p className="text-[13px] text-danger">{errorMessage(failure, t)}</p> : null}
      </div>
      <div className="flex gap-2">
        <Button variant="ghost" busy={read.isPending} onClick={open}>
          {t("files.edit")}
        </Button>
        {confirming ? (
          <Button variant="danger" busy={remove.isPending} onClick={() => remove.mutate(file.path)}>
            {t("files.confirmRemove")}
          </Button>
        ) : (
          <Button variant="ghost" onClick={() => setConfirming(true)}>
            {t("files.remove")}
          </Button>
        )}
      </div>
    </li>
  );
}

function FileList({ applicationId, onOpen, quiet }: { applicationId: string; onOpen: (draft: FileDraft) => void; quiet: boolean }) {
  const { t } = useTranslation("applications");
  const files = useQuery(filesQuery(applicationId));
  if (files.isError) {
    return <InlineAlert tone="danger">{errorMessage(files.error, t)}</InlineAlert>;
  }
  if (files.data?.length === 0 && !quiet) {
    return <p className="px-4 py-6 text-muted">{t("files.empty")}</p>;
  }
  return (
    <ul>
      {(files.data ?? []).map((file) => (
        <FileRow key={file.path} applicationId={applicationId} file={file} onOpen={onOpen} />
      ))}
    </ul>
  );
}

export function FilesPanel({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const [draft, setDraft] = useState<FileDraft | null>(null);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h2 className="flex items-center gap-2 text-lg text-text">
            <FileTextIcon size={18} aria-hidden />
            {t("files.title")}
          </h2>
          <p className="max-w-2xl text-muted">{t("files.description")}</p>
        </div>
        {draft ? null : (
          <Button
            variant="secondary"
            icon={<PlusIcon size={16} weight="bold" aria-hidden />}
            onClick={() => setDraft({ path: "", content: "" })}
          >
            {t("files.add")}
          </Button>
        )}
      </header>
      <div className="overflow-hidden rounded-panel border border-border bg-surface">
        {draft ? (
          <FileForm
            key={draft.path}
            applicationId={applicationId}
            draft={draft}
            existing={draft.path !== ""}
            onDone={() => setDraft(null)}
          />
        ) : null}
        <FileList applicationId={applicationId} onOpen={setDraft} quiet={draft !== null} />
      </div>
    </section>
  );
}
