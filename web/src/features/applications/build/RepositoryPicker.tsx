import { useQuery } from "@tanstack/react-query";

import { branchesQuery, repositoriesQuery, repositoryPath, repositoryUrl, type GitConnection } from "@/shared/git";
import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { InlineAlert, SelectField } from "@/shared/ui";

import type { SourceForm } from "../sourceForm";

function withCurrent(values: string[], current: string): string[] {
  return current === "" || values.includes(current) ? values : [current, ...values];
}

function useRepositoryChoice(form: SourceForm, connection: GitConnection) {
  const repositories = useQuery(repositoriesQuery(connection.id));
  const repository = repositoryPath(connection.base_url, form.watch("url"));
  const branches = useQuery(branchesQuery(connection.id, repository));
  const choose = (path: string): void => {
    const chosen = repositories.data?.find((candidate) => candidate.path === path);
    form.setValue("url", path === "" ? "" : repositoryUrl(connection.base_url, path), { shouldDirty: true, shouldValidate: true });
    form.setValue("branch", chosen?.default_branch ?? "", { shouldDirty: true });
  };
  return { repositories, branches, repository, choose };
}

export function RepositoryPicker({ form, connection }: { form: SourceForm; connection: GitConnection }) {
  const { t } = useTranslation("applications");
  const { repositories, branches, repository, choose } = useRepositoryChoice(form, connection);
  const branch = form.watch("branch");
  const paths = withCurrent(repositories.data?.map((candidate) => candidate.path) ?? [], repository);
  const failure = repositories.error ?? branches.error;

  return (
    <>
      <input type="hidden" {...form.register("url", { required: true })} />
      <div className="grid gap-4 md:grid-cols-[2fr_1fr]">
        <SelectField
          label={t("fields.repository")}
          value={repository}
          disabled={repositories.isPending}
          options={[
            { value: "", label: repositories.isPending ? t("git.loading") : t("git.chooseRepository") },
            ...paths.map((path) => ({ value: path, label: path })),
          ]}
          onChange={(event) => choose(event.target.value)}
        />
        <SelectField
          label={t("fields.branch")}
          value={branch}
          disabled={repository === "" || branches.isPending}
          options={withCurrent(branches.data ?? [], branch).map((name) => ({ value: name, label: name }))}
          onChange={(event) => form.setValue("branch", event.target.value, { shouldDirty: true })}
        />
      </div>
      {form.formState.errors.url ? <p className="text-[13px] text-danger">{t("git.repositoryRequired")}</p> : null}
      {repositories.data?.length === 0 ? <InlineAlert tone="info">{t("git.noRepositories")}</InlineAlert> : null}
      {failure ? <InlineAlert tone="danger">{errorMessage(failure, t)}</InlineAlert> : null}
    </>
  );
}
