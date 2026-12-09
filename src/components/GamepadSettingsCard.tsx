import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Gamepad2 } from "lucide-react";
import { api } from "../lib/tauri";
import { useI18n } from "../lib/i18n";
import { CorbelSwitch } from "./SettingsView";

/** Settings → System: controller navigation toggles and live connection status. */
export function GamepadSettingsCard({
  enabled,
  homeShortcut,
  onChange,
}: {
  enabled: boolean;
  homeShortcut: boolean;
  onChange: (enabled: boolean, homeShortcut: boolean) => Promise<void>;
}) {
  const { pick } = useI18n();
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    void api.getGamepadStatus().then(setConnected).catch(() => {});
    let disposed = false;
    let unlisten: (() => void) | null = null;
    void listen<boolean>("gamepad-connection", ({ payload }) => setConnected(payload)).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
          {pick("Manette", "Controller", "Mando", "Controller", "Kontroler")}
        </div>
        <span className="inline-flex items-center gap-1.5 text-[11px] text-white/55">
          <Gamepad2 className="w-3.5 h-3.5" strokeWidth={1.75} />
          <span className={`w-1.5 h-1.5 rounded-full ${connected ? "bg-emerald-400" : "bg-white/25"}`} />
          {connected
            ? pick("Manette connectée", "Controller connected", "Mando conectado", "Controller verbunden", "Kontroler podłączony")
            : pick("Aucune manette", "No controller", "Sin mando", "Kein Controller", "Brak kontrolera")}
        </span>
      </div>

      <div className="flex items-center justify-between gap-4">
        <div>
          <div className="text-sm font-semibold text-white">
            {pick(
              "Navigation à la manette",
              "Controller navigation",
              "Navegación con mando",
              "Controller-Navigation",
              "Nawigacja kontrolerem"
            )}
          </div>
          <div className="text-xs text-white/50 mt-0.5 max-w-xl">
            {pick(
              "Croix / stick : se déplacer · A : valider · B : retour · Y : favori · X : jouer · LB/RB : onglets · Menu : paramètres. Actif seulement quand Kuro est au premier plan.",
              "D-pad / stick: move · A: select · B: back · Y: favorite · X: play · LB/RB: tabs · Menu: settings. Only active while Kuro is in focus.",
              "Cruceta / stick: moverse · A: aceptar · B: atrás · Y: favorito · X: jugar · LB/RB: pestañas · Menú: ajustes. Solo activo con Kuro en primer plano.",
              "Steuerkreuz / Stick: bewegen · A: auswählen · B: zurück · Y: Favorit · X: spielen · LB/RB: Tabs · Menü: Einstellungen. Nur aktiv, wenn Kuro im Vordergrund ist.",
              "Krzyżak / gałka: ruch · A: wybierz · B: wstecz · Y: ulubione · X: graj · LB/RB: zakładki · Menu: ustawienia. Działa tylko, gdy Kuro jest na pierwszym planie."
            )}
          </div>
        </div>
        <CorbelSwitch
          on={enabled}
          label={pick("Navigation à la manette", "Controller navigation", "Navegación con mando", "Controller-Navigation", "Nawigacja kontrolerem")}
          onChange={(next) => void onChange(next, homeShortcut)}
        />
      </div>

      <div className={`border-t border-white/10 pt-4 flex items-center justify-between gap-4 ${enabled ? "" : "opacity-50"}`}>
        <div>
          <div className="text-sm font-semibold text-white">
            {pick(
              "Ramener Kuro au premier plan",
              "Bring Kuro to the front",
              "Traer Kuro al frente",
              "Kuro in den Vordergrund holen",
              "Przywołaj Kuro na pierwszy plan"
            )}
          </div>
          <div className="text-xs text-white/50 mt-0.5 max-w-xl">
            {pick(
              "Bouton Guide, ou Vue + Menu maintenus ensemble (les manettes Xbox sous Windows réservent le bouton Guide à la Game Bar).",
              "Guide button, or View + Menu held together (Xbox pads on Windows reserve Guide for the Game Bar).",
              "Botón Guía, o Vista + Menú a la vez (en Windows, los mandos Xbox reservan Guía para la Game Bar).",
              "Guide-Taste oder Ansicht + Menü gleichzeitig (Xbox-Controller unter Windows reservieren Guide für die Game Bar).",
              "Przycisk Guide albo Widok + Menu wciśnięte razem (w Windows pady Xbox rezerwują Guide dla Game Bar)."
            )}
          </div>
        </div>
        <CorbelSwitch
          on={homeShortcut}
          label={pick("Ramener Kuro au premier plan", "Bring Kuro to the front", "Traer Kuro al frente", "Kuro in den Vordergrund holen", "Przywołaj Kuro na pierwszy plan")}
          onChange={(next) => void onChange(enabled, next)}
        />
      </div>
    </div>
  );
}
