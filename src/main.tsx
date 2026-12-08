import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ScreenOverlay } from "./components/ScreenOverlay";
import { preloadPlatformInfo } from "./lib/platformInfo";
import { installGlobalErrorLogging } from "./lib/debug";
import "./index.css";

installGlobalErrorLogging();

const isOverlay =
  new URLSearchParams(window.location.search).get("overlay") === "1";

// Capabilities are resolved before the first paint so platform-gated buttons never flicker in
void (isOverlay ? Promise.resolve(null) : preloadPlatformInfo()).then(() => {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      {isOverlay ? <ScreenOverlay /> : <App />}
    </React.StrictMode>
  );
});
