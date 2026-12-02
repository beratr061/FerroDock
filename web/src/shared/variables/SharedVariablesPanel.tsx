import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { InlineAlert } from "@/shared/ui";

import { revealSharedVariable, sharedVariablesQuery, useSaveSharedVariables, type SharedOwner } from "./api";
import { VariableEditor } from "./VariableEditor";

export function SharedVariablesPanel({ owner }: { owner: SharedOwner }) {
  const { t } = useTranslation("variables");
  const variables = useQuery(sharedVariablesQuery(owner));
  const save = useSaveSharedVariables(owner);

  return (
    <div className="flex flex-col gap-3">
      <p className="max-w-2xl text-muted">{t(`shared.${owner.scope}`, { reference: `\${{${owner.scope}.NAME}}` })}</p>
      {variables.isError ? <InlineAlert tone="danger">{errorMessage(variables.error, t)}</InlineAlert> : null}
      {variables.isPending ? <div aria-hidden className="skeleton h-16" /> : null}
      {variables.data ? (
        <VariableEditor
          saved={variables.data}
          isSaving={save.isPending}
          saveError={save.error}
          onSave={(inputs) => save.mutate(inputs)}
          reveal={(key) => revealSharedVariable(owner, key)}
        />
      ) : null}
    </div>
  );
}
