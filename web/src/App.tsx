import { useCallback, useEffect, useState } from "react";
import { errorText, listSaved, listSizes, type LoadedPhoto } from "./api";
import { EditPanel } from "./features/edit/EditPanel";
import { GalleryPage } from "./features/gallery/GalleryPage";
import { HelpPage } from "./features/help/HelpPage";
import { SheetPanel } from "./features/sheet/SheetPanel";
import { useUpload } from "./features/upload/UploadPanel";
import { Footer } from "./layout/Footer";
import { type Editing, NavBar } from "./layout/NavBar";
import { useSection } from "./layout/useSection";
import { failure } from "./ui";

export function App() {
  const [sizes, setSizes] = useState<string[]>([]);
  const [saved, setSaved] = useState<string[]>([]);
  const [photo, setPhoto] = useState<LoadedPhoto | null>(null);
  const [error, setError] = useState("");
  const upload = useUpload(setPhoto);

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

  const section = useSection();
  const [editing, setEditing] = useState<Editing>(null);

  const onBusy = useCallback((busy: boolean) => {
    // a job that ends while the editor is out of sight is announced in the menu
    setEditing((was) => {
      if (busy) return "busy";
      return was === "busy" && location.hash && location.hash !== "#editar" ? "done" : null;
    });
  }, []);

  useEffect(() => {
    if (section === "editar") setEditing((was) => (was === "done" ? null : was));
  }, [section]);

  return (
    <div className="flex min-h-screen flex-col text-stone-900">
      <NavBar section={section} saved={saved.length} editing={editing} />
      <main className="mx-auto w-full max-w-5xl flex-1 p-4">
        {error && (
          <p role="alert" className={failure}>
            {error}
          </p>
        )}
        {/* hidden, not removed: the photo and its settings survive a visit elsewhere */}
        <div hidden={section !== "editar"}>
          {/* keyed: a new photo starts with its own settings and result */}
          <EditPanel
            key={photo?.id ?? ""}
            photo={photo}
            upload={upload}
            sizes={sizes}
            saved={saved}
            onSaved={reload}
            onBusy={onBusy}
          />
        </div>
        <div hidden={section !== "fotos"}>
          <GalleryPage names={saved} />
        </div>
        <div hidden={section !== "imprimir"}>
          <SheetPanel names={saved} sizes={sizes} />
        </div>
        <div hidden={section !== "ayuda"}>
          <HelpPage />
        </div>
      </main>
      <Footer />
    </div>
  );
}
