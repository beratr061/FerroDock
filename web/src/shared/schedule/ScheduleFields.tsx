import { useId } from "react";
import { useWatch, type Control, type FieldPath, type FieldValues, type PathValue, type UseFormRegister } from "react-hook-form";

import { useTranslation } from "../i18n";
import { SelectField, TextField } from "../ui";

import { CUSTOM_SCHEDULE, SCHEDULE_PRESETS, type ScheduleValues } from "./schedule";

interface ScheduleFieldsProps<T extends FieldValues & ScheduleValues> {
  control: Control<T>;
  register: UseFormRegister<T>;
}

export function ScheduleFields<T extends FieldValues & ScheduleValues>({ control, register }: ScheduleFieldsProps<T>) {
  const { t } = useTranslation("common");
  const zones = useId();
  const field = (name: keyof ScheduleValues) => name as FieldPath<T>;
  const preset: PathValue<T, FieldPath<T>> = useWatch({ control, name: field("preset") });
  const options = [
    ...Object.entries(SCHEDULE_PRESETS).map(([name, value]) => ({ value, label: t(`schedule.presets.${name}`) })),
    { value: CUSTOM_SCHEDULE, label: t("schedule.presets.custom") },
  ];

  return (
    <div className="grid items-start gap-4 md:grid-cols-3">
      <SelectField label={t("schedule.label")} options={options} {...register(field("preset"))} />
      {preset === CUSTOM_SCHEDULE ? (
        <TextField
          label={t("schedule.cron")}
          hint={t("schedule.cronHint")}
          spellCheck={false}
          {...register(field("schedule"))}
        />
      ) : null}
      <TextField label={t("schedule.timezone")} list={zones} spellCheck={false} {...register(field("timezone"))} />
      <datalist id={zones}>
        {["UTC", ...Intl.supportedValuesOf("timeZone")].map((zone) => (
          <option key={zone} value={zone} />
        ))}
      </datalist>
    </div>
  );
}
