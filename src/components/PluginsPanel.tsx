import { useEffect, useState } from "react";
import { Blocks, FolderOpen } from "lucide-react";
import type { PluginInfo } from "../types";
import { api } from "../lib/tauri";
import { useI18n } from "../lib/i18n";
import { CorbelSwitch } from "./SettingsView";

const OS_LABELS: Record<string, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
};

/** Settings → Plugins: optional launcher integrations, all off by default. */
export function PluginsPanel({ onPluginsChanged }: { onPluginsChanged: () => void }) {
  const { pick } = useI18n();
  const [plugins, setPlugins] = useState<PluginInfo[] | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api
      .getPlugins()
      .then(setPlugins)
      .catch((err) => setError(String(err)));
  }, []);

  const toggle = async (plugin: PluginInfo, enabled: boolean) => {
    setBusyId(plugin.id);
    setError(null);
    try {
      setPlugins(await api.setPluginEnabled(plugin.id, enabled));
      onPluginsChanged();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusyId(null);
    }
  };

  const statusLine = (p: PluginInfo): string => {
    if (!p.supported) {
      const oses = p.platforms.map((os) => OS_LABELS[os] ?? os).join(", ");
      return pick(
        `Indisponible sur ce système (${oses} uniquement)`,
        `Not available on this system (${oses} only)`,
        `No disponible en este sistema (solo ${oses})`,
        `Auf diesem System nicht verfügbar (nur ${oses})`,
        `Niedostępne w tym systemie (tylko ${oses})`
      );
    }
    if (!p.detected) {
      return pick(
        "Launcher non détecté sur ce PC",
        "Launcher not detected on this PC",
        "Launcher no detectado en este PC",
        "Launcher auf diesem PC nicht gefunden",
        "Nie wykryto launchera na tym komputerze"
      );
    }
    if (!p.enabled) {
      return pick(
        "Détecté · désactivé",
        "Detected · disabled",
        "Detectado · desactivado",
        "Erkannt · deaktiviert",
        "Wykryto · wyłączony"
      );
    }
    const n = p.instance_count;
    return pick(
      `${n} instance(s) ajoutée(s) à la bibliothèque`,
      `${n} instance(s) added to the library`,
      `${n} instancia(s) añadida(s) a la biblioteca`,
      `${n} Instanz(en) zur Bibliothek hinzugefügt`,
      `Dodane do biblioteki instancje: ${n}`
    );
  };

  return (
    <div className="flex flex-col gap-6">
      <div className="rounded-2xl bg-white/[0.05] p-5 flex items-start gap-4">
        <div className="w-10 h-10 rounded-xl bg-white/[0.08] flex items-center justify-center shrink-0">
          <Blocks className="w-5 h-5 text-white/80" strokeWidth={1.75} />
        </div>
        <div>
          <div className="text-sm font-semibold text-white">
            {pick("Plugins optionnels", "Optional plugins", "Plugins opcionales", "Optionale Plugins", "Opcjonalne pluginy")}
          </div>
          <div className="text-xs text-white/50 mt-0.5 max-w-2xl">
            {pick(
              "Chaque plugin ajoute les jeux d'un autre launcher à votre bibliothèque. Tous sont désactivés par défaut : activez seulement ceux que vous utilisez.",
              "Each plugin adds games from another launcher to your library. All are off by default: turn on only the ones you use.",
              "Cada plugin añade a tu biblioteca los juegos de otro launcher. Todos vienen desactivados: activa solo los que uses.",
              "Jedes Plugin fügt Spiele aus einem anderen Launcher zu deiner Bibliothek hinzu. Alle sind standardmäßig aus: aktiviere nur die, die du nutzt.",
              "Każdy plugin dodaje do biblioteki gry z innego launchera. Wszystkie są domyślnie wyłączone: włącz tylko te, których używasz."
            )}
          </div>
        </div>
      </div>

      <div className="rounded-2xl bg-white/[0.05] p-5 flex flex-col gap-5">
        <div className="text-xs font-medium text-white/45 uppercase tracking-wider">
          Minecraft
        </div>

        {plugins === null && !error && (
          <div className="text-xs text-white/45">
            {pick("Chargement...", "Loading...", "Cargando...", "Wird geladen...", "Wczytywanie...")}
          </div>
        )}

        {plugins
          ?.filter((p) => p.category === "minecraft")
          .map((p, idx) => (
            <div
              key={p.id}
              className={`flex items-start justify-between gap-4 ${
                idx > 0 ? "border-t border-white/10 pt-5" : ""
              } ${p.supported ? "" : "opacity-55"}`}
            >
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-sm font-semibold text-white">{p.name}</span>
                  {p.platforms.map((os) => (
                    <span
                      key={os}
                      className="px-2 py-0.5 rounded-full bg-white/[0.08] text-[10px] font-medium text-white/60"
                    >
                      {OS_LABELS[os] ?? os}
                    </span>
                  ))}
                </div>
                <div className="text-xs text-white/50 mt-1">{statusLine(p)}</div>
                {p.supported && p.detected && p.data_path && (
                  <div className="flex items-center gap-1.5 text-[11px] text-white/35 mt-1 truncate">
                    <FolderOpen className="w-3 h-3 shrink-0" />
                    <span className="truncate">{p.data_path}</span>
                  </div>
                )}
                {p.supported && (
                  <div className="text-[11px] text-white/40 mt-1.5 max-w-xl">
                    {p.direct_launch
                      ? pick(
                          "GRAJ lance directement l'instance. Le temps de jeu est suivi automatiquement.",
                          "PLAY starts the instance directly. Playtime is tracked automatically.",
                          "JUGAR inicia la instancia directamente. El tiempo de juego se registra automáticamente.",
                          "SPIELEN startet die Instanz direkt. Die Spielzeit wird automatisch erfasst.",
                          "GRAJ uruchamia instancję bezpośrednio. Czas gry jest liczony automatycznie."
                        )
                      : pick(
                          "JOUER ouvre le launcher : démarrez l'instance depuis celui-ci. Le temps de jeu est suivi automatiquement.",
                          "PLAY opens the launcher: start the instance from there. Playtime is tracked automatically.",
                          "JUGAR abre el launcher: inicia la instancia desde allí. El tiempo de juego se registra automáticamente.",
                          "SPIELEN öffnet den Launcher: starte die Instanz dort. Die Spielzeit wird automatisch erfasst.",
                          "GRAJ otwiera launcher: uruchom w nim instancję. Czas gry jest liczony automatycznie."
                        )}
                  </div>
                )}
              </div>
              {p.supported && (
                <div className={busyId === p.id ? "pointer-events-none opacity-60" : ""}>
                  <CorbelSwitch
                    on={p.enabled}
                    label={p.name}
                    onChange={(next) => void toggle(p, next)}
                  />
                </div>
              )}
            </div>
          ))}

        {error && <p className="text-xs text-amber-300">{error}</p>}
      </div>
    </div>
  );
}
