import React from "react";
import ReactDOM from "react-dom/client";
import "./i18n";
import App from "./App";
import { applyTheme, readThemePreference } from "./theme";
import "./styles/theme.scss";

applyTheme(readThemePreference());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
