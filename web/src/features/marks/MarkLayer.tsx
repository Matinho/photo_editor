import { type PointerEvent, useState } from "react";
import type { Mode, Photo } from "../../api";
import {
  addBox,
  addPoint,
  type Marks,
  type Point,
  setCenter,
  type Tool,
  toPhoto,
  visible,
} from "./marks";

interface Props {
  photo: Photo;
  mode: Mode;
  /** Null draws the marks without taking new ones. */
  tool: Tool | null;
  marks: Marks;
  onChange: (marks: Marks) => void;
}

const colors = {
  people_boxes: "#16a34a",
  background: "#d97706",
  erase: "#dc2626",
  front: "#2563eb",
  calm: "#9333ea",
  center: "#0891b2",
};

const line = { strokeWidth: 2, vectorEffect: "non-scaling-stroke" } as const;

const box = ([ax, ay]: Point, [bx, by]: Point) => ({
  x: Math.min(ax, bx),
  y: Math.min(ay, by),
  width: Math.abs(bx - ax),
  height: Math.abs(by - ay),
});

export function MarkLayer({ photo, mode, tool, marks, onChange }: Props) {
  // the box being dragged: where it started and where the pointer is
  const [drag, setDrag] = useState<[Point, Point] | null>(null);

  const at = (event: PointerEvent<SVGSVGElement>) =>
    toPhoto(
      { x: event.clientX, y: event.clientY },
      event.currentTarget.getBoundingClientRect(),
      photo,
    );

  const down = (event: PointerEvent<SVGSVGElement>) => {
    if (!tool || event.button !== 0) return;
    const point = at(event);
    if (tool === "people_boxes") {
      event.currentTarget.setPointerCapture?.(event.pointerId);
      setDrag([point, point]);
    } else if (tool === "center") onChange(setCenter(marks, point[0]));
    else onChange(addPoint(marks, point));
  };

  const up = (event: PointerEvent<SVGSVGElement>) => {
    if (!drag) return;
    onChange(addBox(marks, drag[0], at(event)));
    setDrag(null);
  };

  return (
    <svg
      role="img"
      aria-label="Zona de marcas"
      className={`absolute inset-0 size-full ${tool ? "cursor-crosshair touch-none" : ""}`}
      viewBox={`0 0 ${photo.width} ${photo.height}`}
      preserveAspectRatio="none"
      onPointerDown={down}
      onPointerMove={(event) => drag && setDrag([drag[0], at(event)])}
      onPointerUp={up}
      onPointerCancel={() => setDrag(null)}
    >
      {visible(marks, mode).map((mark, index) => {
        const color = colors[mark.tool];
        const paint = { ...line, stroke: color, fill: color, fillOpacity: 0.2 };
        if (mark.tool === "center")
          return <line key={index} x1={mark.x} x2={mark.x} y1={0} y2={photo.height} strokeDasharray="6 4" {...paint} />;
        if (mark.tool === "people_boxes") {
          const { x0, y0, x1, y1 } = mark.box;
          return <rect key={index} {...box([x0, y0], [x1, y1])} {...paint} />;
        }
        return <polygon key={index} points={mark.points.join(" ")} {...paint} />;
      })}
      {marks.open.length > 0 && (
        <polyline points={marks.open.join(" ")} fill="none" stroke="#111827" {...line} />
      )}
      {marks.open.map(([x, y], index) => (
        <circle key={index} cx={x} cy={y} r={photo.width / 150} fill="#111827" />
      ))}
      {drag && <rect {...box(...drag)} fill="none" stroke={colors.people_boxes} {...line} />}
    </svg>
  );
}
