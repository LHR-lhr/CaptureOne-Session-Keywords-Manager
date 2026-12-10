import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Info } from "lucide-react";
import { Toolbar } from "./components";
import { LibraryExplorer } from "./components/LibraryExplorer";
import { useKeywordLibrary } from "./hooks/useKeywordLibrary";
import styles from "./App.module.scss";

export default function App() {
  const { t } = useTranslation();
  const library = useKeywordLibrary();
  const { report, lastPath, busy } = library;
  const [pendingRoot, setPendingRoot] = useState<string | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);

  async function scan(path: string) {
    setPendingRoot(null);
    setConfirmClear(false);
    await library.scan(path, false);
  }

  async function choose() {
    const path = await library.chooseFolder(t("dialog.selectPhotoRoot"));
    if (!path) return;
    setConfirmClear(false);
    if (lastPath && path !== lastPath) setPendingRoot(path);
    else await scan(path);
  }

  const errorNotice = library.error && (
    <div role="alert" className={styles.error}>
      <Info size={16} />
      <span>{t("error." + library.error.code)}</span>
      <button onClick={library.acknowledgeError}>
        {t(library.error.retryRead ? "app.retry" : "app.dismiss")}
      </button>
    </div>
  );

  if (!library.ready)
    return (
      <main className={styles.startup}>{errorNotice || t("app.loading")}</main>
    );
  return (
    <main className={styles.app}>
      <Toolbar
        path={lastPath}
        busy={!!busy}
        onSelect={choose}
        onRescan={() => lastPath && scan(lastPath)}
      />
      <div className={styles.notices}>
        {errorNotice}
        {library.recovered && <div role="status">{t("app.recovered")}</div>}
        {pendingRoot && (
          <div role="group" aria-label={t("scan.switchRoot")}>
            <span>
              {t("scan.switchRoot")} {pendingRoot}
            </span>
            <button disabled={!!busy} onClick={() => scan(pendingRoot)}>
              {t("scan.selectPath")}
            </button>
            <button onClick={() => setPendingRoot(null)}>
              {t("app.cancel")}
            </button>
          </div>
        )}
        {confirmClear && (
          <div role="group" aria-label={t("app.clear")}>
            <span>{t("app.confirmClear")}</span>
            <button
              disabled={!!busy}
              onClick={async () => {
                if (await library.clear()) setConfirmClear(false);
              }}
            >
              {t("app.clear")}
            </button>
            <button onClick={() => setConfirmClear(false)}>
              {t("app.cancel")}
            </button>
          </div>
        )}
        {busy === "scan" && (
          <div role="status">
            <span>{t("scan.progress", { count: library.progress })}</span>
            <button onClick={library.cancel}>{t("app.cancel")}</button>
          </div>
        )}
        {library.summary && (
          <div role="status">
            {t("scan.summary", { ...library.summary })}
            {library.summary.failed_files > 0 &&
              " " + t("scan.failures", { count: library.summary.failed_files })}
          </div>
        )}
      </div>
      <LibraryExplorer
        key={lastPath}
        report={report}
        root={lastPath}
        loading={library.loadingReport}
        busy={!!busy}
        onClear={() => {
          setPendingRoot(null);
          setConfirmClear(true);
        }}
      />
    </main>
  );
}
