import { useForm, useWatch } from "react-hook-form";

import { useTranslation } from "@/shared/i18n";
import { errorMessage } from "@/shared/lib/errors";
import { Button, InlineAlert, SegmentedControl, TextAreaField, TextField } from "@/shared/ui";

import { useAddSshKey, type SshKey } from "./api";

type Origin = "create" | "import";

interface FormValues {
  origin: Origin;
  name: string;
  privateKey: string;
  passphrase: string;
}

const EMPTY: FormValues = { origin: "create", name: "", privateKey: "", passphrase: "" };

export function SshKeyForm({ onDone }: { onDone: (key: SshKey | null) => void }) {
  const { t } = useTranslation("servers");
  const add = useAddSshKey();
  const form = useForm<FormValues>({ defaultValues: EMPTY });
  const origin = useWatch({ control: form.control, name: "origin" });
  const onSubmit = form.handleSubmit((values) => {
    const imported = values.origin === "import";
    add.mutate(
      {
        name: values.name,
        private_key: imported ? values.privateKey : null,
        passphrase: imported ? values.passphrase || null : null,
      },
      { onSuccess: onDone },
    );
  });

  return (
    <form onSubmit={onSubmit} noValidate className="enter-settle flex flex-col gap-4 border-b border-border p-4">
      {add.isError ? <InlineAlert tone="danger">{errorMessage(add.error, t)}</InlineAlert> : null}
      <SegmentedControl<Origin>
        label={t("keys.origin")}
        value={origin}
        segments={[
          { value: "create", label: t("keys.create") },
          { value: "import", label: t("keys.import") },
        ]}
        onChange={(next) => form.setValue("origin", next)}
      />
      <TextField
        label={t("keys.name")}
        className="md:max-w-sm"
        error={form.formState.errors.name ? t("validation.required", { ns: "auth" }) : undefined}
        {...form.register("name", { required: true, maxLength: 100 })}
      />
      {origin === "import" ? (
        <>
          <TextAreaField label={t("keys.privateKey")} hint={t("keys.privateKeyHint")} rows={6} {...form.register("privateKey", { required: true })} />
          <TextField
            label={t("keys.passphrase")}
            type="password"
            autoComplete="off"
            className="md:max-w-sm"
            {...form.register("passphrase")}
          />
        </>
      ) : null}
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={() => onDone(null)}>
          {t("actions.cancel", { ns: "common" })}
        </Button>
        <Button type="submit" busy={add.isPending}>
          {t("keys.save")}
        </Button>
      </div>
    </form>
  );
}
