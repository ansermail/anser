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
const trackMainWindow =
  isTauri() &&
  label === "main" &&
  document.documentElement.dataset.platform === "macos";
function MainWindowReady() {
  React.useLayoutEffect(() => {
    if (trackMainWindow) {
      void invoke("main_window_ready").catch(console.error);
    }
  }, []);
  React.useEffect(() => {
    if (!trackMainWindow) return;
    let live = true;
    let frame = 0;
    const subscription = getCurrentWebviewWindow()
      .listen<number>("anser-main-window-resumed", ({ payload: id }) => {
        if (!live) return;
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => {
            void invoke("main_window_frame_sample", { id }).catch(
              console.error,
            );
          });
        });
      })
      .catch(console.error);
    return () => {
      live = false;
      cancelAnimationFrame(frame);
      void subscription.then((unlisten) => unlisten?.()).catch(console.error);
    };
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
