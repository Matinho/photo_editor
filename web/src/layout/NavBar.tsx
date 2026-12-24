import type { Section } from "./useSection";

/** What the editor is up to, as the menu tells it. */
export type Editing = "busy" | "done" | null;

const told = { busy: " (procesando...)", done: " (listo)" };

interface Props {
  section: Section;
  saved: number;
  editing: Editing;
}

export function NavBar({ section, saved, editing }: Props) {
  const links: [Section, string][] = [
    ["editar", `Editar${editing ? told[editing] : ""}`],
    ["fotos", `Mis fotos (${saved})`],
    ["imprimir", "Imprimir"],
    ["ayuda", "Ayuda"],
  ];

  return (
    <header className="border-b border-stone-300 bg-white">
      <div className="mx-auto flex max-w-5xl flex-wrap items-center gap-2 px-4 py-3">
        <h1 className="mr-auto text-xl font-bold">photo_editor</h1>
        <nav className="flex flex-wrap gap-1">
          {links.map(([name, label]) => (
            <a
              key={name}
              href={`#${name}`}
              aria-current={name === section ? "page" : undefined}
              className="rounded px-3 py-1 hover:bg-stone-100 aria-[current=page]:bg-stone-800 aria-[current=page]:text-white"
            >
              {label}
            </a>
          ))}
        </nav>
      </div>
    </header>
  );
}
