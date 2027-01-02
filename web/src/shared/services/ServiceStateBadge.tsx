import { useTranslation } from "@/shared/i18n";
import { StatusBadge } from "@/shared/ui";

import type { ServiceState } from "./api";
import { STATE_TONES } from "./presentation";

export function ServiceStateBadge({ state }: { state: ServiceState }) {
  const { t } = useTranslation();
  return <StatusBadge tone={STATE_TONES[state]} label={t(`services.state.${state}`)} />;
}
