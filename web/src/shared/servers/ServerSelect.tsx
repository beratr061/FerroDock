import { forwardRef, type SelectHTMLAttributes } from "react";
import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "../i18n";
import { SelectField } from "../ui";
import { serversQuery } from "./api";

export const ServerSelect = forwardRef<HTMLSelectElement, SelectHTMLAttributes<HTMLSelectElement>>(function ServerSelect(
  props,
  ref,
) {
  const { t } = useTranslation("servers");
  const servers = useQuery(serversQuery);
  const ready = servers.data?.filter((server) => server.status === "ready") ?? [];
  if (ready.length === 0) {
    return null;
  }
  return (
    <SelectField
      ref={ref}
      label={t("runsOn")}
      options={[
        { value: "", label: t("panel.name") },
        ...ready.map((server) => ({ value: server.id, label: server.name })),
      ]}
      {...props}
    />
  );
});
