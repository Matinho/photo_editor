import type { Box, Mode, Point, Recipe } from "../../api";

export type { Point };
export type AreaTool = "background" | "erase" | "front" | "calm";
export type Tool = "people_boxes" | AreaTool | "center";

export type Mark =
  | { tool: "people_boxes"; box: Box }
  | { tool: AreaTool; points: Point[] }
  | { tool: "center"; x: number };

/** What is drawn on the photo, in its pixels; `open` is the area being drawn. */
export interface Marks {
  done: Mark[];
  open: Point[];
}

export const noMarks: Marks = { done: [], open: [] };

const tools: Record<Mode, Tool[]> = {
  normal: ["people_boxes", "background", "erase", "center"],
  natural: ["people_boxes", "background", "erase", "front", "calm", "center"],
  whole: ["erase"],
};

export const toolsFor = (mode: Mode): Tool[] => tools[mode];

export function toPhoto(
  client: { x: number; y: number },
  shown: DOMRect,
  photo: { width: number; height: number },
): Point {
  const scale = (offset: number, size: number, pixels: number) =>
    Math.round(Math.min(1, Math.max(0, offset / size)) * pixels);
  return [
    scale(client.x - shown.left, shown.width, photo.width),
    scale(client.y - shown.top, shown.height, photo.height),
  ];
}

export function addBox(marks: Marks, [ax, ay]: Point, [bx, by]: Point): Marks {
  if (ax === bx || ay === by) return marks;
  const box = { x0: Math.min(ax, bx), y0: Math.min(ay, by), x1: Math.max(ax, bx), y1: Math.max(ay, by) };
  return { ...marks, done: [...marks.done, { tool: "people_boxes", box }] };
}

export const addPoint = (marks: Marks, point: Point): Marks => ({
  ...marks,
  open: [...marks.open, point],
});

export const closeArea = (marks: Marks, tool: AreaTool): Marks =>
  marks.open.length < 3 ? marks : { done: [...marks.done, { tool, points: marks.open }], open: [] };

export const setCenter = (marks: Marks, x: number): Marks => ({
  ...marks,
  done: [...marks.done.filter((mark) => mark.tool !== "center"), { tool: "center", x }],
});

/** The marks that `mode` uses: the only ones shown, undone and sent. */
export const visible = (marks: Marks, mode: Mode): Mark[] =>
  marks.done.filter((mark) => toolsFor(mode).includes(mark.tool));

export const isArea = (tool: Tool | null): tool is AreaTool =>
  tool !== null && tool !== "people_boxes" && tool !== "center";

export function undo(marks: Marks, mode: Mode = "natural"): Marks {
  if (marks.open.length) return { ...marks, open: marks.open.slice(0, -1) };
  const last = visible(marks, mode).at(-1);
  return { ...marks, done: marks.done.filter((mark) => mark !== last) };
}

/** The recipe fields for `mode`; marks it does not use are kept but not sent. */
export function recipeMarks(
  marks: Marks,
  mode: Mode,
): Pick<Recipe, "people_boxes" | "background" | "erase" | "front" | "calm" | "center"> {
  const used = visible(marks, mode);
  const areas = (tool: AreaTool) =>
    used.flatMap((mark) => (mark.tool === tool && "points" in mark ? [mark.points] : []));
  return {
    people_boxes: used.flatMap((mark) => ("box" in mark ? [mark.box] : [])),
    background: areas("background"),
    erase: areas("erase"),
    front: areas("front"),
    calm: areas("calm"),
    center: used.flatMap((mark) => ("x" in mark ? [mark.x] : []))[0] ?? null,
  };
}
