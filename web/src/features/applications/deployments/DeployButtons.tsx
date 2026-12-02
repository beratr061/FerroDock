import { RocketLaunchIcon } from "@phosphor-icons/react";

import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui";

import type { Application } from "../api";

interface DeployButtonsProps {
  application: Application;
  pending: boolean;
  onDeploy: (rebuild: boolean) => void;
}

export function DeployButtons({ application, pending, onDeploy }: DeployButtonsProps) {
  const { t } = useTranslation("applications");
  const builds = application.source.kind === "git" && application.source.build_kind === "dockerfile";
  return (
    <div className="flex flex-wrap gap-2">
      {builds ? (
        <Button variant="secondary" title={t("deployments.rebuildHint")} disabled={pending} onClick={() => onDeploy(true)}>
          {t("deployments.rebuild")}
        </Button>
      ) : null}
      <Button icon={<RocketLaunchIcon size={16} aria-hidden />} busy={pending} onClick={() => onDeploy(false)}>
        {t("deployments.deploy")}
      </Button>
    </div>
  );
}
