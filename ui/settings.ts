import { signal } from "nsh";
import {
  defaultOutputDirectory,
  defaultSettings,
  loadSettings,
  saveSettings,
  type BatchSettings,
} from "pictrim/native";
import { getCopy } from "./i18n";

export function createSettings() {
  const settings = signal(defaultSettings());
  const ready = signal(false);
  const error = signal("");
  let writable = false;
  let pending: BatchSettings | undefined;
  let saving = false;

  // Coalesce edits while a write is in flight, without reordering snapshots.
  async function persist() {
    if (saving || !writable) return;
    saving = true;
    try {
      while (pending) {
        const snapshot = pending;
        pending = undefined;
        try {
          await saveSettings(snapshot);
          error.set("");
        } catch (err) {
          error.set(getCopy().saveSettingsFailed(String(err)));
        }
      }
    } finally {
      saving = false;
    }
  }

  function update(patch: Partial<BatchSettings>) {
    const prev = settings();
    const next = { ...prev, ...patch };
    const first = next.inputSources[0];
    const oldFirst = prev.inputSources[0];
    if (first !== oldFirst && patch.outputDir === undefined) {
      const oldDefault = oldFirst && defaultOutputDirectory(oldFirst);
      if (!prev.outputDir || prev.outputDir === oldDefault) {
        next.outputDir = first ? (defaultOutputDirectory(first) ?? "") : "";
      }
    }
    settings.set(next);
    if (writable) {
      pending = next;
      void persist();
    }
  }

  void loadSettings()
    .then((saved) => {
      if (saved) {
        const first = saved.inputSources[0];
        settings.set(
          first && !saved.outputDir
            ? { ...saved, outputDir: defaultOutputDirectory(first) ?? "" }
            : saved,
        );
      }
      writable = true;
    })
    .catch((err) => {
      // Leave the original file untouched if it cannot be read.
      error.set(getCopy().readSettingsFailed(String(err)));
    })
    .finally(() => ready.set(true));

  return { settings, ready, error, update };
}
