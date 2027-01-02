import { forwardRef, type SelectHTMLAttributes } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "../i18n";
import { useMembership } from "../session";
import { SelectField } from "../ui";
import { serversQuery } from "./api";

interface ServerSelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  label?: string;
}

export const ServerSelect = forwardRef<HTMLSelectElement, ServerSelectProps>(function ServerSelect({ label, ...props }, ref) {
  const { t } = useTranslation("servers");
  const servers = useQuery(serversQuery);
  const ownsPanel = useMembership()?.owns_panel !== false;
  const ready = servers.data?.filter((server) => server.status === "ready") ?? [];
  if (ready.length === 0) {
    return null;
  }
  return (
    <SelectField
      ref={ref}
      label={label ?? t("runsOn")}
      options={[
        { value: "", label: ownsPanel ? t("panel.name") : t("choose") },
        ...ready.map((server) => ({ value: server.id, label: server.name })),
      ]}
      {...props}
    />
  );
});
