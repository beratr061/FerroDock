import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { InlineAlert } from "@/shared/ui";

import { containersQuery } from "../api";

export function CrashNotice({ applicationId }: { applicationId: string }) {
  const { t } = useTranslation("applications");
  const containers = useQuery(containersQuery(applicationId));
  const crashing = containers.data?.find((container) => container.crash_looping);
  if (!crashing) {
    return null;
  }
  return (
    <InlineAlert tone="danger">
      {t("deployments.crashLoop", { name: crashing.name, count: crashing.restarts })}
    </InlineAlert>
  );
}
