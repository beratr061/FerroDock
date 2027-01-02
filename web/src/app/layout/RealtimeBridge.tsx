import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";

import { onSignal, startRealtime, useRealtimeConnected } from "@/shared/realtime";

const LIVE_KEYS = [["deployments"], ["docker", "containers"], ["application-containers"], ["services"]];

export function RealtimeBridge() {
  const queryClient = useQueryClient();
  const connected = useRealtimeConnected();

  useEffect(() => {
    for (const queryKey of LIVE_KEYS) {
      void queryClient.invalidateQueries({ queryKey });
    }
  }, [connected, queryClient]);

  useEffect(() => {
    const stop = startRealtime();
    const refresh = (...queryKeys: string[][]): void => {
      for (const queryKey of queryKeys) {
        void queryClient.invalidateQueries({ queryKey });
      }
    };
    const unsubscribe = onSignal((signal) => {
      switch (signal.type) {
        case "deployment_status":
          refresh(["deployments", signal.application_id], ["deployments", "recent"], ["services"]);
          break;
        case "containers_changed":
          refresh(["docker", "containers"], ["application-containers"], ["services"]);
          break;
        case "resync":
          refresh(...LIVE_KEYS);
          break;
        case "deployment_log":
          break;
      }
    });
    return () => {
      unsubscribe();
      stop();
    };
  }, [queryClient]);

  return null;
}
