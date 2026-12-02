import { useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { SegmentedControl } from "@/shared/ui";
import { SharedVariablesPanel } from "@/shared/variables";

import type { Project } from "./api";

const PROJECT = "project";

export function ProjectVariables({ project }: { project: Project }) {
  const { t } = useTranslation("variables");
  const [selected, setSelected] = useState(PROJECT);
  const environment = project.environments.find((candidate) => candidate.id === selected);
  const segments = [
    { value: PROJECT, label: t("shared.wholeProject") },
    ...project.environments.map(({ id, name }) => ({ value: id, label: name })),
  ];

  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("shared.title")}</h2>
      <SegmentedControl label={t("shared.level")} value={environment?.id ?? PROJECT} segments={segments} onChange={setSelected} />
      <SharedVariablesPanel
        key={selected}
        owner={environment ? { scope: "environment", owner_id: environment.id } : { scope: "project", owner_id: project.id }}
      />
    </section>
  );
}
