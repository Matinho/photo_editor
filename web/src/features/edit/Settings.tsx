import type { Mode } from "../../api";
import { field } from "../../ui";

/** The form as typed; numbers stay text so that they can be left empty. */
export interface Draft {
  mode: Mode;
  size: string;
  blur: string;
  center: string;
  light: boolean;
  haze: boolean;
  glare: boolean;
  detail: boolean;
}

interface Props {
  draft: Draft;
  sizes: string[];
  width: number;
  onChange: (draft: Draft) => void;
}

const effects = [
  ["light", "Luz"],
  ["haze", "Quitar bruma"],
  ["glare", "Contraluz"],
  ["detail", "Más nitidez"],
] as const;

export function Settings({ draft, sizes, width, onChange }: Props) {
  const set = (part: Partial<Draft>) => onChange({ ...draft, ...part });

  return (
    <div className="flex flex-wrap items-center gap-4">
      <label className="flex items-center gap-2">
        Tamaño
        <select className={field} value={draft.size} onChange={(e) => set({ size: e.target.value })}>
          {sizes.map((size) => (
            <option key={size}>{size}</option>
          ))}
        </select>
      </label>
      <label className="flex items-center gap-2">
        Modo
        <select
          className={field}
          value={draft.mode}
          onChange={(e) => set({ mode: e.target.value as Mode })}
        >
          <option value="normal">Normal</option>
          <option value="natural">Natural</option>
          <option value="whole">Entero</option>
        </select>
      </label>
      <label className="flex items-center gap-2">
        Desenfoque
        <input
          className={`${field} w-20`}
          type="number"
          min={0}
          max={50}
          value={draft.blur}
          onChange={(e) => set({ blur: e.target.value })}
        />
      </label>
      <label className="flex items-center gap-2">
        Centro horizontal (px)
        <input
          className={`${field} w-28`}
          type="number"
          min={0}
          max={width}
          placeholder="automático"
          value={draft.center}
          onChange={(e) => set({ center: e.target.value })}
        />
      </label>
      {effects.map(([key, label]) => (
        <label key={key} className="flex items-center gap-1">
          <input type="checkbox" checked={draft[key]} onChange={(e) => set({ [key]: e.target.checked })} />
          {label}
        </label>
      ))}
    </div>
  );
}
