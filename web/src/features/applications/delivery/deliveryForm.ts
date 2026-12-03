import type { DeploySettings } from "./api";

export const MAX_DRAIN_SECONDS = 300;
export const MAX_KEPT_IMAGES = 50;

export type DeployTrigger = NonNullable<DeploySettings["trigger"]>;

export interface DeliveryForm {
  trigger: DeployTrigger;
  tagPattern: string;
  watchPaths: string;
  preDeploy: string;
  postDeploy: string;
  drain: string;
  keptImages: string;
}

export function toForm(settings: DeploySettings): DeliveryForm {
  return {
    trigger: settings.trigger ?? "push",
    tagPattern: settings.tag_pattern ?? "",
    watchPaths: settings.watch_paths.join("\n"),
    preDeploy: settings.pre_deploy_command ?? "",
    postDeploy: settings.post_deploy_command ?? "",
    drain: String(settings.drain_seconds),
    keptImages: String(settings.kept_images),
  };
}

const optional = (text: string): string | null => (text.trim() === "" ? null : text.trim());

export function toRequest(form: DeliveryForm): DeploySettings {
  return {
    trigger: form.trigger,
    tag_pattern: form.trigger === "tag" ? optional(form.tagPattern) : null,
    watch_paths: form.watchPaths
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== ""),
    pre_deploy_command: optional(form.preDeploy),
    post_deploy_command: optional(form.postDeploy),
    drain_seconds: Number(form.drain),
    kept_images: Number(form.keptImages),
  };
}

export function validDrain(value: string): boolean {
  return /^\d{1,3}$/.test(value.trim()) && Number(value) <= MAX_DRAIN_SECONDS;
}

export function validKeptImages(value: string): boolean {
  return /^\d{1,2}$/.test(value.trim()) && Number(value) >= 1 && Number(value) <= MAX_KEPT_IMAGES;
}
