import { useEffect, useRef } from "react";
import { useNavigate } from "@tanstack/react-router";

import { useFinishGithubApp } from "./api";

export function useGithubReturn() {
  const finish = useFinishGithubApp();
  const navigate = useNavigate();
  const handled = useRef(false);
  const { mutate } = finish;

  useEffect(() => {
    const query = new URLSearchParams(window.location.search);
    const code = query.get("code");
    const state = query.get("state");
    if (handled.current || !code || !state) {
      return;
    }
    handled.current = true;
    mutate({ code, state });
    void navigate({ to: "/settings/git", replace: true });
  }, [mutate, navigate]);

  return finish;
}
