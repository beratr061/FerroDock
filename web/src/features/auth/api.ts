import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";

import { api, unwrap, unwrapEmpty, type Schemas } from "@/shared/api/client";
import { meQuery, type CurrentUser } from "@/shared/session";

export { meQuery };

export type InvitationPreview = Schemas["InvitationPreviewDto"];

export const setupStatusQuery = queryOptions({
  queryKey: ["setup-status"],
  queryFn: () => unwrap(api.GET("/api/v1/setup")),
  staleTime: Number.POSITIVE_INFINITY,
});

export function invitationQuery(token: string) {
  return queryOptions({
    queryKey: ["invitation"],
    queryFn: () => unwrap(api.POST("/api/v1/invitations/lookup", { body: { token } })),
    retry: false,
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export type TotpChallenge = Schemas["TotpChallengeDto"];
type SignInResult = CurrentUser | TotpChallenge;

export function needsSecondFactor(result: SignInResult): result is TotpChallenge {
  return "totp_required" in result;
}

export function useSignIn() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["SignInRequest"]): Promise<SignInResult> =>
      unwrap(api.POST("/api/v1/auth/sign-in", { body })),
    onSuccess: (result) => {
      if (!needsSecondFactor(result)) {
        queryClient.setQueryData(meQuery.queryKey, result);
      }
    },
  });
}

export function useAcceptInvitation() {
  return useMutation({
    mutationFn: (body: Schemas["AcceptInvitationRequest"]): Promise<SignInResult> =>
      unwrap(api.POST("/api/v1/invitations/accept", { body })),
  });
}

export function useSecondFactor() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["SecondFactorRequest"]) =>
      unwrap(api.POST("/api/v1/auth/sign-in/totp", { body })),
    onSuccess: (user) => queryClient.setQueryData(meQuery.queryKey, user),
  });
}

export function useCompleteSetup() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: Schemas["SetupRequest"]) => unwrap(api.POST("/api/v1/setup", { body })),
    onSuccess: (user) => {
      queryClient.setQueryData(setupStatusQuery.queryKey, { required: false, token_required: false });
      queryClient.setQueryData(meQuery.queryKey, user);
    },
  });
}

export function useSignOut() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => unwrapEmpty(api.POST("/api/v1/auth/sign-out")),
    onSettled: () => queryClient.clear(),
  });
}
