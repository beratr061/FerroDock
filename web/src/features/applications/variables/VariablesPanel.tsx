import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { InlineAlert } from "@/shared/ui";
import { VariableEditor } from "@/shared/variables";

import type { Application } from "../api";
import { revealVariable, useSaveVariables, variablesQuery } from "./api";

function buildsImage(application: Application): boolean {
  return application.source.kind === "git" && application.source.build_kind === "dockerfile";
}

export function VariablesPanel({ application, preview = false }: { application: Application; preview?: boolean }) {
  const { t } = useTranslation("variables");
  const variables = useQuery(variablesQuery(application.id, preview));
  const save = useSaveVariables(application.id, preview);
  const withScope = buildsImage(application);

  return (
    <section className="flex flex-col gap-3">
      <div className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{preview ? t("preview.title") : t("title")}</h2>
        <p className="max-w-2xl text-muted">{preview ? t("preview.description") : t("description")}</p>
        {preview ? null : <p className="max-w-2xl text-[13px] text-subtle">{t("references")}</p>}
        {withScope && !preview ? <p className="max-w-2xl text-[13px] text-subtle">{t("scope.hint")}</p> : null}
      </div>
      {variables.isError ? <InlineAlert tone="danger">{errorMessage(variables.error, t)}</InlineAlert> : null}
      {variables.isPending ? <div aria-hidden className="skeleton h-24" /> : null}
      {variables.data ? (
        <VariableEditor
          saved={variables.data}
          withScope={withScope}
          isSaving={save.isPending}
          saveError={save.error}
          onSave={(inputs) => save.mutate(inputs)}
          reveal={(key) => revealVariable(application.id, preview, key)}
        />
      ) : null}
    </section>
  );
}
