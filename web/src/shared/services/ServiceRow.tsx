import type { Icon } from "@phosphor-icons/react";
import { CaretRightIcon, DatabaseIcon, GitBranchIcon, PackageIcon, StackIcon } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { useTranslation } from "@/shared/i18n";

import type { Service } from "./api";
import { serviceDetail } from "./presentation";
import { ServiceStateBadge } from "./ServiceStateBadge";

const SOURCE_ICONS: Record<string, Icon> = { git: GitBranchIcon, image: PackageIcon, compose: StackIcon };

function servicePath(service: Service): string {
  return service.kind === "database" ? `/databases/${service.id}` : `/applications/${service.id}`;
}

function bareAddress(address: string): string {
  return address.replace(/^https?:\/\//, "").replace(/\/$/, "");
}

interface ServiceRowProps {
  service: Service;
  place?: string | undefined;
}

export function ServiceRow({ service, place }: ServiceRowProps) {
  const { t } = useTranslation();
  const RowIcon = service.kind === "database" ? DatabaseIcon : (SOURCE_ICONS[service.source] ?? PackageIcon);
  return (
    <li className="border-b border-border last:border-b-0">
      <Link
        to={servicePath(service)}
        className="group grid grid-cols-[18px_minmax(0,1fr)_auto_16px] items-center gap-x-3 px-4 py-3 hover:bg-surface-hover md:grid-cols-[18px_minmax(0,5fr)_minmax(0,4fr)_9rem_16px]"
      >
        <RowIcon size={18} aria-hidden className="text-muted" />
        <span className="min-w-0">
          <span className="block truncate font-medium text-text">{service.name}</span>
          <span className="block truncate font-mono text-[12px] text-subtle">{serviceDetail(service)}</span>
        </span>
        <span className="hidden min-w-0 md:block">
          <span className="block truncate text-[13px] text-muted">{place ?? (service.address ? bareAddress(service.address) : "")}</span>
          {service.tags.length > 0 && !place ? (
            <span className="block truncate font-mono text-[12px] text-subtle">{service.tags.join(", ")}</span>
          ) : null}
        </span>
        <span className="flex flex-col items-end gap-1 md:items-start">
          <ServiceStateBadge state={service.state} />
          {service.last_deployment_failed && service.state !== "failed" && service.state !== "deploying" ? (
            <span className="text-[12px] text-danger">{t("services.lastFailed")}</span>
          ) : null}
        </span>
        <CaretRightIcon size={16} aria-hidden className="text-subtle group-hover:text-text" />
      </Link>
    </li>
  );
}
