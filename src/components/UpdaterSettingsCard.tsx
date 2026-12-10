import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { RefreshCw } from "lucide-react";
import { useI18n } from "../lib/i18n";
import {
  checkForUpdates,
  installPendingUpdate,
  useUpdaterStatus,
} from "../lib/updater";
import { CorbelSwitch } from "./SettingsView";

/** Settings → System: silent auto-update toggle, current version and manual check. */
export function UpdaterSettingsCard({
  autoUpdate,
  onChange,
}: {
  autoUpdate: boolean;
  onChange: (next: boolean) => Promise<void>;
}) {
  const { pick } = useI18n();
  const status = useUpdaterStatus();
  const [version, setVersion] = useState("");

  useEffect(() => {
    void getVersion().then(setVersion).catch(() => {});
  }, []);

  const busy =
    status.phase === "checking" ||
    status.phase === "downloading" ||
    status.phase === "installing";

  const statusText = (() => {
    switch (status.phase) {
      case "checking":
        return pick("Recherche de mises à jour…", "Checking for updates…", "Buscando actualizaciones…", "Suche nach Updates…", "Sprawdzanie aktualizacji…");
      case "up-to-date":
        return pick("Kuro est à jour", "Kuro is up to date", "Kuro está actualizado", "Kuro ist aktuell", "Kuro jest aktualne");
      case "available":
        return pick(`Version ${status.version} disponible`, `Version ${status.version} available`, `Versión ${status.version} disponible`, `Version ${status.version} verfügbar`, `Dostępna wersja ${status.version}`);
      case "downloading": {
        const pct = status.progress !== undefined ? ` ${Math.round(status.progress * 100)}%` : "";
        return pick(`Téléchargement${pct}…`, `Downloading${pct}…`, `Descargando${pct}…`, `Herunterladen${pct}…`, `Pobieranie${pct}…`);
      }
      case "installing":
        return pick("Installation, Kuro va redémarrer…", "Installing, Kuro will restart…", "Instalando, Kuro se reiniciará…", "Installation, Kuro startet neu…", "Instalacja, Kuro uruchomi się ponownie…");
      case "error":
        return pick("Mise à jour impossible pour le moment", "Update unavailable right now", "Actualización no disponible ahora", "Update derzeit nicht möglich", "Aktualizacja jest teraz niedostępna");
      default:
        return "";
    }
  })();

  const handleCheck = async () => {
    try {
      await checkForUpdates();
    } catch {
      // Status already reflects the error
    }
  };

  return (
    <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
          {pick("Mises à jour", "Updates", "Actualizaciones", "Updates", "Aktualizacje")}
        </div>
        {version && <span className="text-[11px] text-white/55">Kuro v{version}</span>}
      </div>

      <div className="flex items-center justify-between gap-4">
        <div>
          <div className="text-sm font-semibold text-white">
            {pick(
              "Mise à jour automatique",
              "Automatic updates",
              "Actualizaciones automáticas",
              "Automatische Updates",
              "Automatyczne aktualizacje"
            )}
          </div>
          <div className="text-xs text-white/50 mt-0.5 max-w-xl">
            {pick(
              "Télécharge et installe les nouvelles versions en arrière-plan, sans fenêtre d'installation, puis Kuro redémarre tout seul. Jamais pendant une partie.",
              "Downloads and installs new versions in the background with no installer window, then Kuro restarts on its own. Never while you're playing.",
              "Descarga e instala las nuevas versiones en segundo plano, sin ventana de instalación, y Kuro se reinicia solo. Nunca durante una partida.",
              "Lädt neue Versionen im Hintergrund herunter und installiert sie ohne Installationsfenster, danach startet Kuro von selbst neu. Nie während des Spielens.",
              "Pobiera i instaluje nowe wersje w tle, bez okna instalatora, a potem Kuro samo się uruchamia ponownie. Nigdy w trakcie gry."
            )}
          </div>
        </div>
        <CorbelSwitch
          on={autoUpdate}
          label={pick("Mise à jour automatique", "Automatic updates", "Actualizaciones automáticas", "Automatische Updates", "Automatyczne aktualizacje")}
          onChange={(next) => void onChange(next)}
        />
      </div>

      <div className="border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-4">
        <div className="text-xs text-white/60 min-h-[1rem]">{statusText}</div>
        <div className="flex items-center gap-2">
          {status.phase === "available" && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void installPendingUpdate().catch(() => {})}
              className="h-8 px-3.5 rounded-full bg-white text-zinc-950 text-xs font-semibold hover:bg-zinc-100 transition disabled:opacity-60"
            >
              {pick("Installer maintenant", "Install now", "Instalar ahora", "Jetzt installieren", "Zainstaluj teraz")}
            </button>
          )}
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleCheck()}
            className="h-8 px-3.5 rounded-full bg-white/[0.08] text-white/80 text-xs font-semibold hover:bg-white/[0.14] hover:text-white transition disabled:opacity-60 inline-flex items-center gap-1.5"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${status.phase === "checking" ? "animate-spin" : ""}`} strokeWidth={1.75} />
            {pick("Vérifier maintenant", "Check now", "Comprobar ahora", "Jetzt prüfen", "Sprawdź teraz")}
          </button>
        </div>
      </div>
    </div>
  );
}
