const names = ["Sube una foto", "Ajusta", "Procesa y compara", "Guarda e imprime"];

export function Steps({ current }: { current: 1 | 2 | 3 | 4 }) {
  return (
    <ol className="flex flex-wrap gap-2 text-sm">
      {names.map((name, index) => (
        <li
          key={name}
          aria-current={index + 1 === current ? "step" : undefined}
          className="rounded-full border border-stone-300 bg-white px-3 py-1 text-stone-600 aria-[current=step]:border-stone-800 aria-[current=step]:bg-stone-800 aria-[current=step]:text-white"
        >
          {index + 1}. {name}
        </li>
      ))}
    </ol>
  );
}
