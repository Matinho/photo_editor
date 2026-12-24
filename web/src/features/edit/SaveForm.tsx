import { type FormEvent, useState } from "react";
import { errorText, savePhoto } from "../../api";
import { button, failure, field } from "../../ui";

export function SaveForm({ result, onSaved }: { result: string; onSaved: () => void }) {
  const [name, setName] = useState("");
  const [message, setMessage] = useState({ text: "", failed: false });
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState("");

  const save = async (event: FormEvent) => {
    event.preventDefault();
    setSaving(true);
    try {
      await savePhoto(result, name);
      setMessage({ text: "Guardada en Listas", failed: false });
      setSaved(name);
      onSaved();
    } catch (problem) {
      setMessage({ text: errorText(problem), failed: true });
    } finally {
      setSaving(false);
    }
  };

  return (
    <form onSubmit={save} className="flex flex-wrap items-center gap-2">
      <label className="flex items-center gap-2">
        Nombre
        <input className={field} value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      {/* off once saved: a second press would answer that the name is taken */}
      <button className={button} disabled={saving || !name.trim() || name === saved}>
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
