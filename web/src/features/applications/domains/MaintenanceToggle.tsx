import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button } from "@/shared/ui";

import { useSetMaintenance, type Domain } from "./api";

export function MaintenanceToggle({ applicationId, domain }: { applicationId: string; domain: Domain }) {
  const { t } = useTranslation("applications");
  const toggle = useSetMaintenance(applicationId, domain.id);
  return (
    <>
      <Button variant="ghost" busy={toggle.isPending} onClick={() => toggle.mutate(!domain.maintenance)}>
        {domain.maintenance ? t("domains.maintenanceEnd") : t("domains.maintenanceStart")}
      </Button>
      {toggle.isError ? <p className="basis-full text-[13px] text-danger">{errorMessage(toggle.error, t)}</p> : null}
    </>
  );
}
