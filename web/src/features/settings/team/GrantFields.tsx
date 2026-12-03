import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { rolesUpTo, useMembership, type Role } from "@/shared/session";
import { Checkbox, SelectField } from "@/shared/ui";

import { projectNamesQuery, type Grant } from "./api";

interface GrantFieldsProps {
  value: Grant;
  onChange: (value: Grant) => void;
}

function toggled(ids: string[], id: string): string[] {
  return ids.includes(id) ? ids.filter((candidate) => candidate !== id) : [...ids, id];
}

function ProjectChoice({ chosen, onChange }: { chosen: string[]; onChange: (ids: string[]) => void }) {
  const projects = useQuery(projectNamesQuery);
  const { t } = useTranslation("settings");
  if (projects.data?.length === 0) {
    return <p className="text-subtle">{t("team.noProjects")}</p>;
  }
  return (
    <div className="flex flex-wrap gap-x-5 gap-y-2">
      {projects.data?.map((project) => (
        <Checkbox
          key={project.id}
          label={project.name}
          checked={chosen.includes(project.id)}
          onChange={() => onChange(toggled(chosen, project.id))}
        />
      ))}
    </div>
  );
}

export function GrantFields({ value, onChange }: GrantFieldsProps) {
  const { t } = useTranslation("settings");
  const membership = useMembership();
  const roles = rolesUpTo(membership?.role ?? "viewer");
  const limitable = value.role === "viewer" || value.role === "developer";
  const limited = value.project_ids !== null && value.project_ids !== undefined;

  return (
    <div className="flex flex-col gap-3">
      <div className="grid gap-4 sm:grid-cols-2">
        <SelectField
          label={t("team.role")}
          options={roles.map((role) => ({ value: role, label: t(`roles.${role}`) }))}
          value={value.role}
          onChange={(event) => onChange({ role: event.target.value as Role, project_ids: null })}
        />
        {limitable ? (
          <SelectField
            label={t("team.access")}
            options={[
              { value: "all", label: t("team.allProjects") },
              { value: "some", label: t("team.someProjects") },
            ]}
            value={limited ? "some" : "all"}
            onChange={(event) => onChange({ ...value, project_ids: event.target.value === "some" ? [] : null })}
          />
        ) : null}
      </div>
      <p className="text-[13px] text-subtle">{t(`team.roleHints.${value.role}`)}</p>
      {limitable && limited ? (
        <ProjectChoice
          chosen={value.project_ids ?? []}
          onChange={(project_ids) => onChange({ ...value, project_ids })}
        />
      ) : null}
    </div>
  );
}
