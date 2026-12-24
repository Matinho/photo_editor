import { useSyncExternalStore } from "react";

export const sections = ["editar", "fotos", "imprimir", "ayuda"] as const;
export type Section = (typeof sections)[number];

const read = (): Section => sections.find((name) => `#${name}` === location.hash) ?? "editar";

const subscribe = (onChange: () => void) => {
  window.addEventListener("hashchange", onChange);
  return () => window.removeEventListener("hashchange", onChange);
};

/** The section named by the address. */
export const useSection = (): Section => useSyncExternalStore(subscribe, read);
