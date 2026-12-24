import { useState } from "react";
import { errorText, makeSheet } from "../../api";
import { button, card, failure, field } from "../../ui";

export function SheetPanel({ names, sizes }: { names: string[]; sizes: string[] }) {
  const [copies, setCopies] = useState<Record<string, string>>({});
  const [size, setSize] = useState("10x15");
  const [pdf, setPdf] = useState("");
  const [error, setError] = useState("");

  const items = names
    .map((name) => ({ name, size, copies: Number(copies[name] ?? 0) }))
    .filter((item) => item.copies > 0);

  const create = async () => {
    setError("");
    setPdf("");
    try {
      setPdf(URL.createObjectURL(await makeSheet(items)));
    } catch (problem) {
      setError(errorText(problem));
    }
  };

  return (
    <section className={card}>
      <h2 className="text-lg font-semibold">3. Hoja para imprimir</h2>
      {names.length === 0 && <p>Todavía no hay fotos guardadas.</p>}
      <label className="flex items-center gap-2">
        Tamaño en la hoja
        <select className={field} value={size} onChange={(e) => setSize(e.target.value)}>
          {sizes.map((option) => (
            <option key={option}>{option}</option>
          ))}
        </select>
      </label>
      <ul className="space-y-1">
        {names.map((name) => (
          <li key={name}>
            <label className="flex items-center gap-2">
              <input
                className={`${field} w-20`}
                type="number"
                min={0}
                max={100}
                aria-label={`Copias de ${name}`}
                value={copies[name] ?? ""}
                placeholder="0"
                onChange={(e) => setCopies({ ...copies, [name]: e.target.value })}
              />
              {name}
            </label>
          </li>
        ))}
      </ul>
      <button className={button} disabled={items.length === 0} onClick={create}>
        Crear hoja PDF
      </button>
      {pdf && (
        <p>
          <a className="underline" href={pdf} download="hojas.pdf">
            Descargar PDF
          </a>{" "}
          - imprime a tamaño real (100 %).
        </p>
      )}
      {error && (
        <p role="alert" className={failure}>
          {error}
        </p>
      )}
    </section>
  );
}
