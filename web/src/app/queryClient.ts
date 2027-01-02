import { MutationCache, QueryClient } from "@tanstack/react-query";

import { showToast, type ToastMessage } from "@/shared/toast";

declare module "@tanstack/react-query" {
  interface Register {
    mutationMeta: { toast?: ToastMessage };
  }
}

export function buildQueryClient(): QueryClient {
  const client: QueryClient = new QueryClient({
    defaultOptions: { queries: { refetchOnWindowFocus: false, retry: 1 } },
    mutationCache: new MutationCache({
      onSuccess: (_data, _variables, _result, mutation) => {
        void client.invalidateQueries({ queryKey: ["services"] });
        if (mutation.meta?.toast) {
          showToast(mutation.meta.toast);
        }
      },
    }),
  });
  return client;
}
