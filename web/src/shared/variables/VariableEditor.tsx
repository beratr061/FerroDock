import { useState } from "react";
import { PlusIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SegmentedControl } from "@/shared/ui";

import type { Variable, VariableInput } from "./types";
import { useVariableDraft } from "./useVariableDraft";
import { VariableRow } from "./VariableRow";

type Mode = "list" | "file";

interface VariableEditorProps {
  saved: Variable[];
  withScope?: boolean;
  isSaving: boolean;
  saveError: Error | null;
  onSave: (variables: VariableInput[]) => void;
  reveal: (key: string) => Promise<string>;
}

export function VariableEditor({ saved, withScope = false, isSaving, saveError, onSave, reveal }: VariableEditorProps) {
  const { t } = useTranslation("variables");
  const draft = useVariableDraft(saved);
  const [mode, setMode] = useState<Mode>("list");
  const [text, setText] = useState("");
  const [invalid, setInvalid] = useState<number[]>([]);

  const switchMode = (next: Mode): void => {
    if (next === "file") {
      setText(draft.asText());
    } else {
      setInvalid(draft.applyText(text));
    }
    setMode(next);
  };

  const submit = (): void => {
    const pending = mode === "file" ? draft.applyText(text) : [];
    setInvalid(pending);
    if (mode === "file") {
      setMode("list");
      return;
    }
    onSave(draft.inputs());
  };

  return (
    <div className="flex flex-col gap-3">
      <SegmentedControl<Mode>
        label={t("mode")}
        value={mode}
        segments={[
          { value: "list", label: t("modeList") },
          { value: "file", label: t("modeFile") },
        ]}
        onChange={switchMode}
      />
      {invalid.length > 0 ? <InlineAlert tone="warning">{t("invalidLines", { lines: invalid.join(", ") })}</InlineAlert> : null}
      {saveError ? <InlineAlert tone="danger">{errorMessage(saveError, t)}</InlineAlert> : null}
      {mode === "file" ? (
        <div className="flex flex-col gap-2">
          <textarea
            aria-label={t("modeFile")}
            value={text}
            onChange={(event) => setText(event.target.value)}
            spellCheck={false}
            rows={12}
            className="rounded-control border border-border-strong bg-surface p-3 font-mono text-[13px] text-text caret-primary hover:border-subtle focus:border-focus"
          />
          {draft.hiddenCount > 0 ? <p className="text-[13px] text-subtle">{t("hiddenKept", { count: draft.hiddenCount })}</p> : null}
        </div>
      ) : (
        <div className="overflow-hidden rounded-panel border border-border bg-surface">
          {draft.rows.length === 0 ? <p className="px-4 py-6 text-muted">{t("empty")}</p> : null}
          <ul>
            {draft.rows.map((row) => (
              <VariableRow
                key={row.id}
                withScope={withScope}
                reveal={reveal}
                row={row}
                onChange={(change) => draft.update(row.id, change)}
                onRemove={() => draft.remove(row.id)}
              />
            ))}
          </ul>
        </div>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2">
        {mode === "list" ? (
          <Button variant="ghost" icon={<PlusIcon size={16} weight="bold" aria-hidden />} onClick={draft.add}>
            {t("add")}
          </Button>
        ) : (
          <span />
        )}
        <Button busy={isSaving} disabled={mode === "list" && !draft.dirty} onClick={submit}>
          {mode === "file" ? t("applyFile") : t("save")}
        </Button>
      </div>
    </div>
  );
}
