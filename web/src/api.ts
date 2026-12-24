export type Mode = "normal" | "natural" | "whole";

/** Pixel coordinates in the original photo. */
export type Point = readonly [number, number];

export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export interface Recipe {
  mode: Mode;
  size: string;
  blur: number;
  light: boolean;
  haze: boolean;
  glare: boolean;
  detail: boolean;
  center: number | null;
  people_boxes: Box[];
  background: Point[][];
  erase: Point[][];
  front: Point[][];
  calm: Point[][];
}

export const defaultRecipe: Recipe = {
  mode: "normal",
  size: "10x15",
  blur: 14,
  light: false,
  haze: false,
  glare: false,
  detail: false,
  center: null,
  people_boxes: [],
  background: [],
  erase: [],
  front: [],
  calm: [],
};

export interface Photo {
  id: string;
  width: number;
  height: number;
}

/** An uploaded photo and the file name it came with. */
export type LoadedPhoto = Photo & { file: string };

export type Job =
  | { state: "queued" | "running" }
  | { state: "done"; result: string; mask: string | null; cutsPeople: boolean }
  | { state: "failed"; error: string };

export type Finished = Exclude<Job, { state: "queued" | "running" }>;

export interface SheetItem {
  name: string;
  size: string;
  copies: number;
}

export const imageUrl = (id: string): string => `/api/images/${id}`;

export const savedUrl = (name: string): string => `/api/saved/${encodeURIComponent(name)}`;

/** Refusals that the server answers without a message of its own. */
const plain: Record<number, string> = {
  413: "La foto pesa más de 60 MB",
  422: "La aplicación no entendió el pedido",
};

async function request(url: string, init?: RequestInit): Promise<Response> {
  const response = await fetch(url, init).catch(() => {
    throw new Error("La aplicación está apagada. Arráncala y recarga la página.");
  });
  if (response.ok) return response;
  const body = (await response.json().catch(() => ({}))) as { error?: string };
  throw new Error(body.error ?? plain[response.status] ?? `No se pudo completar (${response.status})`);
}

const json = async <T>(url: string, init?: RequestInit): Promise<T> =>
  (await (await request(url, init)).json()) as T;

const post = (body: unknown): RequestInit => ({
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify(body),
});

export const listSizes = (): Promise<string[]> => json("/api/sizes");

export const listSaved = (): Promise<string[]> => json("/api/saved");

export const uploadPhoto = (file: File): Promise<Photo> =>
  json("/api/photos", { method: "POST", headers: { "Content-Type": file.type }, body: file });

export const startEdit = (photo: string, recipe: Recipe): Promise<{ job: string }> =>
  json("/api/edits", post({ photo, recipe }));

export async function waitForJob(id: string, delayMs = 1000): Promise<Finished> {
  for (;;) {
    const job = await json<Job>(`/api/jobs/${id}`);
    if (job.state === "done" || job.state === "failed") return job;
    await new Promise((resolve) => setTimeout(resolve, delayMs));
  }
}

export const savePhoto = (result: string, name: string): Promise<unknown> =>
  json("/api/saved", post({ result, name }));

export const makeSheet = async (items: SheetItem[]): Promise<Blob> =>
  (await request("/api/sheets", post({ items }))).blob();

export const errorText = (error: unknown): string =>
  error instanceof Error ? error.message : "No se pudo completar";
