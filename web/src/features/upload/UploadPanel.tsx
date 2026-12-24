import { type ChangeEvent, type DragEvent, useState } from "react";
import { errorText, type Photo, uploadPhoto } from "../../api";
import { card, failure, hint } from "../../ui";

const accepted = ["image/jpeg", "image/png"];

export function useUpload(onPhoto: (photo: Photo | null) => void) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const send = async (file: File | undefined) => {
    if (!file || busy) return;
    setError("");
    if (!accepted.includes(file.type)) {
      setError("solo se aceptan fotos JPG o PNG");
      return;
    }
    setBusy(true);
    // the old photo must not be edited or saved under the new one's name
    onPhoto(null);
    try {
      onPhoto(await uploadPhoto(file));
    } catch (problem) {
      setError(errorText(problem));
    } finally {
      setBusy(false);
    }
  };

  return { busy, error, send };
}

type Upload = ReturnType<typeof useUpload>;

export function UploadPanel({ upload }: { upload: Upload }) {
  const choose = (event: ChangeEvent<HTMLInputElement>) => void upload.send(event.target.files?.[0]);

  return (
    <div className="space-y-2">
      <label className="block space-y-1 font-semibold">
        Foto
        <input
          className="block w-full text-sm font-normal file:mr-2 file:rounded file:border-0 file:bg-stone-800 file:px-4 file:py-2 file:text-white"
          type="file"
          accept={accepted.join()}
          disabled={upload.busy}
          onChange={choose}
        />
      </label>
      {upload.busy && <p role="status">Subiendo...</p>}
      {upload.error && (
        <p role="alert" className={failure}>
          {upload.error}
        </p>
      )}
    </div>
  );
}

export function DropZone({ upload }: { upload: Upload }) {
  const drop = (event: DragEvent) => {
    event.preventDefault();
    void upload.send(event.dataTransfer.files[0]);
  };

  return (
    <section
      aria-label="Zona para soltar la foto"
      className={`${card} flex min-h-80 flex-col items-center justify-center border-2 border-dashed text-center`}
      onDragOver={(event) => event.preventDefault()}
      onDrop={drop}
    >
      <p className="text-lg">Arrastra una foto acá</p>
      <p className={hint}>o elígela con el botón de la izquierda. JPG o PNG, hasta 60 MB.</p>
    </section>
  );
}
