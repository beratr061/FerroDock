import { useTranslation } from "@/shared/i18n";
import { MagnifyingGlassIcon } from "@/shared/icons";

import { setPaletteOpen } from "../palette/store";

const SHORTCUT = /Mac|iPhone|iPad/.test(navigator.userAgent) ? "⌘K" : "Ctrl K";

export function SearchButton() {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      onClick={() => setPaletteOpen(true)}
      title={t("palette.open")}
      className="press mx-2.5 flex h-9 items-center gap-2.5 rounded-control border border-border bg-bg px-2.5 text-subtle hover:border-border-strong hover:text-text"
    >
      <MagnifyingGlassIcon aria-hidden size={18} className="shrink-0" />
      <span className="sr-only flex-1 text-left lg:not-sr-only">{t("palette.open")}</span>
      <kbd aria-hidden className="hidden font-mono text-[11px] lg:inline">
        {SHORTCUT}
      </kbd>
    </button>
  );
}
