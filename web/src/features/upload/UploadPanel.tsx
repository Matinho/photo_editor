import { type ChangeEvent, useState } from "react";
import { errorText, type Photo, uploadPhoto } from "../../api";
import { card, failure } from "../../ui";

export function UploadPanel({ onUploaded }: { onUploaded: (photo: Photo) => void }) {
  const [error, setError] = useState("");

  const upload = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    setError("");
    try {
      onUploaded(await uploadPhoto(file));
    } catch (problem) {
      setError(errorText(problem));
    }
  };

  return (
    <section className={card}>
      <h2 className="text-lg font-semibold">1. Elegir la foto</h2>
      <label className="flex items-center gap-2">
        Foto
        <input type="file" accept="image/jpeg,image/png" onChange={upload} />
      </label>
      {error && (
        <p role="alert" className={failure}>
          {error}
        </p>
      )}
    </section>
  );
}
