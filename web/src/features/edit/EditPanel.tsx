import { type DragEvent, useEffect, useState } from "react";
import { defaultRecipe, type LoadedPhoto, type Recipe } from "../../api";
import { button, card, failure, warning } from "../../ui";
import { MarkLayer } from "../marks/MarkLayer";
import { MarkToolbar } from "../marks/MarkToolbar";
import {
  closeArea,
  isArea,
  type Marks,
  noMarks,
  recipeMarks,
  type Tool,
  toolsFor,
} from "../marks/marks";
import { DropZone, UploadPanel, type useUpload } from "../upload/UploadPanel";
import { Preview, type View } from "./Preview";
import { SaveForm } from "./SaveForm";
import { type Draft, Settings } from "./Settings";
import { Steps } from "./Steps";
import { modes } from "./modes";
import { suggestName } from "./names";
import { useEdit } from "./useEdit";
import { useElapsed } from "./useElapsed";

interface Props {
  photo: LoadedPhoto | null;
  upload: ReturnType<typeof useUpload>;
  sizes: string[];
  /** Names already in Mis fotos. */
  saved: string[];
  onSaved: () => void;
  onBusy: (busy: boolean) => void;
}

const toRecipe = (draft: Draft, marks: Marks): Recipe => ({
  ...defaultRecipe,
  ...draft,
  // a hidden setting must not be able to refuse the edit
  blur: modes[draft.mode].blur ? Number(draft.blur) : defaultRecipe.blur,
  ...recipeMarks(marks, draft.mode),
});

const { center: _, ...initial } = defaultRecipe;

export function EditPanel({ photo, upload, sizes, saved, onSaved, onBusy }: Props) {
  const [draft, setDraft] = useState<Draft>({ ...initial, blur: String(initial.blur) });
  const [view, setView] = useState<View>("resultado");
  const [marks, setMarks] = useState(noMarks);
  const [chosen, setChosen] = useState<Tool | null>(null);
  const tool = chosen && toolsFor(draft.mode).includes(chosen) ? chosen : null;
  const { result, busy, error, process } = useEdit(photo?.id ?? null);

  const elapsed = useElapsed(busy);
  // the size the result was made for, whatever the form says later
  const [made, setMade] = useState("");

  useEffect(() => onBusy(busy), [busy, onBusy]);

  const run = () => {
    setMade(draft.size);
    setView("resultado");
    void process(toRecipe(draft, marks));
  };

  const pick = (next: Tool) => {
    setView("original");
    setChosen(next);
    if (next === chosen) return;
    // an area left open is closed for its own tool; under three points it is no area
    const kept = isArea(chosen) ? closeArea(marks, chosen) : marks;
    setMarks({ ...kept, open: [] });
  };

  // on the whole editor: a photo dropped off target must not leave the page
  const drop = (event: DragEvent) => {
    event.preventDefault();
    // a new photo now would throw away the one being processed
    if (busy) return;
    void upload.send(event.dataTransfer.files[0]);
  };

  return (
    <div className="space-y-4" onDragOver={(event) => event.preventDefault()} onDrop={drop}>
      <Steps current={!photo ? 1 : busy ? 3 : result ? 4 : 2} />
      <div className="grid items-start gap-4 md:grid-cols-[18rem_1fr]">
        <fieldset className={`${card} min-w-0`} disabled={busy}>
          <UploadPanel upload={upload} />
          {photo && (
            <>
              <Settings draft={draft} sizes={sizes} onChange={setDraft} />
              <button type="button" className={`${button} w-full`} disabled={busy} onClick={run}>
                {busy ? "Procesando..." : "Procesar"}
              </button>
              {busy && (
                <p className="text-sm">Van {elapsed} s. Suele tardar entre 20 y 60 s.</p>
              )}
            </>
          )}
        </fieldset>
        {!photo ? (
          <DropZone />
        ) : (
          <section className={card}>
            {error && (
              <p role="alert" className={failure}>
                {error}
              </p>
            )}
            {result?.cutsPeople && (
              <p role="alert" className={warning}>
                El recorte corta parte de las personas: marca otro centro o usa el modo Sin recortar.
              </p>
            )}
            <fieldset className="min-w-0" disabled={busy}>
              <MarkToolbar mode={draft.mode} tool={tool} marks={marks} onTool={pick} onChange={setMarks} />
            </fieldset>
            <Preview
              view={view}
              photo={photo}
              result={result}
              onView={setView}
              overlay={
                <MarkLayer
                  photo={photo}
                  mode={draft.mode}
                  tool={busy ? null : tool}
                  marks={marks}
                  onChange={setMarks}
                />
              }
            />
            {result && (
              <SaveForm
                key={result.result}
                result={result.result}
                suggested={suggestName(photo.file, made, saved)}
                onSaved={onSaved}
              />
            )}
          </section>
        )}
      </div>
    </div>
  );
}
