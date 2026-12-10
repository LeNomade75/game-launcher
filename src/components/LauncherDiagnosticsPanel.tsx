import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Check, Copy, Download, RefreshCw, X } from "lucide-react";
import { api, type LauncherDiagnostics } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

export function LauncherDiagnosticsPanel() {
  const { pick } = useI18n();
  const [diag, setDiag] = useState<LauncherDiagnostics | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState("");

  const run = async () => {
    setBusy(true);
    setMsg("");
    try {
      setDiag(await api.getLauncherDiagnostics());
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!diag) return;
    try {
      await navigator.clipboard.writeText(diag.text);
      setMsg(pick("Copié", "Copied", "Copiado", "Kopiert", "Skopiowano"));
    } catch (e) {
      setMsg(String(e));
    }
  };

  const exportFile = async () => {
    try {
      const path = await save({
        defaultPath: "kuro-launcher-report.txt",
        filters: [{ name: "Text", extensions: ["txt"] }],
      });
      if (!path) return;
      await api.exportLauncherDiagnostics(path);
      setMsg(pick("Exporté", "Exported", "Exportado", "Exportiert", "Wyeksportowano"));
    } catch (e) {
      setMsg(String(e));
    }
  };

  const btn =
    "inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-white/[0.08] hover:bg-white/[0.15] text-xs font-semibold text-white transition disabled:opacity-40";

  return (
    <div className="border-t border-white/10 pt-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0">
          <div className="text-sm font-semibold text-white">
            {pick(
              "Diagnostic des launchers",
              "Launcher diagnostics",
              "Diagnóstico de launchers",
              "Launcher-Diagnose",
              "Diagnostyka launcherów"
            )}
          </div>
          <div className="text-xs text-white/55 mt-0.5">
            {pick(
              "Liste ce qui est détecté ou non et où c'est cherché. Les données personnelles sont masquées à l'export.",
              "Lists what is detected or not and where it was checked. Personal data is masked on export.",
              "Muestra qué se detecta y dónde se busca. Los datos personales se ocultan al exportar.",
              "Zeigt, was erkannt wird und wo gesucht wurde. Persönliche Daten werden beim Export maskiert.",
              "Pokazuje, co wykryto i gdzie szukano. Dane osobowe są maskowane przy eksporcie."
            )}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button type="button" className={btn} disabled={busy} onClick={() => void run()}>
            <RefreshCw className={`w-3.5 h-3.5 ${busy ? "animate-spin" : ""}`} />
            {pick("Vérifier", "Check", "Comprobar", "Prüfen", "Sprawdź")}
          </button>
          <button type="button" className={btn} disabled={!diag} onClick={() => void copy()}>
            <Copy className="w-3.5 h-3.5" />
            {pick("Copier", "Copy", "Copiar", "Kopieren", "Kopiuj")}
          </button>
          <button type="button" className={btn} disabled={!diag} onClick={() => void exportFile()}>
            <Download className="w-3.5 h-3.5" />
            {pick("Exporter", "Export", "Exportar", "Exportieren", "Eksportuj")}
          </button>
        </div>
      </div>
      {msg && <div className="text-xs text-white/60">{msg}</div>}
      {diag && (
        <div className="space-y-2">
          {diag.report.launchers.map((l) => (
            <details key={l.id} className="rounded-xl bg-white/[0.04] px-3 py-2">
              <summary className="flex items-center gap-2 cursor-pointer text-xs text-white">
                {l.detected ? (
                  <Check className="w-3.5 h-3.5 text-emerald-400" />
                ) : (
                  <X className="w-3.5 h-3.5 text-white/40" />
                )}
                <span className="font-semibold">{l.name}</span>
                <span className="text-white/50">
                  {!l.supported
                    ? pick("Non pris en charge", "Not supported", "No compatible", "Nicht unterstützt", "Nieobsługiwane")
                    : `${l.games} ${pick("jeux", "games", "juegos", "Spiele", "gier")}`}
                </span>
              </summary>
              <div className="mt-2 space-y-1 text-[11px] text-white/60 break-all">
                {l.hint && <div className="text-amber-300/80">{l.hint}</div>}
                {l.probes.map((p, i) => (
                  <div key={i}>
                    <span className={p.found ? "text-emerald-400" : "text-white/35"}>
                      {p.found ? "✓" : "✗"}
                    </span>{" "}
                    {p.target}
                  </div>
                ))}
              </div>
            </details>
          ))}
        </div>
      )}
    </div>
  );
}
