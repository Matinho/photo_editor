import type { ReactNode } from "react";
import { imageUrl, type Photo } from "../../api";
import { toggle } from "../../ui";
import type { Done } from "./useEdit";

export type View = "original" | "resultado" | "recorte";

interface Props {
  view: View;
  photo: Photo;
  result: Done | null;
  onView: (view: View) => void;
  /** Drawn over the original, the only picture the marks belong to. */
  overlay: ReactNode;
}

export function Preview({ view, photo, result, onView, overlay }: Props) {
  const views: [View, string, string | null, string][] = [
    ["original", "Original", photo.id, "Original"],
    ["resultado", "Resultado", result?.result ?? null, "Resultado"],
    ["recorte", "Recorte", result?.mask ?? null, "Recorte de personas"],
  ];
  const [current, , image, alt] = views.find(([name, , id]) => name === view && id) ?? views[0]!;

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap gap-1">
        {views
          .filter(([, , id]) => id)
          .map(([name, label]) => (
            <button
              key={name}
              type="button"
              aria-pressed={name === current}
              className={toggle}
              onClick={() => onView(name)}
            >
              {label}
            </button>
          ))}
      </div>
      {/* shrunk to the picture, so that the overlay covers exactly it */}
      <div className="relative inline-block max-w-full">
        <img className="block max-h-[70vh] max-w-full" src={imageUrl(image!)} alt={alt} draggable={false} />
        {current === "original" && overlay}
      </div>
    </div>
  );
}
