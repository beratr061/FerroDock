import type { Schemas } from "@/shared/api/client";
import type { StatusTone } from "@/shared/ui";

export type RunStatus = Schemas["DeploymentStatusDto"];

export const RUN_TONES: Record<RunStatus, StatusTone> = {
  queued: "info",
  running: "warning",
  succeeded: "success",
  failed: "danger",
  cancelled: "neutral",
};

export function isActive(status: RunStatus): boolean {
  return status === "queued" || status === "running";
}

export function deploymentRevision(deployment: Schemas["DeploymentDto"]): string {
  if (deployment.commit_sha) {
    const commit = deployment.commit_sha.slice(0, 7);
    return deployment.git_tag ? `${deployment.git_tag} · ${commit}` : commit;
  }
  return deployment.image_ref ?? "";
}
