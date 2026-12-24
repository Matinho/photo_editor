import type { Mode } from "../../api";
import { field, hint } from "../../ui";
import { modes } from "./modes";

/** The form as typed; numbers stay text so that they can be left empty. */
export interface Draft {
  mode: Mode;
  size: string;
  blur: string;
  light: boolean;
  haze: boolean;
  glare: boolean;
  detail: boolean;
}

interface Props {
  draft: Draft;
  sizes: string[];
  onChange: (draft: Draft) => void;
}

const effects = [
  ["light", "Luz", "Aclara a las personas."],
  ["haze", "Quitar bruma", "Devuelve contraste a una foto lavada."],
  ["glare", "Contraluz", "Baja el resplandor alrededor de las personas."],
  ["detail", "Más nitidez", "Realza los detalles finos."],
] as const;

export function Settings({ draft, sizes, onChange }: Props) {
  const set = (part: Partial<Draft>) => onChange({ ...draft, ...part });
  const mode = modes[draft.mode];

  return (
    <div className="space-y-4">
      <div className="space-y-1">
        <label className="flex items-center justify-between gap-2">
          Tamaño
          <select className={field} value={draft.size} onChange={(e) => set({ size: e.target.value })}>
            {sizes.map((size) => (
              <option key={size}>{size}</option>
            ))}
          </select>
        </label>
        <p className={hint}>El portarretratos, en centímetros.</p>
      </div>
      <div className="space-y-1">
        <label className="flex items-center justify-between gap-2">
          Modo
          <select
            className={field}
            value={draft.mode}
            onChange={(e) => set({ mode: e.target.value as Mode })}
          >
            {Object.entries(modes).map(([value, { label }]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <p className={hint}>{mode.help}</p>
      </div>
      {mode.blur && (
        <div className="space-y-1">
          <label className="flex items-center justify-between gap-2">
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
          <p className={hint}>De 0 (sin desenfocar) a 50.</p>
        </div>
      )}
      {mode.effects &&
        effects.map(([key, label, help]) => (
          <div key={key}>
            <label className="flex items-center gap-2">
              <input type="checkbox" checked={draft[key]} onChange={(e) => set({ [key]: e.target.checked })} />
              {label}
            </label>
            <p className={hint}>{help}</p>
          </div>
        ))}
    </div>
  );
}
