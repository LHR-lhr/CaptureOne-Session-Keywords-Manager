import { Aperture, FolderOpen, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { ThemeSelect } from "./ThemeSelect";
import styles from "./toolbar.module.scss";

interface ToolbarProps {
  busy: boolean;
  path: string | null;
  onSelect: () => void;
  onRescan: () => void;
}

export function Toolbar({ busy, path, onSelect, onRescan }: ToolbarProps) {
  const { t } = useTranslation();
  return (
    <header className={styles.toolbar}>
      <div className={styles.brandIcon}>
        <Aperture size={25} aria-hidden />
      </div>
      <div className={styles.identity}>
        <strong>{t("app.title")}</strong>
        <span title={path ?? undefined}>{path ?? "Capture One"}</span>
      </div>
      <div className={styles.actions}>
        <ThemeSelect />
        {path && (
          <button
            className={styles.secondary}
            disabled={busy}
            onClick={onRescan}
            aria-label={t("scan.reScan")}
            title={t("scan.reScan")}
          >
            <RefreshCw size={15} aria-hidden />
            <span>{t("scan.reScan")}</span>
          </button>
        )}
        <button className={styles.primary} disabled={busy} onClick={onSelect}>
          <FolderOpen size={16} aria-hidden />
          {t("scan.selectPath")}
        </button>
      </div>
    </header>
  );
}
