import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";

import { useTranslation } from "../i18n";
import { errorMessage } from "../lib/errors";
import { Button, SelectField, TextField, type SelectOption } from "../ui";
import { projectsQuery, useCloneResource, useMoveResource, type ResourceKind } from "./api";

interface Resource {
  id: string;
  name: string;
  environment_id: string;
}

interface PlacementPanelProps {
  kind: ResourceKind;
  resource: Resource;
}

interface FormProps extends PlacementPanelProps {
  environments: SelectOption[];
}

function CloneForm({ kind, resource, environments }: FormProps) {
  const { t } = useTranslation("projects");
  const navigate = useNavigate();
  const clone = useCloneResource(kind, resource.id);
  const [name, setName] = useState(() => t("placement.copyName", { name: resource.name }));
  const [environmentId, setEnvironmentId] = useState(resource.environment_id);
  const onClone = (): void =>
    clone.mutate(
      { environmentId, name },
      {
        onSuccess: ({ id }) =>
          void (kind === "application"
            ? navigate({ to: "/applications/$applicationId", params: { applicationId: id } })
            : navigate({ to: "/databases/$databaseId", params: { databaseId: id } })),
      },
    );

  return (
    <div className="flex flex-col gap-3 p-4">
      <div className="flex flex-col gap-1">
        <p className="font-medium text-text">{t("placement.cloneTitle")}</p>
        <p className="max-w-2xl text-muted">{t(`placement.cloneHint.${kind}`)}</p>
      </div>
      <div className="grid items-end gap-3 md:grid-cols-[1fr_1fr_auto]">
        <TextField label={t("placement.name")} maxLength={100} value={name} onChange={(event) => setName(event.target.value)} />
        <SelectField
          label={t("placement.environment")}
          options={environments}
          value={environmentId}
          onChange={(event) => setEnvironmentId(event.target.value)}
        />
        <Button variant="secondary" busy={clone.isPending} disabled={name.trim() === ""} onClick={onClone}>
          {t("placement.clone")}
        </Button>
      </div>
      {clone.isError ? <p className="text-[13px] text-danger">{errorMessage(clone.error, t)}</p> : null}
    </div>
  );
}

function MoveForm({ kind, resource, environments }: FormProps) {
  const { t } = useTranslation("projects");
  const move = useMoveResource(kind, resource.id);
  const others = environments.filter((option) => option.value !== resource.environment_id);
  const [chosen, setChosen] = useState("");
  const environmentId = others.some((option) => option.value === chosen) ? chosen : (others[0]?.value ?? "");
  if (others.length === 0) {
    return null;
  }

  return (
    <div className="flex flex-col gap-3 border-t border-border p-4">
      <div className="flex flex-col gap-1">
        <p className="font-medium text-text">{t("placement.moveTitle")}</p>
        <p className="max-w-2xl text-muted">{t(`placement.moveHint.${kind}`)}</p>
      </div>
      <div className="grid items-end gap-3 md:grid-cols-[1fr_auto]">
        <SelectField
          label={t("placement.environment")}
          options={others}
          value={environmentId}
          onChange={(event) => setChosen(event.target.value)}
        />
        <Button variant="secondary" busy={move.isPending} onClick={() => move.mutate(environmentId)}>
          {t("placement.move")}
        </Button>
      </div>
      {move.isSuccess ? <p role="status" className="text-[13px] text-success">{t("placement.moved")}</p> : null}
      {move.isError ? <p className="text-[13px] text-danger">{errorMessage(move.error, t)}</p> : null}
    </div>
  );
}

export function PlacementPanel({ kind, resource }: PlacementPanelProps) {
  const { t } = useTranslation("projects");
  const projects = useQuery(projectsQuery);
  if (!projects.data) {
    return null;
  }
  const environments = projects.data.flatMap((project) =>
    project.environments.map((environment) => ({ value: environment.id, label: `${project.name} / ${environment.name}` })),
  );

  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-lg text-text">{t("placement.title")}</h2>
      <div className="rounded-panel border border-border bg-surface">
        <CloneForm kind={kind} resource={resource} environments={environments} />
        <MoveForm kind={kind} resource={resource} environments={environments} />
      </div>
    </section>
  );
}
