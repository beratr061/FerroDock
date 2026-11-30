import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";

export type TotpEnrollment = Schemas["TotpEnrollmentDto"];

export const twoFactorQuery = queryOptions({
  queryKey: ["two-factor"],
  queryFn: () => unwrap(api.GET("/api/v1/auth/totp")),
});

function useRefresh() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: twoFactorQuery.queryKey });
}

export function useBeginTotp() {
  return useMutation({
    mutationFn: (password: string) => unwrap(api.POST("/api/v1/auth/totp/setup", { body: { password } })),
  });
}

export function useEnableTotp() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: (code: string) => unwrap(api.POST("/api/v1/auth/totp/enable", { body: { code } })),
    onSuccess: refresh,
  });
}

export function useDisableTotp() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: (password: string) =>
      unwrapEmpty(api.POST("/api/v1/auth/totp/disable", { body: { password } })),
    onSuccess: refresh,
  });
}
