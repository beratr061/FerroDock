import { CheckCircleIcon } from "../icons";
import { useTranslation } from "../i18n";
import { useToasts } from "./store";

export function ToastHost() {
  const { t } = useTranslation();
  const toasts = useToasts();
  return (
    <div
      role="status"
      aria-live="polite"
      className="pointer-events-none fixed inset-x-4 bottom-20 z-50 flex flex-col items-center gap-2 md:right-6 md:bottom-6 md:left-auto md:items-end"
    >
      {toasts.map((toast) => (
        <p
          key={toast.id}
          className="enter-settle flex items-center gap-2 rounded-control border border-border-strong bg-surface-raised px-3.5 py-2.5 text-text shadow-overlay"
        >
          <CheckCircleIcon size={18} weight="bold" aria-hidden className="text-success" />
          {t(`toast.${toast.message}`)}
        </p>
      ))}
    </div>
  );
}
