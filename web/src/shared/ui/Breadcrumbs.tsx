import { Link } from "@tanstack/react-router";

import { useTranslation } from "../i18n";

export interface Crumb {
  label: string;
  to: string;
  search?: Record<string, string>;
}

export function Breadcrumbs({ crumbs }: { crumbs: Crumb[] }) {
  const { t } = useTranslation();
  return (
    <nav aria-label={t("nav.breadcrumbs")}>
      <ol className="flex flex-wrap items-center gap-x-2 text-[13px] text-subtle">
        {crumbs.map((crumb, index) => (
          <li key={`${crumb.to}-${crumb.label}`} className="flex min-w-0 items-center gap-2">
            {index > 0 ? <span aria-hidden>/</span> : null}
            <Link to={crumb.to} search={crumb.search ?? {}} className="press truncate rounded-control py-0.5 hover:text-text">
              {crumb.label}
            </Link>
          </li>
        ))}
      </ol>
    </nav>
  );
}
