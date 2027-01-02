import { lazy, Suspense, useEffect } from "react";

import { setPaletteOpen, togglePalette, usePaletteOpen } from "./store";

const CommandPalette = lazy(() => import("./CommandPalette"));

export function PaletteHost() {
  const open = usePaletteOpen();

  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        togglePalette();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return open ? (
    <Suspense fallback={null}>
      <CommandPalette onClose={() => setPaletteOpen(false)} />
    </Suspense>
  ) : null;
}
