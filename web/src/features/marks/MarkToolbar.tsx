import type { Mode } from "../../api";
import { hint, toggle, warning } from "../../ui";
import {
  closeArea,
  isArea,
  type Marks,
  noMarks,
  type Tool,
  toolsFor,
  undo,
  visible,
} from "./marks";

interface Props {
  mode: Mode;
  tool: Tool | null;
  marks: Marks;
  onTool: (tool: Tool) => void;
  onChange: (marks: Marks) => void;
}

const tools: Record<Tool, [label: string, help: string]> = {
  people_boxes: ["Persona", "Arrastra un rectángulo sobre la persona que no se detectó bien."],
  background: ["No es persona", "Marca puntos alrededor de lo que no es persona y toca Cerrar zona."],
  erase: ["Borrar objeto", "Marca puntos alrededor del objeto, con margen, y toca Cerrar zona."],
  front: ["Adelante (mesa)", "Marca puntos alrededor de lo que está delante y toca Cerrar zona."],
  calm: ["Atenuar", "Marca puntos alrededor de la zona llamativa y toca Cerrar zona."],
  center: ["Centro", "Toca el punto que debe quedar en el medio del recorte."],
};

export function MarkToolbar({ mode, tool, marks, onTool, onChange }: Props) {
  const area = isArea(tool) ? tool : null;
  const empty = marks.done.length === 0 && marks.open.length === 0;

  return (
    <div className="space-y-1">
      <div className="flex flex-wrap items-center gap-1">
        <span className="mr-1 font-semibold">Marcar:</span>
        {toolsFor(mode).map((name) => (
          <button
            key={name}
            type="button"
            aria-pressed={name === tool}
            className={toggle}
            onClick={() => onTool(name)}
          >
            {tools[name][0]}
          </button>
        ))}
      </div>
      <p className={hint}>
        {tool ? tools[tool][1] : "Opcional: elige una herramienta para marcar sobre la foto."}
      </p>
      {area && marks.open.length > 0 && (
        <p className={warning}>Falta cerrar la zona: toca Cerrar zona para que se aplique.</p>
      )}
      <div className="flex flex-wrap gap-1">
        {area && (
          <button
            type="button"
            className={toggle}
            disabled={marks.open.length < 3}
            onClick={() => onChange(closeArea(marks, area))}
          >
            Cerrar zona
          </button>
        )}
        <button
          type="button"
          className={toggle}
          disabled={marks.open.length === 0 && visible(marks, mode).length === 0}
          onClick={() => onChange(undo(marks, mode))}
        >
          Deshacer
        </button>
        <button type="button" className={toggle} disabled={empty} onClick={() => onChange(noMarks)}>
          Borrar marcas
        </button>
      </div>
    </div>
  );
}
