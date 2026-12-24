const MAX_BASE = 80;

/** A name the store accepts: the photo's own plus the size, not yet taken. */
export function suggestName(file: string, size: string, taken: string[]): string {
  const stem = file
    .replace(/\.[^.]*$/, "")
    .replace(/[\\/:*?"<>|\p{Cc}]/gu, "")
    .replace(/^[. ]+|[. ]+$/g, "")
    .slice(0, MAX_BASE)
    .trimEnd();
  const base = `${stem || "foto"} ${size}`;
  // Windows folders do not tell names apart by case
  const used = new Set(taken.map((name) => name.toLowerCase()));
  let name = base;
  for (let copy = 2; used.has(name.toLowerCase()); copy += 1) name = `${base} (${copy})`;
  return name;
}
