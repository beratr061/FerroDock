import { useTranslation } from "@/shared/i18n";
import { Checkbox } from "@/shared/ui";

import { KEY_SCOPES, type KeyScope } from "./api";

export function ScopeField({ value, onChange }: { value: KeyScope[]; onChange: (scopes: KeyScope[]) => void }) {
  const { t } = useTranslation("settings");
  const toggle = (scope: KeyScope): void =>
    onChange(value.includes(scope) ? value.filter((candidate) => candidate !== scope) : [...value, scope]);
  return (
    <fieldset className="flex flex-col gap-2.5">
      <legend className="mb-2 text-[13px] font-medium text-muted">{t("apiKeys.fields.scopes")}</legend>
      {KEY_SCOPES.map((scope) => (
        <Checkbox
          key={scope}
          checked={value.includes(scope)}
          onChange={() => toggle(scope)}
          label={
            <span>
              {t(`apiKeys.scopes.${scope.replace(":", "_")}.name`)}{" "}
              <span className="text-subtle">{t(`apiKeys.scopes.${scope.replace(":", "_")}.hint`)}</span>
            </span>
          }
        />
      ))}
    </fieldset>
  );
}
