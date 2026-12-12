import { computed, effect, signal } from "nsh";
import { currentWindow } from "nsh/desktop";
import {
  cancelBatch,
  startBatch,
  type BatchProgress,
  type BatchReport,
  type BatchSettings,
} from "pictrim/native";
import { formatTimestamp } from "./format";
import { getCopy, localizeBackendMessage, outputFormatLabel, phaseTitle } from "./i18n";
export type StatusKind = "idle" | "running" | "done" | "cancelled" | "error";

type Run =
  | { kind: "idle" }
  | { kind: "running"; snapshot: BatchProgress | null; stopping: boolean }
  | { kind: "finished"; report: BatchReport }
  | { kind: "error"; message: string };

export function createBatch() {
  const run = signal<Run>({ kind: "idle" });
  const logs = signal<string[]>([]);
  const win = currentWindow();
  const running = computed(() => run().kind === "running");
  const progress = computed(() => {
    const state = run();
    if (state.kind === "finished") return state.report.progress;
    if (state.kind === "running") return state.snapshot;
    return null;
  });
  const statusKind = computed<StatusKind>(() => {
    const state = run();
    if (state.kind !== "finished") return state.kind;
    const phase = state.report.progress.phase;
    return phase === "processing" ? "error" : phase;
  });
  const statusTitle = computed(() => {
    const p = progress();
    if (p) return phaseTitle(p);
    return run().kind === "error" ? getCopy().startFailedTitle : getCopy().phaseScanning;
  });
  const statusMessage = computed(() => {
    const state = run();
    const c = getCopy();
    if (state.kind === "error") return localizeBackendMessage(state.message, c);
    if (state.kind === "running" && state.stopping) return c.stoppingMessage;
    const p = progress();
    if (!p) return c.scanningInput;
    if (p.message) return localizeBackendMessage(p.message, c);
    if (p.phase === "done") return c.processingDone;
    if (p.phase === "cancelled") return c.processingStopped;
    return c.processingImages;
  });
  const currentFile = computed(() => {
    const state = run();
    return state.kind === "running" && !state.stopping ? (state.snapshot?.current ?? "") : "";
  });
  const report = computed(() => {
    const state = run();
    return state.kind === "finished" ? state.report : null;
  });
  const fraction = computed(() => {
    const p = progress();
    if (p?.phase === "done") return 1;
    return p?.total ? Math.min(1, p.processed / p.total) : null;
  });
  effect(() => {
    const kind = statusKind();
    if (kind === "idle") win.set({ progress: null });
    else if (kind === "running" && fraction() === null)
      win.set({ progress: { state: "indeterminate" } });
    else
      win.set({
        progress: {
          value: fraction() ?? 0,
          state: kind === "error" ? "error" : kind === "cancelled" ? "paused" : "normal",
        },
      });
  });

  function log(message: string) {
    logs.update((lines) => [...lines.slice(-99), `[${formatTimestamp()}] ${message}`]);
  }

  let generation = 0;
  async function start(settings: BatchSettings) {
    if (run().kind !== "idle") return;
    const id = ++generation;
    run.set({ kind: "running", snapshot: null, stopping: false });
    const c = getCopy();
    log(
      c.startLog(
        settings.inputSources.length,
        settings.quality,
        settings.concurrency,
        outputFormatLabel(settings.outputFormat, c),
      ),
    );
    log(c.scanningInput);
    try {
      const result = await startBatch(settings, (snapshot) => {
        const state = run();
        if (state.kind === "running" && id === generation) run.set({ ...state, snapshot });
      });
      run.set({ kind: "finished", report: result });
      log(statusMessage());
      if (result.failures.length) log(getCopy().failureListUpdated(result.failures.length));
    } catch (err) {
      run.set({ kind: "error", message: err instanceof Error ? err.message : String(err) });
      log(getCopy().startFailedLog(statusMessage()));
    }
  }

  function stop() {
    const state = run();
    if (state.kind !== "running" || state.stopping) return;
    run.set({ ...state, stopping: true });
    cancelBatch();
    log(getCopy().stoppingMessage);
  }

  function reset() {
    if (running()) return;
    run.set({ kind: "idle" });
    logs.set([]);
  }

  return {
    start,
    stop,
    reset,
    running,
    statusKind,
    statusTitle,
    statusMessage,
    currentFile,
    progress,
    fraction,
    logs,
    failures: () => report()?.failures ?? [],
    warnings: () => report()?.warnings ?? [],
  };
}
