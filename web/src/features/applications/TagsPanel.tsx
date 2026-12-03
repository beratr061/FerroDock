import { useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, TextField } from "@/shared/ui";

import { useSetTags, type Application } from "./api";

function split(text: string): string[] {
  return text.split(/[\s,]+/).filter(Boolean);
}

export function TagsPanel({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  const save = useSetTags(application.id);
  const current = application.tags.join(", ");
  const [text, setText] = useState(current);

  return (
    <section className="flex flex-col gap-3">
      <header className="flex flex-col gap-1">
        <h2 className="text-lg text-text">{t("tags.title")}</h2>
        <p className="max-w-2xl text-muted">{t("tags.description")}</p>
      </header>
      <form
        className="flex flex-col gap-3 rounded-panel border border-border bg-surface p-4"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate(split(text), { onSuccess: (tags) => setText(tags.join(", ")) });
        }}
      >
        <div className="grid items-end gap-3 md:grid-cols-[1fr_auto]">
          <TextField
            label={t("tags.label")}
            placeholder="api, nightly"
            spellCheck={false}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          <Button type="submit" variant="secondary" busy={save.isPending} disabled={text === current}>
            {t("save")}
          </Button>
        </div>
        {save.isError ? <p className="text-[13px] text-danger">{errorMessage(save.error, t)}</p> : null}
      </form>
    </section>
  );
}
