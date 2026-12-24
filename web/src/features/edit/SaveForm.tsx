import { type FormEvent, useState } from "react";
import { errorText, savePhoto } from "../../api";
import { button, failure, field } from "../../ui";

export function SaveForm({ result, onSaved }: { result: string; onSaved: () => void }) {
  const [name, setName] = useState("");
  const [message, setMessage] = useState({ text: "", failed: false });

  const save = async (event: FormEvent) => {
    event.preventDefault();
    try {
      await savePhoto(result, name);
      setMessage({ text: "Guardada en Listas", failed: false });
      onSaved();
    } catch (problem) {
      setMessage({ text: errorText(problem), failed: true });
    }
  };

  return (
    <form onSubmit={save} className="flex flex-wrap items-center gap-2">
      <label className="flex items-center gap-2">
        Nombre
        <input className={field} value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <button className={button} disabled={!name.trim()}>
        Guardar
      </button>
      {message.text && (
        <p role={message.failed ? "alert" : "status"} className={message.failed ? failure : ""}>
          {message.text}
        </p>
      )}
    </form>
  );
}
