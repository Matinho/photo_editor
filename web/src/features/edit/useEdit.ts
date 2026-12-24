import { useState } from "react";
import { errorText, type Finished, type Recipe, startEdit, waitForJob } from "../../api";

type Done = Extract<Finished, { state: "done" }>;

export function useEdit(photo: string) {
  const [result, setResult] = useState<Done | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const process = async (recipe: Recipe) => {
    setBusy(true);
    setError("");
    setResult(null);
    try {
      const { job } = await startEdit(photo, recipe);
      const finished = await waitForJob(job);
      if (finished.state === "failed") setError(finished.error);
      else setResult(finished);
    } catch (problem) {
      setError(errorText(problem));
    } finally {
      setBusy(false);
    }
  };

  return { result, busy, error, process };
}
