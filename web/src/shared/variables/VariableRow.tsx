import { useState } from "react";
import { EyeIcon, LockKeyIcon, TrashIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { SelectField } from "@/shared/ui";

import { SCOPES, type VariableScope } from "./types";
import type { DraftRow } from "./useVariableDraft";

interface VariableRowProps {
  row: DraftRow;
  withScope: boolean;
  reveal: (key: string) => Promise<string>;
  onChange: (change: Partial<DraftRow>) => void;
  onRemove: () => void;
}

const INPUT =
  "h-9 w-full min-w-0 rounded-control border border-border-strong bg-surface px-2.5 font-mono text-[13px] text-text caret-primary placeholder:text-subtle hover:border-subtle focus:border-focus";
const ICON_BUTTON =
  "press grid size-9 shrink-0 place-items-center rounded-control text-muted hover:bg-surface-hover hover:text-text";

export function VariableRow({ row, withScope, reveal, onChange, onRemove }: VariableRowProps) {
  const { t } = useTranslation("variables");
  const [error, setError] = useState<string | null>(null);

  const show = async (): Promise<void> => {
    try {
      onChange({ value: await reveal(row.key) });
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure, t));
    }
  };

  return (
    <li className="grid gap-2 border-b border-border px-3 py-2.5 last:border-b-0 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)_auto] md:items-center">
      <input
        aria-label={t("key")}
        value={row.key}
        placeholder="DATABASE_URL"
        spellCheck={false}
        onChange={(event) => onChange({ key: event.target.value })}
        className={INPUT}
      />
      {row.value === null ? (
        <div className="flex items-center gap-2">
          <span className="truncate font-mono text-[13px] text-subtle">{t("hidden")}</span>
          <button type="button" className="press text-[13px] text-muted underline hover:text-text" onClick={() => void show()}>
            <EyeIcon size={14} aria-hidden className="mr-1 inline" />
            {t("reveal")}
          </button>
          <button type="button" className="press text-[13px] text-muted underline hover:text-text" onClick={() => onChange({ value: "" })}>
            {t("replace")}
          </button>
        </div>
      ) : (
        <input
          aria-label={t("value")}
          type={row.secret ? "password" : "text"}
          value={row.value}
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => onChange({ value: event.target.value })}
          className={INPUT}
        />
      )}
      <div className="flex items-center gap-1">
        {withScope ? (
          <SelectField
            label={t("scope.label")}
            hideLabel
            className="w-32"
            value={row.scope}
            options={SCOPES.map((scope) => ({ value: scope, label: t(`scope.${scope}`) }))}
            onChange={(event) => onChange({ scope: event.target.value as VariableScope })}
          />
        ) : null}
        <button
          type="button"
          aria-pressed={row.secret}
          title={t("secret")}
          onClick={() => onChange({ secret: !row.secret })}
          className={`${ICON_BUTTON} aria-pressed:bg-surface-raised aria-pressed:text-text`}
        >
          <LockKeyIcon size={16} aria-hidden weight={row.secret ? "fill" : "regular"} />
          <span className="sr-only">{t("secret")}</span>
        </button>
        <button type="button" title={t("remove")} onClick={onRemove} className={ICON_BUTTON}>
          <TrashIcon size={16} aria-hidden />
          <span className="sr-only">{t("remove")}</span>
        </button>
      </div>
      {error ? <p className="text-[13px] text-danger md:col-span-3">{error}</p> : null}
    </li>
  );
}
