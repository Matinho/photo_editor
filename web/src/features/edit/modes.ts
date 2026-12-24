import type { Mode } from "../../api";

interface Info {
  label: string;
  help: string;
  /** Whether the background blur applies. */
  blur: boolean;
  /** Whether light, haze, glare and detail apply. */
  effects: boolean;
}

export const modes: Record<Mode, Info> = {
  normal: {
    label: "Desenfocado",
    help: "Recorta a la medida, desenfoca el fondo y deja la foto lista a 300 ppp.",
    blur: true,
    effects: true,
  },
  natural: {
    label: "Natural",
    help: "Suaviza el fondo sin tocar a las personas y sin cambiar el tamaño de la foto.",
    blur: true,
    effects: false,
  },
  whole: { label: "Sin recortar", help: "Usa la foto entera.", blur: false, effects: false },
};
