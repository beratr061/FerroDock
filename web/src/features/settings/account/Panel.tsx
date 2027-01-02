import type { ReactNode } from "react";

interface PanelProps {
  title: string;
  hint?: string;
  action?: ReactNode;
  children: ReactNode;
}

export function Panel({ title, hint, action, children }: PanelProps) {
  return (
    <section aria-label={title} className="overflow-hidden rounded-panel border border-border bg-surface">
      <header className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3">
        <div className="min-w-0">
          <h3 className="font-medium text-text">{title}</h3>
          {hint ? <p className="text-[13px] text-muted">{hint}</p> : null}
        </div>
        {action}
      </header>
      {children}
    </section>
  );
}
