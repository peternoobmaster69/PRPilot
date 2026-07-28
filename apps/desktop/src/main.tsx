import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { error as logError, info as logInfo } from "@tauri-apps/plugin-log";
import App from "./App";
import "./styles.css";

const isTauri = "__TAURI_INTERNALS__" in window;
if (isTauri) {
  void logInfo("PRPilot frontend started");
  window.addEventListener("error", (event) => {
    void logError(`Unhandled frontend error: ${event.message}`).catch(() => undefined);
  });
  window.addEventListener("unhandledrejection", (event) => {
    const message = event.reason instanceof Error ? event.reason.message : String(event.reason);
    void logError(`Unhandled frontend promise rejection: ${message}`).catch(() => undefined);
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
