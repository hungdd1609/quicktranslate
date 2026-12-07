import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getWindowLabel } from "./lib/ipc";
import { FloatingBar } from "./windows/FloatingBar/FloatingBar";
import { SelectionTooltip } from "./windows/SelectionTooltip/SelectionTooltip";
import { SettingsWindow } from "./windows/Settings/SettingsWindow";
import "./styles/global.css";

const windowLabel = getWindowLabel();
document.documentElement.dataset.window = windowLabel;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {windowLabel === "settings" ? (
      <SettingsWindow />
    ) : windowLabel === "selection-tooltip" ? (
      <SelectionTooltip />
    ) : (
      <FloatingBar />
    )}
  </StrictMode>
);
