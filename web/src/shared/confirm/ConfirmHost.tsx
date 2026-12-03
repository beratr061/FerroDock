import { lazy, Suspense } from "react";

import { useAskingPassword } from "./store";

const PasswordDialog = lazy(() => import("./PasswordDialog"));

export function ConfirmHost() {
  return useAskingPassword() ? (
    <Suspense fallback={null}>
      <PasswordDialog />
    </Suspense>
  ) : null;
}
