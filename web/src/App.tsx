import { useCallback, useEffect, useState } from "react";
import { errorText, listSaved, listSizes, type Photo } from "./api";
import { EditPanel } from "./features/edit/EditPanel";
import { GalleryPage } from "./features/gallery/GalleryPage";
import { HelpPage } from "./features/help/HelpPage";
import { SheetPanel } from "./features/sheet/SheetPanel";
import { useUpload } from "./features/upload/UploadPanel";
import { Footer } from "./layout/Footer";
import { NavBar } from "./layout/NavBar";
import { useSection } from "./layout/useSection";
import { failure } from "./ui";

export function App() {
  const [sizes, setSizes] = useState<string[]>([]);
  const [saved, setSaved] = useState<string[]>([]);
  const [photo, setPhoto] = useState<Photo | null>(null);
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

  return (
    <div className="flex min-h-screen flex-col text-stone-900">
      <NavBar section={section} saved={saved.length} />
      <main className="mx-auto w-full max-w-5xl flex-1 p-4">
        {error && (
          <p role="alert" className={failure}>
            {error}
          </p>
        )}
        {/* hidden, not removed: the photo and its settings survive a visit elsewhere */}
        <div hidden={section !== "editar"}>
          {/* keyed: a new photo starts with its own settings and result */}
          <EditPanel key={photo?.id ?? ""} photo={photo} upload={upload} sizes={sizes} onSaved={reload} />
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
