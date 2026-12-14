import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { InitResult, KeywordReport, ScanResult } from "../types";

const emptyReport: KeywordReport = { sessions: [], keywords: [] };

function errorCode(error: unknown) {
  if (
    typeof error === "object" &&
    error &&
    "code" in error &&
    typeof error.code === "string"
  ) {
    return error.code;
  }
  return "UNKNOWN";
}

export function useKeywordLibrary() {
  const [ready, setReady] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [revision, setRevision] = useState(0);
  const [lastPath, setLastPath] = useState<string | null>(null);
  const [recovered, setRecovered] = useState(false);
  const [report, setReport] = useState<KeywordReport>(emptyReport);
  const [busy, setBusy] = useState<"scan" | "clear" | null>(null);
  const [loadingReport, setLoadingReport] = useState(true);
  const [error, setError] = useState<{
    code: string;
    retryRead: boolean;
  } | null>(null);
  const [progress, setProgress] = useState(0);
  const [summary, setSummary] = useState<ScanResult | null>(null);
  const writing = useRef(false);

  useEffect(() => {
    let active = true;
    invoke<InitResult>("initialize")
      .then((initial) => {
        if (!active) return;
        setLastPath(initial.last_path);
        setRecovered(initial.recovered);
        setReady(true);
      })
      .catch((reason) => {
        if (active) setError({ code: errorCode(reason), retryRead: true });
      });
    return () => {
      active = false;
    };
  }, [attempt]);

  useEffect(() => {
    if (!ready) return;
    let active = true;
    setLoadingReport(true);
    invoke<KeywordReport>("get_keyword_report")
      .then((result) => {
        if (active) setReport(result);
      })
      .catch((reason) => {
        if (active) setError({ code: errorCode(reason), retryRead: true });
      })
      .finally(() => {
        if (active) setLoadingReport(false);
      });
    return () => {
      active = false;
    };
  }, [ready, revision]);

  useEffect(() => {
    if (busy !== "scan") return;
    let active = true;
    const timer = window.setInterval(() => {
      invoke<{ examined: number }>("get_scan_progress")
        .then((value) => {
          if (active) setProgress(value.examined);
        })
        .catch(() => {
          /* The scan command reports its own terminal error. */
        });
    }, 250);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [busy]);

  const mutate = useCallback(
    async (kind: NonNullable<typeof busy>, change: () => Promise<void>) => {
      if (writing.current) return false;
      writing.current = true;
      setBusy(kind);
      setError(null);
      try {
        await change();
        setRevision((previous) => previous + 1);
        setRecovered(false);
        return true;
      } catch (reason) {
        setError({ code: errorCode(reason), retryRead: false });
        return false;
      } finally {
        writing.current = false;
        setBusy(null);
      }
    },
    [],
  );

  async function scan(path: string, force: boolean) {
    setProgress(0);
    setSummary(null);
    return mutate("scan", async () => {
      const result = await invoke<ScanResult>("scan_path", {
        path,
        forceRefresh: force,
      });
      setSummary(result);
      if (path !== lastPath) {
        // Keep the previous directory's totals out of the new overview.
        setReport(emptyReport);
        setLoadingReport(true);
      }
      setLastPath(path);
    });
  }

  async function chooseFolder(title: string) {
    try {
      return await invoke<string | null>("select_folder", {
        dialogTitle: title,
      });
    } catch (reason) {
      setError({ code: errorCode(reason), retryRead: false });
      return null;
    }
  }

  function clear() {
    return mutate("clear", async () => {
      await invoke("clear_all_data");
      setLastPath(null);
      setSummary(null);
      setReport(emptyReport);
    });
  }

  function acknowledgeError() {
    setError(null);
    if (!error?.retryRead) return;
    if (ready) setRevision((previous) => previous + 1);
    else setAttempt((previous) => previous + 1);
  }

  async function cancel() {
    try {
      await invoke("cancel_scan");
    } catch (reason) {
      setError({ code: errorCode(reason), retryRead: false });
    }
  }

  return {
    ready,
    busy,
    loadingReport,
    error,
    recovered,
    lastPath,
    report,
    summary,
    progress,
    scan,
    clear,
    cancel,
    chooseFolder,
    acknowledgeError,
  };
}
