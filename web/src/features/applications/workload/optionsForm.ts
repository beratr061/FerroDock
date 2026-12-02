import type { WorkloadSettings } from "./api";

type ContainerOptions = NonNullable<WorkloadSettings["options"]>;

export interface OptionsForm {
  runInit: boolean;
  gpus: boolean;
  shmSize: string;
  nofile: string;
  extraHosts: string;
  capAdd: string;
  capDrop: string;
}

export const optionsRange = { shmSize: [1, 65_536], nofile: [64, 1_048_576] } as const;

const list = (text: string): string[] => text.split(/[\s,]+/).filter((item) => item !== "");
const number = (text: string): number | null => (text.trim() === "" ? null : Math.round(Number(text)));

export function optionsToForm(options: Partial<ContainerOptions> = {}): OptionsForm {
  return {
    runInit: options.run_init ?? true,
    gpus: options.gpus ?? false,
    shmSize: String(options.shm_size_mb ?? ""),
    nofile: String(options.nofile_limit ?? ""),
    extraHosts: (options.extra_hosts ?? []).join("\n"),
    capAdd: (options.cap_add ?? []).join(", "),
    capDrop: (options.cap_drop ?? []).join(", "),
  };
}

export function optionsToRequest(form: OptionsForm): ContainerOptions {
  return {
    run_init: form.runInit,
    gpus: form.gpus,
    shm_size_mb: number(form.shmSize),
    nofile_limit: number(form.nofile),
    extra_hosts: list(form.extraHosts),
    cap_add: list(form.capAdd),
    cap_drop: list(form.capDrop),
  };
}
