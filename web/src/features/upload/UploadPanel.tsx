import { type ChangeEvent, useState } from "react";
import { errorText, type Photo, uploadPhoto } from "../../api";
import { card, failure } from "../../ui";

export function UploadPanel({ onPhoto }: { onPhoto: (photo: Photo | null) => void }) {
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const upload = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    setError("");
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

  return (
    <section className={card}>
      <h2 className="text-lg font-semibold">1. Elegir la foto</h2>
      <label className="flex items-center gap-2">
        Foto
        <input type="file" accept="image/jpeg,image/png" disabled={busy} onChange={upload} />
      </label>
      {busy && <p role="status">Subiendo...</p>}
      {error && (
        <p role="alert" className={failure}>
          {error}
        </p>
      )}
    </section>
  );
}
