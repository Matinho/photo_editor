import { type FormEvent, useState } from "react";
import { errorText, imageUrl, savePhoto } from "../../api";
import { button, failure, field, hint, toggle } from "../../ui";
import { saveCopy } from "./saveCopy";

interface Props {
  result: string;
  suggested: string;
  onSaved: () => void;
}

export function SaveForm({ result, suggested, onSaved }: Props) {
  const [name, setName] = useState(suggested);
  const [message, setMessage] = useState({ text: "", failed: false });
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState("");

  const say = (text: string, failed = false) => setMessage({ text, failed });

  const keep = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    say("");
    try {
      await savePhoto(result, name);
      say("Guardada en Mis fotos");
      setSaved(name);
      onSaved();
    } catch (problem) {
      say(errorText(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    setBusy(true);
    say("");
    try {
      const done = await saveCopy(imageUrl(result), `${name.trim()}.png`);
      if (done === "saved") say("Copia guardada donde elegiste");
      if (done === "downloaded") say("Copia bajada a tu carpeta de descargas");
    } catch {
      say("No se pudo guardar la copia", true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form onSubmit={keep} className="space-y-2 border-t border-stone-200 pt-3">
      <label className="block space-y-1 font-semibold">
        Nombre
        <input
          className={`${field} block w-full font-normal`}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      <div className="flex flex-wrap gap-2">
        {/* off once saved: a second press would answer that the name is taken */}
        <button className={button} disabled={busy || !name.trim() || name === saved}>
          Guardar en Mis fotos
        </button>
        <button type="button" className={toggle} disabled={busy || !name.trim()} onClick={copy}>
          Guardar una copia en...
        </button>
      </div>
      <p className={hint}>
        Mis fotos es la que se usa para imprimir. La copia va a la carpeta que elijas.
      </p>
      {message.text && (
        <p role={message.failed ? "alert" : "status"} className={message.failed ? failure : ""}>
          {message.text}
        </p>
      )}
    </form>
  );
}
