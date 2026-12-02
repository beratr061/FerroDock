import type { DeploySettings } from "./api";

export const MAX_DRAIN_SECONDS = 300;

export interface DeliveryForm {
  watchPaths: string;
  preDeploy: string;
  postDeploy: string;
  drain: string;
}

export function toForm(settings: DeploySettings): DeliveryForm {
  return {
    watchPaths: settings.watch_paths.join("\n"),
    preDeploy: settings.pre_deploy_command ?? "",
    postDeploy: settings.post_deploy_command ?? "",
    drain: String(settings.drain_seconds),
  };
}

const optional = (text: string): string | null => (text.trim() === "" ? null : text.trim());

export function toRequest(form: DeliveryForm): DeploySettings {
  return {
    watch_paths: form.watchPaths
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== ""),
    pre_deploy_command: optional(form.preDeploy),
    post_deploy_command: optional(form.postDeploy),
    drain_seconds: Number(form.drain),
  };
}

export function validDrain(value: string): boolean {
  return /^\d{1,3}$/.test(value.trim()) && Number(value) <= MAX_DRAIN_SECONDS;
}
