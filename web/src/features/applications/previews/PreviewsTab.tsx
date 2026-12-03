import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";
import { InlineAlert } from "@/shared/ui";

import type { Application } from "../api";
import { isConnected } from "../sourceForm";
import { PreviewList } from "./PreviewList";
import { PreviewSettingsPanel } from "./PreviewSettingsPanel";

export function PreviewsTab({ application }: { application: Application }) {
  const { t } = useTranslation("applications");
  if (!isConnected(application)) {
    return (
      <InlineAlert tone="info">
        {t("previews.connectionRequired")}{" "}
        <Link to="/settings/git" className="underline underline-offset-2">
          {t("previews.connect")}
        </Link>
      </InlineAlert>
    );
  }
  return (
    <>
      <PreviewList applicationId={application.id} />
      <PreviewSettingsPanel application={application} />
    </>
  );
}
