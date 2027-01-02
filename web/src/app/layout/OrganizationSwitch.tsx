import { useQuery } from "@tanstack/react-query";

import { useTranslation } from "@/shared/i18n";
import { meQuery, switchOrganization } from "@/shared/session";
import { SelectField } from "@/shared/ui";

export function OrganizationSwitch({ className }: { className: string }) {
  const { t } = useTranslation();
  const me = useQuery(meQuery);
  if (!me.data || me.data.memberships.length < 2) {
    return null;
  }
  return (
    <SelectField
      hideLabel
      label={t("nav.organization")}
      className={className}
      options={me.data.memberships.map((membership) => ({
        value: membership.organization_id,
        label: membership.organization_name,
      }))}
      value={me.data.active_organization_id}
      onChange={(event) => void switchOrganization(event.target.value)}
    />
  );
}
