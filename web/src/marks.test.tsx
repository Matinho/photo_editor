import { expect, test } from "vitest";
import {
  addBox,
  addPoint,
  closeArea,
  type Marks,
  noMarks,
  recipeMarks,
  setCenter,
  toolsFor,
  toPhoto,
  undo,
} from "./features/marks/marks";

const frozen = <T,>(value: T): T => {
  if (value && typeof value === "object") Object.values(value).forEach(frozen);
  return Object.freeze(value);
};

const triangle = (marks: Marks) =>
  [
    [1, 1],
    [9, 1],
    [5, 9],
  ].reduce<Marks>((all, [x, y]) => addPoint(frozen(all), [x!, y!]), marks);

test("a point on the shown photo becomes a pixel of the real one, never outside", () => {
  const shown = new DOMRect(10, 20, 300, 200);
  const photo = { width: 3000, height: 2000 };
  expect(toPhoto({ x: 160, y: 120 }, shown, photo)).toEqual([1500, 1000]);
  expect(toPhoto({ x: 310, y: 220 }, shown, photo)).toEqual([3000, 2000]);
  expect(toPhoto({ x: 999, y: 999 }, shown, photo)).toEqual([3000, 2000]);
  expect(toPhoto({ x: 0, y: 0 }, shown, photo)).toEqual([0, 0]);
});

test("a box is kept with its corners in order, and an empty one is ignored", () => {
  const boxed = addBox(frozen(noMarks), [9, 8], [2, 3]);
  expect(boxed.done).toEqual([{ tool: "people_boxes", box: { x0: 2, y0: 3, x1: 9, y1: 8 } }]);
  expect(addBox(noMarks, [4, 4], [4, 9])).toBe(noMarks);
  expect(addBox(noMarks, [4, 4], [9, 4])).toBe(noMarks);
});

test("an area needs three points, and a new center replaces the old one", () => {
  const two = addPoint(addPoint(noMarks, [1, 1]), [2, 2]);
  expect(closeArea(frozen(two), "erase")).toBe(two);
  expect(closeArea(triangle(noMarks), "erase")).toEqual({
    done: [{ tool: "erase", points: [[1, 1], [9, 1], [5, 9]] }],
    open: [],
  });
  expect(setCenter(frozen(setCenter(noMarks, 4)), 7).done).toEqual([{ tool: "center", x: 7 }]);
});

test("undo takes the last open point, then the last mark", () => {
  const marks = frozen(addPoint(setCenter(noMarks, 4), [1, 1]));
  const once = undo(marks);
  expect(once).toEqual({ done: [{ tool: "center", x: 4 }], open: [] });
  expect(undo(frozen(once))).toEqual(noMarks);
  expect(undo(noMarks)).toEqual(noMarks);
});

test("each mode sends only the marks it uses, and no unfinished area", () => {
  expect(toolsFor("whole")).toEqual(["erase"]);
  expect(toolsFor("normal")).toEqual(["people_boxes", "background", "erase", "center"]);
  expect(toolsFor("natural")).toEqual(["people_boxes", "background", "erase", "front", "calm", "center"]);

  let marks = addBox(noMarks, [0, 0], [5, 5]);
  marks = closeArea(triangle(marks), "erase");
  marks = closeArea(triangle(marks), "front");
  marks = addPoint(setCenter(marks, 3), [1, 1]);
  const area = [[1, 1], [9, 1], [5, 9]];
  const none = { people_boxes: [], background: [], erase: [], front: [], calm: [], center: null };

  expect(recipeMarks(frozen(marks), "whole")).toEqual({ ...none, erase: [area] });
  expect(recipeMarks(marks, "normal")).toEqual({
    ...none,
    people_boxes: [{ x0: 0, y0: 0, x1: 5, y1: 5 }],
    erase: [area],
    center: 3,
  });
  expect(recipeMarks(marks, "natural").front).toEqual([area]);
});
