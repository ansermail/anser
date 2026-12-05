import React from "react";
import ReactDOM from "react-dom/client";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import App from "./App";
import { AppErrorBoundary } from "./components/app-error-boundary";
import { ExternalMailWindow } from "./components/external-mail-window";
import "./index.css";
import { isLinux, isWindows } from "./lib/platform";
import { initializeAppearance } from "./lib/theme";
import { installBackspaceGuard, trackPointerFocus } from "./lib/webview-keys";
document.documentElement.dataset.platform = isLinux()
  ? "linux"
  : isWindows()
    ? "windows"
    : "macos";
document.documentElement.dataset.desktop = String(isTauri());
installBackspaceGuard();
trackPointerFocus(document);
initializeAppearance();
const label = isTauri() ? getCurrentWebviewWindow().label : "main";
function MainWindowReady() {
  React.useLayoutEffect(() => {
    if (
      isTauri() &&
      label === "main" &&
      document.documentElement.dataset.platform === "macos"
    ) {
      void invoke("main_window_ready").catch(console.error);
    }
  }, []);
  return null;
}
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <AppErrorBoundary>
      {label?.startsWith("external-mail-") ? <ExternalMailWindow /> : <App />}
    </AppErrorBoundary>
    <MainWindowReady />
  </React.StrictMode>,
);
