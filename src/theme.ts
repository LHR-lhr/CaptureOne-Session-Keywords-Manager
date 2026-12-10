import { setTheme } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

export const themeOptions = ["system", "light", "dark"] as const;
export type ThemePreference = (typeof themeOptions)[number];
const storageKey = "appearance.theme";

export function parseTheme(value: unknown): ThemePreference {
  return value === "light" || value === "dark" ? value : "system";
}

export function readThemePreference(): ThemePreference {
  try {
    return parseTheme(localStorage.getItem(storageKey));
  } catch {
    return "system";
  }
}

export function applyTheme(preference: ThemePreference) {
  document.documentElement.dataset.theme = preference;
  if (isTauri()) {
    // null releases the native appearance override so future OS changes reach the webview.
    void setTheme(preference === "system" ? null : preference).catch((error) =>
      console.warn("Could not apply the native window theme", error),
    );
  }
}

export function saveThemePreference(preference: ThemePreference) {
  applyTheme(preference);
  try {
    localStorage.setItem(storageKey, preference);
  } catch {
    // The selected appearance still applies for this session when storage is unavailable.
  }
}
