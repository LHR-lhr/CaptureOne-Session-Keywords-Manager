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
      <ThemeSelect />
      {path && (
        <button className={styles.secondary} disabled={busy} onClick={onRescan}>
          <RefreshCw size={15} />
          {t("scan.reScan")}
        </button>
      )}
      <button className={styles.primary} disabled={busy} onClick={onSelect}>
        <FolderOpen size={16} />
        {t("scan.selectPath")}
      </button>
    </header>
  );
}
