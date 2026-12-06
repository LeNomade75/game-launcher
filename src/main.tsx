import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ScreenOverlay } from "./components/ScreenOverlay";
import "./index.css";

const isOverlay =
  new URLSearchParams(window.location.search).get("overlay") === "1";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isOverlay ? <ScreenOverlay /> : <App />}
  </React.StrictMode>
);
