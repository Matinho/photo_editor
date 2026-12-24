import { useCallback, useEffect, useState } from "react";
import { errorText, listSaved, listSizes, type Photo } from "./api";
import { EditPanel } from "./features/edit/EditPanel";
import { SheetPanel } from "./features/sheet/SheetPanel";
import { UploadPanel } from "./features/upload/UploadPanel";
import { failure } from "./ui";

export function App() {
  const [sizes, setSizes] = useState<string[]>([]);
  const [saved, setSaved] = useState<string[]>([]);
  const [photo, setPhoto] = useState<Photo | null>(null);
  const [error, setError] = useState("");

  const reload = useCallback(() => {
    listSaved()
      .then(setSaved)
      .catch((problem) => setError(errorText(problem)));
  }, []);

  useEffect(() => {
    listSizes()
      .then(setSizes)
      .catch((problem) => setError(errorText(problem)));
    reload();
  }, [reload]);

  return (
    <main className="mx-auto max-w-5xl space-y-4 p-4 text-stone-900">
      <h1 className="text-2xl font-bold">photo_editor</h1>
      {error && (
        <p role="alert" className={failure}>
          {error}
        </p>
      )}
      <UploadPanel onUploaded={setPhoto} />
      {photo && <EditPanel key={photo.id} photo={photo} sizes={sizes} onSaved={reload} />}
      <SheetPanel names={saved} sizes={sizes} />
    </main>
  );
}
