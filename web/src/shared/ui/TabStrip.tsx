import { useEffect, useRef } from "react";
import type { Icon } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { cx } from "../lib/cx";

export interface TabItem {
  value: string;
  label: string;
  Icon: Icon;
}

interface TabStripProps {
  label: string;
  tabs: TabItem[];
  active: string;
}

export function TabStrip({ label, tabs, active }: TabStripProps) {
  const strip = useRef<HTMLElement>(null);

  useEffect(() => {
    strip.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active]);

  return (
    <nav ref={strip} aria-label={label} className="-mx-1 overflow-x-auto overflow-y-hidden border-b border-border">
      <div role="tablist" className="flex w-max gap-1 px-1 pb-3">
        {tabs.map(({ value, label: name, Icon: TabIcon }) => (
          <Link
            key={value}
            role="tab"
            aria-selected={value === active}
            to="."
            search={{ tab: value }}
            replace
            className={cx(
              "press flex items-center gap-2 rounded-pill px-3.5 py-1.5 font-medium whitespace-nowrap transition-colors duration-150",
              value === active ? "bg-surface-active text-text" : "text-subtle hover:text-text",
            )}
          >
            <TabIcon size={16} aria-hidden />
            {name}
          </Link>
        ))}
      </div>
    </nav>
  );
}
