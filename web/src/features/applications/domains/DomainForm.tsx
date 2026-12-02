import { useForm } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, TextField } from "@/shared/ui";

import type { Domain, DomainRequest } from "./api";
import { BasicAuthFields } from "./BasicAuthFields";
import { DomainOptionFields } from "./DomainOptionFields";
import { EMPTY_DOMAIN_FORM, toForm, toRequest, type DomainFormValues } from "./formValues";

interface Submission {
  isPending: boolean;
  error: Error | null;
  submit: (body: DomainRequest, keepBasicAuth: boolean, onSuccess: () => void) => void;
}

interface DomainFormProps {
  compose: boolean;
  domain?: Domain;
  defaultPort?: string;
  suggestedHost?: string | null;
  submission: Submission;
  onDone: () => void;
}

const PORT_PATTERN = /^\d{1,5}$/;

export function DomainForm({ compose, domain, defaultPort = EMPTY_DOMAIN_FORM.port, suggestedHost, submission, onDone }: DomainFormProps) {
  const { t } = useTranslation("applications");
  const form = useForm<DomainFormValues>({
    defaultValues: domain ? toForm(domain) : { ...EMPTY_DOMAIN_FORM, port: defaultPort },
  });
  const { register, handleSubmit, formState, control } = form;
  const required = t("validation.required", { ns: "auth" });
  const hasCredential = domain?.basic_auth_user != null;

  const onSubmit = handleSubmit((values) => {
    const keep = hasCredential && values.protect && values.authPassword === "";
    submission.submit(toRequest(values, compose), keep, onDone);
  });

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      {submission.error ? <InlineAlert tone="danger">{errorMessage(submission.error, t)}</InlineAlert> : null}
      <div className="grid gap-4 md:grid-cols-[2fr_1fr_1fr]">
        <TextField
          label={t("domains.host")}
          placeholder="app.example.com"
          autoFocus
          spellCheck={false}
          error={formState.errors.host ? required : undefined}
          {...register("host", { required: true })}
        />
        <TextField
          label={t("domains.port")}
          inputMode="numeric"
          hint={t("domains.portHint")}
          error={formState.errors.port ? t("domains.portInvalid") : undefined}
          {...register("port", { required: true, pattern: PORT_PATTERN, validate: (v) => Number(v) >= 1 && Number(v) <= 65535 })}
        />
        <TextField label={t("domains.path")} placeholder="/" spellCheck={false} {...register("path")} />
      </div>
      {suggestedHost && !domain ? (
        <p className="text-[13px] text-subtle">
          {t("domains.suggestion")}{" "}
          <button
            type="button"
            className="font-mono text-text underline-offset-2 hover:underline"
            onClick={() => form.setValue("host", suggestedHost, { shouldValidate: true })}
          >
            {suggestedHost}
          </button>
        </p>
      ) : null}
      {compose ? (
        <TextField
          label={t("domains.service")}
          placeholder="web"
          hint={t("domains.serviceHint")}
          spellCheck={false}
          error={formState.errors.service ? required : undefined}
          {...register("service", { required: true })}
        />
      ) : null}
      <BasicAuthFields control={control} register={register} errors={formState.errors} passwordOptional={hasCredential} />
      <DomainOptionFields control={control} register={register} editing={domain != null} />
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onDone}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={submission.isPending}>
          {domain ? t("domains.save") : t("domains.add")}
        </Button>
      </div>
    </form>
  );
}
