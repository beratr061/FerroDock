import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { InlineAlert, SelectField, TextField } from "@/shared/ui";

import { templatesQuery, type Template } from "./api";
import { categoriesOf, visibleTemplates } from "./filter";

function TemplateCard({ projectId, environmentId, template }: { projectId: string; environmentId: string; template: Template }) {
  return (
    <li>
      <Link
        to="/projects/$projectId/templates"
        params={{ projectId }}
        search={{ environment: environmentId, template: template.id }}
        className="flex h-full flex-col gap-1.5 rounded-panel border border-border bg-surface p-4 hover:bg-surface-hover"
      >
        <span className="font-medium text-text">{template.name}</span>
        <span className="line-clamp-3 text-[13px] text-muted">{template.slogan}</span>
        {template.category ? <span className="mt-auto pt-1 font-mono text-[12px] text-subtle">{template.category.split(",").join(", ")}</span> : null}
      </Link>
    </li>
  );
}

export function TemplateGallery({ projectId, environmentId }: { projectId: string; environmentId: string }) {
  const { t } = useTranslation("applications");
  const templates = useQuery(templatesQuery);
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("");
  const visible = visibleTemplates(templates.data ?? [], search, category);

  if (templates.isError) {
    return <InlineAlert tone="danger">{errorMessage(templates.error, t)}</InlineAlert>;
  }
  if (templates.isPending) {
    return <div aria-hidden className="skeleton h-64" />;
  }
  return (
    <div className="flex flex-col gap-4">
      <div className="grid gap-3 md:grid-cols-[1fr_16rem]">
        <TextField label={t("templates.search")} type="search" autoFocus value={search} onChange={(event) => setSearch(event.target.value)} />
        <SelectField
          label={t("templates.category")}
          options={[
            { value: "", label: t("templates.allCategories") },
            ...categoriesOf(templates.data).map((value) => ({ value, label: value })),
          ]}
          value={category}
          onChange={(event) => setCategory(event.target.value)}
        />
      </div>
      {visible.length === 0 ? <p className="py-6 text-muted">{t("templates.none")}</p> : null}
      <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {visible.map((template) => (
          <TemplateCard key={template.id} projectId={projectId} environmentId={environmentId} template={template} />
        ))}
      </ul>
      <p className="text-[13px] text-subtle">{t("templates.attribution")}</p>
    </div>
  );
}
