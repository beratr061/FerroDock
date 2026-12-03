import { MagnifyingGlassIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert } from "@/shared/ui";

import { useDetectBuild, type BuildSuggestion } from "../api";
import { DETECTING_BUILDERS, type SourceForm } from "../sourceForm";

function useSuggestionLabel() {
  const { t } = useTranslation("applications");
  return (suggestion: BuildSuggestion): string =>
    [
      t(`build.${suggestion.build_kind}`),
      DETECTING_BUILDERS.includes(suggestion.build_kind) ? suggestion.technology : suggestion.build_path,
      suggestion.port == null ? null : t("build.port", { port: suggestion.port }),
    ]
      .filter(Boolean)
      .join(" · ");
}

export function BuildDetection({ form, applicationId }: { form: SourceForm; applicationId: string | undefined }) {
  const { t } = useTranslation("applications");
  const detect = useDetectBuild();
  const label = useSuggestionLabel();

  const apply = (suggestion: BuildSuggestion): void => {
    form.setValue("buildKind", suggestion.build_kind, { shouldDirty: true });
    form.setValue("buildPath", suggestion.build_path, { shouldDirty: true });
  };
  const onDetect = (): void => {
    const { url, branch, buildContext, connectionId } = form.getValues();
    const body = {
      url,
      branch,
      directory: buildContext,
      application_id: applicationId ?? null,
      connection_id: connectionId || null,
    };
    detect.mutate(body, {
      onSuccess: ([best]) => {
        if (best) {
          apply(best);
        }
      },
    });
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Button
          variant="secondary"
          icon={<MagnifyingGlassIcon size={16} aria-hidden />}
          busy={detect.isPending}
          disabled={form.watch("url").trim() === ""}
          onClick={onDetect}
        >
          {t("build.detect")}
        </Button>
        {(detect.data ?? []).map((suggestion) => (
          <Button key={`${suggestion.build_kind}:${suggestion.build_path}`} variant="ghost" onClick={() => apply(suggestion)}>
            {label(suggestion)}
          </Button>
        ))}
      </div>
      {detect.data?.length === 0 ? <p className="text-muted">{t("build.detectEmpty")}</p> : null}
      {detect.isError ? <InlineAlert tone="danger">{errorMessage(detect.error, t)}</InlineAlert> : null}
    </div>
  );
}
