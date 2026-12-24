import { useState } from "react";
import { defaultRecipe, imageUrl, type Photo, type Recipe } from "../../api";
import { button, card, failure, warning } from "../../ui";
import { SaveForm } from "./SaveForm";
import { type Draft, Settings } from "./Settings";
import { useEdit } from "./useEdit";

interface Props {
  photo: Photo;
  sizes: string[];
  onSaved: () => void;
}

const toRecipe = (draft: Draft): Recipe => ({
  ...draft,
  blur: Number(draft.blur),
  center: draft.center === "" ? null : Number(draft.center),
});

export function EditPanel({ photo, sizes, onSaved }: Props) {
  const [draft, setDraft] = useState<Draft>({
    ...defaultRecipe,
    blur: String(defaultRecipe.blur),
    center: "",
  });
  const [showMask, setShowMask] = useState(false);
  const { result, busy, error, process } = useEdit(photo.id);

  return (
    <section className={card}>
      <h2 className="text-lg font-semibold">2. Ajustar y procesar</h2>
      <Settings draft={draft} sizes={sizes} width={photo.width} onChange={setDraft} />
      <button className={button} disabled={busy} onClick={() => process(toRecipe(draft))}>
        {busy ? "Procesando..." : "Procesar"}
      </button>
      {error && (
        <p role="alert" className={failure}>
          {error}
        </p>
      )}
      {result?.cutsPeople && (
        <p role="alert" className={warning}>
          El recorte corta parte de las personas: mueve el centro o usa el modo Entero.
        </p>
      )}
      <div className="grid gap-4 md:grid-cols-2">
        <figure>
          <figcaption>Original</figcaption>
          <img className="max-h-[70vh] max-w-full" src={imageUrl(photo.id)} alt="Original" />
        </figure>
        {result && (
          <figure>
            <figcaption>Resultado</figcaption>
            {showMask && result.mask ? (
              <img className="max-h-[70vh] max-w-full" src={imageUrl(result.mask)} alt="Recorte de personas" />
            ) : (
              <img className="max-h-[70vh] max-w-full" src={imageUrl(result.result)} alt="Resultado" />
            )}
          </figure>
        )}
      </div>
      {result && (
        <>
          {result.mask && (
            <label className="flex items-center gap-1">
              <input type="checkbox" checked={showMask} onChange={(e) => setShowMask(e.target.checked)} />
              Ver recorte de personas
            </label>
          )}
          <SaveForm key={result.result} result={result.result} onSaved={onSaved} />
        </>
      )}
    </section>
  );
}
