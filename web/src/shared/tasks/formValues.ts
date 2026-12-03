import { browserTimezone, presetOf, scheduleOf, type ScheduleValues } from "@/shared/schedule/schedule";

import type { ScheduledTask, TaskRequest } from "./api";

export const MAX_TIMEOUT_MINUTES = 1_440;

const DEFAULT_SCHEDULE = "0 4 * * *";

export interface TaskForm extends ScheduleValues {
  name: string;
  command: string;
  service: string;
  timeoutMinutes: string;
  enabled: boolean;
}

export function toForm(task: ScheduledTask | null): TaskForm {
  if (!task) {
    return {
      name: "",
      command: "",
      service: "",
      preset: DEFAULT_SCHEDULE,
      schedule: DEFAULT_SCHEDULE,
      timezone: browserTimezone(),
      timeoutMinutes: "10",
      enabled: true,
    };
  }
  return {
    name: task.name,
    command: task.command,
    service: task.service ?? "",
    preset: presetOf(task.schedule),
    schedule: task.schedule,
    timezone: task.timezone,
    timeoutMinutes: String(task.timeout_seconds / 60),
    enabled: task.enabled,
  };
}

export function toRequest(form: TaskForm): TaskRequest {
  return {
    name: form.name.trim(),
    command: form.command.trim(),
    service: form.service.trim() || null,
    schedule: scheduleOf(form),
    timezone: form.timezone.trim(),
    timeout_seconds: Math.round(Number(form.timeoutMinutes) * 60),
    enabled: form.enabled,
  };
}

export function validTimeout(value: string): boolean {
  const minutes = Number(value);
  return value.trim() !== "" && minutes * 60 >= 1 && minutes <= MAX_TIMEOUT_MINUTES;
}
