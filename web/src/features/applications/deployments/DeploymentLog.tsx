import { isRealtimeConnected, waitForSignal } from "@/shared/realtime";

import { OutputViewport } from "@/shared/output/OutputViewport";
import { useOutput, type OutputSource } from "@/shared/output/useOutput";
import { fetchDeploymentLog } from "./api";

const FOLLOW_INTERVAL_MS = 1_200;
const REALTIME_SAFETY_MS = 10_000;

function deploymentOutput(id: string): OutputSource {
  return {
    read: (offset) => fetchDeploymentLog(id, offset),
    waitForMore: (signal) => {
      const timeout = isRealtimeConnected() ? REALTIME_SAFETY_MS : FOLLOW_INTERVAL_MS;
      return waitForSignal((event) => event.type === "deployment_log" && event.deployment_id === id, timeout, signal);
    },
  };
}

export function DeploymentLog({ deploymentId }: { deploymentId: string }) {
  return <OutputViewport output={useOutput(deploymentId, deploymentOutput)} />;
}
