import { forwardRef, useId } from "react";
import type { TextareaHTMLAttributes } from "react";

import { cx } from "../lib/cx";

interface TextAreaFieldProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  label: string;
  hint?: string;
}

export const TextAreaField = forwardRef<HTMLTextAreaElement, TextAreaFieldProps>(function TextAreaField(
  { label, hint, className, ...rest },
  ref,
) {
  const id = useId();
  return (
    <div className={cx("flex flex-col gap-1.5", className)}>
      <label htmlFor={id} className="text-[13px] font-medium text-muted">
        {label}
      </label>
      <textarea
        ref={ref}
        id={id}
        spellCheck={false}
        aria-describedby={hint ? `${id}-hint` : undefined}
        className="rounded-control border border-border-strong bg-surface p-3 font-mono text-base text-text caret-primary placeholder:text-subtle hover:border-subtle focus:border-focus sm:text-[13px]"
        {...rest}
      />
      {hint ? (
        <p id={`${id}-hint`} className="text-[13px] text-subtle">
          {hint}
        </p>
      ) : null}
    </div>
  );
});
