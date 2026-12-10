import { useState } from "react";
import { ChevronDown, Monitor, Moon, Sun } from "lucide-react";
import { useTranslation } from "react-i18next";
import { parseTheme, saveThemePreference, themeOptions } from "../../theme";
import styles from "./toolbar.module.scss";

const icons = { system: Monitor, light: Sun, dark: Moon };

export function ThemeSelect() {
  const { t } = useTranslation();
  const [preference, setPreference] = useState(() =>
    parseTheme(document.documentElement.dataset.theme),
  );
  const Icon = icons[preference];

  return (
    <label className={styles.themeSelect} title={t("theme.label")}>
      <Icon size={15} aria-hidden />
      <select
        aria-label={t("theme.label")}
        value={preference}
        onChange={(event) => {
          const next = parseTheme(event.target.value);
          saveThemePreference(next);
          setPreference(next);
        }}
      >
        {themeOptions.map((option) => (
          <option value={option} key={option}>
            {t(`theme.${option}`)}
          </option>
        ))}
      </select>
      <ChevronDown size={12} aria-hidden />
    </label>
  );
}
