import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2, ChevronDown, CloudDownload, CloudUpload, ExternalLink,
  FolderOpen, HardDrive, RefreshCw, RotateCcw, Save, Search, ShieldCheck
} from "lucide-react";
import { api, type SaveManagerCommandResult, type SaveManagerStatus } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

type LudusaviGame = {
  name: string;
  decision?: string;
  filesCount: number;
  bytes: number;
  hasBackup: boolean;
  backupCount: number;
  latestBackup?: string;
};

function parseObject(raw: string): Record<string, any> {
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

function ActionButton({ children, onClick, disabled = false, secondary = false }: {
  children: ReactNode; onClick: () => void; disabled?: boolean; secondary?: boolean;
}) {
  return <button type="button" onClick={onClick} disabled={disabled}
    className={`inline-flex items-center justify-center gap-2 rounded-xl px-4 py-2.5 text-xs font-semibold transition disabled:cursor-not-allowed disabled:opacity-40 ${secondary ? "border border-white/10 bg-white/[0.045] text-white/80 hover:bg-white/[0.09]" : "bg-white text-zinc-950 hover:bg-zinc-200"}`}>
    {children}
  </button>;
}

function SectionHeading({ eyebrow, title, description }: { eyebrow: string; title: string; description: string }) {
  return <div className="flex flex-col gap-1">
    <div className="text-[10px] font-bold uppercase tracking-[0.18em] text-white/35">{eyebrow}</div>
    <h3 className="text-sm font-semibold text-white">{title}</h3>
    <p className="max-w-2xl text-xs leading-relaxed text-white/45">{description}</p>
  </div>;
}

export default function SaveManagerPanel() {
  const { pick } = useI18n();
  const [status, setStatus] = useState<SaveManagerStatus | null>(null);
  const [games, setGames] = useState<LudusaviGame[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [filter, setFilter] = useState("");
  const [sort, setSort] = useState<"name" | "status">("status");
  const [mode, setMode] = useState<"backup" | "restore">("backup");
  const [busy, setBusy] = useState(false);
  const [loadingGames, setLoadingGames] = useState(false);
  const [result, setResult] = useState<SaveManagerCommandResult | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [installingLudusavi, setInstallingLudusavi] = useState(false);
  const [installingLudusavi, setInstallingLudusavi] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setStatus(await api.saveManagerStatus());
      setNotice(null);
    } catch (error) {
      setNotice(String(error));
    }
  }, []);

  const loadGames = useCallback(async () => {
    setLoadingGames(true);
    setNotice(null);
    try {
      // Both inventories come from Ludusavi's own machine-readable CLI.
      const preview = await api.saveManagerRun("preview-backup");
      if (!preview.stdout.trim()) {
        throw new Error(preview.stderr || "Ludusavi n'a renvoyé aucune donnée JSON pour la prévisualisation.");
      }
      const previewData = parseObject(preview.stdout);
      if (!previewData.games || typeof previewData.games !== "object") {
        throw new Error(preview.stderr || "Format JSON Ludusavi inattendu : champ games absent.");
      }

      let backupsData: Record<string, any> = {};
      try {
        const backups = await api.saveManagerRun("backups");
        backupsData = parseObject(backups.stdout).games ?? {};
      } catch {
        // A game can still be displayed from the live preview if no backup inventory exists yet.
      }

      const rows: LudusaviGame[] = Object.entries(previewData.games as Record<string, any>).map(([name, data]) => {
        const files = data?.files && typeof data.files === "object" ? Object.values(data.files) as any[] : [];
        const backupEntries = Array.isArray(backupsData?.[name]?.backups) ? backupsData[name].backups : [];
        const bytes = files.reduce((total, file) => total + (Number(file?.bytes) || 0), 0);
        return {
          name,
          decision: typeof data?.decision === "string" ? data.decision : "Unknown",
          filesCount: files.length,
          bytes,
          hasBackup: backupEntries.length > 0,
          backupCount: backupEntries.length,
          latestBackup: backupEntries[0]?.when,
        };
      });
      rows.sort((a, b) => a.name.localeCompare(b.name));
      setGames(rows);
      setSelected([]);
      setResult(preview);
    } catch (error) {
      setNotice(String(error));
    } finally {
      setLoadingGames(false);
    }
  }, []);

  useEffect(() => { void refresh(); }, [refresh]);

  const installLudusavi = async () => {
    setInstallingLudusavi(true);
    setNotice(null);
    try {
      const next = await api.saveManagerInstallLudusavi();
      setStatus(next);
      setNotice(pick("Ludusavi est installé et son manifeste a été initialisé.", "Ludusavi is installed and its manifest has been initialized."));
    } catch (error) {
      setNotice(String(error));
      await refresh();
    } finally {
      setInstallingLudusavi(false);
    }
  };

  const installLudusavi = async () => {
    setInstallingLudusavi(true);
    setNotice(null);
    try {
      const next = await api.saveManagerInstallLudusavi();
      setStatus(next);
      setNotice(pick("Ludusavi est installé et son manifeste a été initialisé.", "Ludusavi is installed and its manifest has been initialized."));
    } catch (error) {
      setNotice(String(error));
      await refresh();
    } finally {
      setInstallingLudusavi(false);
    }
  };

  const chooseExecutable = async () => {
    const selectedPath = await open({ multiple: false, title: pick("Sélectionner l'exécutable Ludusavi", "Select the Ludusavi executable") });
    if (typeof selectedPath !== "string" || !selectedPath) return;
    setBusy(true);
    try {
      setStatus(await api.saveManagerSetLudusaviPath(selectedPath));
    } catch (error) { setNotice(String(error)); }
    finally { setBusy(false); }
  };

  const run = async (action: string, gameName?: string) => {
    if (!status?.ludusavi_path) {
      setNotice(pick("Sélectionnez d'abord l'exécutable Ludusavi.", "Select the Ludusavi executable first."));
      return;
    }
    if (action === "restore" && !window.confirm(pick(
      `Restaurer la sauvegarde de ${gameName || "tous les jeux"} ? Les fichiers de jeu concernés pourront être remplacés.`,
      `Restore the backup for ${gameName || "all games"}? Matching game files may be overwritten.`
    ))) return;
    if (action === "cloud-upload" && !window.confirm(pick("Envoyer les sauvegardes locales vers le cloud ? Les sauvegardes distantes correspondantes peuvent être remplacées.", "Upload local backups to the cloud? Matching remote backups may be overwritten."))) return;
    if (action === "cloud-download" && !window.confirm(pick("Télécharger les sauvegardes cloud ? Les sauvegardes locales correspondantes peuvent être remplacées.", "Download cloud backups? Matching local backups may be overwritten."))) return;

    setBusy(true);
    setNotice(null);
    try {
      const response = await api.saveManagerRun(action, gameName);
      setResult(response);
      if (!response.success) setNotice(response.stderr || pick("Ludusavi a renvoyé une erreur.", "Ludusavi returned an error."));

    } catch (error) { setNotice(String(error)); }
    finally { setBusy(false); }
  };

  const runSelectedModeAction = async () => {
    if (!selected.length) return;
    if (mode === "restore" && !window.confirm(pick(
      `Restaurer les sauvegardes de ${selected.length} jeu(x) sélectionné(s) ? Les fichiers correspondants pourront être remplacés.`,
      `Restore backups for ${selected.length} selected game(s)? Matching files may be overwritten.`
    ))) return;
    setBusy(true);
    setNotice(null);
    try {
      for (const name of selected) {
        const response = await api.saveManagerRun(mode, name);
        setResult(response);
        if (!response.success) throw new Error(`${name}: ${response.stderr || "Ludusavi command failed"}`);
      }
    } catch (error) { setNotice(String(error)); }
    finally { setBusy(false); }
  };

  const visibleGames = useMemo(() => {
    const query = filter.trim().toLocaleLowerCase();
    return games.filter(game => game.name.toLocaleLowerCase().includes(query))
      .sort((a, b) => sort === "name" ? a.name.localeCompare(b.name) : Number(b.hasBackup) - Number(a.hasBackup) || a.name.localeCompare(b.name));
  }, [games, filter, sort]);

  const allVisibleSelected = visibleGames.length > 0 && visibleGames.every(game => selected.includes(game.name));
  const toggleGame = (name: string) => setSelected(current => current.includes(name) ? current.filter(item => item !== name) : [...current, name]);
  const toggleAll = () => setSelected(current => allVisibleSelected
    ? current.filter(name => !visibleGames.some(game => game.name === name))
    : [...new Set([...current, ...visibleGames.map(game => game.name)])]);
  const formatBytes = (bytes: number) => bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(1)} Go` : bytes >= 1024 ** 2 ? `${Math.round(bytes / 1024 ** 2)} Mo` : bytes > 0 ? `${Math.round(bytes / 1024)} Ko` : "—";

  const available = !!status?.ludusavi_path;
  const output = result ? [result.stdout, result.stderr].filter(Boolean).join("\n\n") : "";

  return <div className="flex flex-col gap-5 pb-8">
    <section className="relative overflow-hidden rounded-3xl border border-white/[0.09] bg-gradient-to-br from-white/[0.09] via-white/[0.045] to-transparent p-5 sm:p-6">
      <div className="relative flex flex-col gap-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-4">
            <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl border border-white/10 bg-white/[0.08]"><Save className="h-6 w-6 text-white" /></div>
            <div><div className="mb-1 flex flex-wrap items-center gap-2"><h2 className="text-lg font-bold tracking-tight text-white">Save Manager</h2><span className="rounded-full border border-white/10 bg-black/20 px-2.5 py-1 text-[9px] font-bold uppercase tracking-wider text-white/45">Powered by Ludusavi</span></div>
              <p className="max-w-2xl text-xs leading-relaxed text-white/50">{pick("Retrouvez les jeux et leurs sauvegardes dans une liste interactive. Les informations et les opérations proviennent directement de Ludusavi.", "Browse games and their saves in an interactive list. Inventory and operations come directly from Ludusavi.")}</p>
            </div>
          </div>
          <div className="flex gap-2">
  
          </div>
        </div>
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5"><div className="mb-2 text-[10px] font-semibold uppercase tracking-wider text-white/40">Ludusavi</div><div className="flex items-center gap-2"><span className={`h-2 w-2 rounded-full ${available ? "bg-emerald-400" : "bg-amber-400"}`} /><span className="text-xs font-semibold text-white">{status?.ludusavi_version || pick("Non configuré", "Not configured")}</span></div></div>
          <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5"><div className="mb-2 text-[10px] font-semibold uppercase tracking-wider text-white/40">Jeux détectés</div><div className="text-xs font-semibold text-white">{loadingGames ? pick("Analyse en cours…", "Scanning…") : games.length}</div></div>
          <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5"><div className="mb-2 text-[10px] font-semibold uppercase tracking-wider text-white/40">Sauvegardes présentes</div><div className="text-xs font-semibold text-white">{games.filter(game => game.hasBackup).length}</div></div>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-white/[0.08] bg-black/20 p-4">
          <div className="min-w-0"><div className="break-all text-xs font-semibold text-white">{status?.ludusavi_path || pick("Aucun exécutable sélectionné", "No executable selected")}</div><div className="mt-1 text-[10px] text-white/35">{pick("Exécutable Ludusavi", "Ludusavi executable")}</div></div>
          <div className="flex flex-wrap gap-2"><ActionButton onClick={() => void installLudusavi()} disabled={busy || installingLudusavi}>{installingLudusavi ? <RefreshCw className="h-3.5 w-3.5 animate-spin" /> : <HardDrive className="h-3.5 w-3.5" />} {installingLudusavi ? pick("Installation…", "Installing…") : pick(available ? "Installer / réparer" : "Installer automatiquement", available ? "Install / repair" : "Install automatically")}</ActionButton><ActionButton secondary onClick={() => void chooseExecutable()} disabled={busy}><FolderOpen className="h-3.5 w-3.5" /> {pick("Choisir manuellement", "Choose manually")}</ActionButton><ActionButton secondary onClick={() => void api.saveManagerLaunchGui().catch(e => setNotice(String(e)))} disabled={!available || busy}><ExternalLink className="h-3.5 w-3.5" /> {pick("Interface officielle", "Official GUI")}</ActionButton></div>
        </div>
      </div>
    </section>

    <section className="rounded-3xl border border-white/[0.08] bg-white/[0.035] p-5 sm:p-6">
      <SectionHeading eyebrow="01 / Ludusavi" title={pick("Bibliothèque des sauvegardes", "Save library")} description={pick("Sélectionnez un ou plusieurs jeux pour lancer une sauvegarde. Chaque ligne affiche le statut détecté par Ludusavi et le nombre de sauvegardes disponibles.", "Select one or more games to back them up. Each row shows Ludusavi's detected status and the number of available backups.")} />
      <div className="mt-5 flex flex-col gap-3">
        <div className="flex flex-wrap gap-2">
          <button type="button" onClick={() => setMode("backup")} aria-pressed={mode === "backup"} className={`rounded-xl border px-5 py-2.5 text-[11px] font-bold uppercase tracking-wider transition ${mode === "backup" ? "border-violet-500 bg-violet-500/80 text-white" : "border-violet-500/70 bg-transparent text-white/75 hover:bg-violet-500/10"}`}>Backup mode</button>
          <button type="button" onClick={() => setMode("restore")} aria-pressed={mode === "restore"} className={`rounded-xl border px-5 py-2.5 text-[11px] font-bold uppercase tracking-wider transition ${mode === "restore" ? "border-violet-500 bg-violet-500/80 text-white" : "border-violet-500/70 bg-transparent text-white/75 hover:bg-violet-500/10"}`}>Restore mode</button>
        </div>
        <div className="flex flex-wrap gap-2">
          <ActionButton onClick={() => void loadGames()} disabled={!available || busy || loadingGames}><RefreshCw className={`h-3.5 w-3.5 ${loadingGames ? "animate-spin" : ""}`} /> Preview</ActionButton>
          <ActionButton onClick={() => void runSelectedModeAction()} disabled={!selected.length || busy}>{mode === "backup" ? <Save className="h-3.5 w-3.5" /> : <RotateCcw className="h-3.5 w-3.5" />}{mode === "backup" ? "Back up" : "Restore"} ({selected.length})</ActionButton>
          <div className="relative min-w-[180px] flex-1"><Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-white/30" /><input value={filter} onChange={e => setFilter(e.target.value)} placeholder={pick("Rechercher un jeu…", "Search games…")} className="h-10 w-full rounded-xl border border-white/10 bg-black/25 pl-9 pr-3 text-xs text-white outline-none placeholder:text-white/25 focus:border-white/30" /></div>
          <select value={sort} onChange={e => setSort(e.target.value as "name" | "status")} className="h-10 rounded-xl border border-white/10 bg-zinc-900 px-3 text-xs text-white"><option value="status">{pick("Trier : statut", "Sort: status")}</option><option value="name">{pick("Trier : nom", "Sort: name")}</option></select>
        </div>
        <div className="flex flex-wrap gap-2">
          <ActionButton secondary onClick={() => void run("backups")} disabled={!available || busy}>{pick("Lister les sauvegardes", "List backups")}</ActionButton>
          <ActionButton secondary onClick={() => void run("manifest-update")} disabled={!available || busy}><RefreshCw className="h-3.5 w-3.5" /> {pick("Actualiser le manifest", "Update manifest")}</ActionButton>
        </div>
      </div>
      <div className="mt-3 overflow-hidden rounded-2xl border border-white/[0.08]">
        <div className="flex items-center gap-3 border-b border-white/[0.08] bg-black/20 px-4 py-3 text-[10px] font-semibold uppercase tracking-wider text-white/40">
          <input type="checkbox" checked={allVisibleSelected} onChange={toggleAll} aria-label={pick("Tout sélectionner", "Select all")} className="h-4 w-4 accent-white" />
          <span className="flex-1">{pick("Jeu", "Game")}</span><span className="hidden sm:block">{pick("État", "Status")}</span><span className="w-24 text-right">{pick("Sauvegardes", "Backups")}</span><span className="w-20 text-right">{pick("Action", "Action")}</span>
        </div>
        {loadingGames && <div className="flex items-center gap-3 px-4 py-8 text-xs text-white/45"><RefreshCw className="h-4 w-4 animate-spin" /> {pick("Ludusavi analyse les jeux et les fichiers de sauvegarde…", "Ludusavi is scanning games and save files…")}</div>}
        {!loadingGames && visibleGames.length === 0 && <div className="px-4 py-8 text-center text-xs text-white/40">{games.length ? pick("Aucun jeu ne correspond à cette recherche.", "No games match this search.") : pick("Aucun résultat. Vérifiez Ludusavi puis actualisez la liste.", "No results. Check Ludusavi and refresh the list.")}</div>}
        {!loadingGames && visibleGames.map(game => <div key={game.name} className="flex items-center gap-3 border-b border-white/[0.06] px-4 py-3 last:border-0 transition hover:bg-white/[0.025]">
          <input type="checkbox" checked={selected.includes(game.name)} onChange={() => toggleGame(game.name)} aria-label={`Select ${game.name}`} className="h-4 w-4 accent-white" />
          <div className="min-w-0 flex-1"><div className="truncate text-xs font-semibold text-white">{game.name}</div><div className="mt-1 text-[10px] text-white/35">{game.filesCount} {pick("fichier(s) détecté(s)", "file(s) detected")} · {formatBytes(game.bytes)}</div></div>
          <div className="hidden sm:block w-28"><span className={`rounded-full px-2 py-1 text-[9px] font-semibold ${game.hasBackup ? "bg-emerald-400/10 text-emerald-300" : game.decision === "Ignored" ? "bg-white/[0.07] text-white/40" : "bg-amber-400/10 text-amber-200"}`}>{game.hasBackup ? pick("Sauvegardé", "Backed up") : game.decision === "Ignored" ? pick("Ignoré", "Ignored") : pick("À sauvegarder", "Not backed up")}</span></div>
          <div className="w-24 text-right text-xs tabular-nums text-white/65">{game.backupCount ? game.backupCount : "—"}</div>
          <div className="flex w-20 justify-end gap-1"><button type="button" title={pick("Sauvegarder ce jeu", "Back up this game")} onClick={() => void run("backup", game.name)} disabled={busy} className="flex h-8 w-8 items-center justify-center rounded-lg bg-white/[0.08] text-white/75 transition hover:bg-white/[0.16] disabled:opacity-40"><Save className="h-3.5 w-3.5" /></button>{game.hasBackup && <button type="button" title={pick("Restaurer ce jeu", "Restore this game")} onClick={() => void run("restore", game.name)} disabled={busy} className="flex h-8 w-8 items-center justify-center rounded-lg bg-white/[0.08] text-white/75 transition hover:bg-white/[0.16] disabled:opacity-40"><RotateCcw className="h-3.5 w-3.5" /></button>}</div>
        </div>)}
      </div>
      <p className="mt-3 text-[10px] leading-relaxed text-white/35">{pick("La prévisualisation interroge le moteur Ludusavi et peut prendre un moment selon le nombre de jeux et de disques à analyser.", "The preview queries the Ludusavi engine and may take a while depending on the number of games and drives to scan.")}</p>
    </section>

    <section className="rounded-3xl border border-white/[0.08] bg-white/[0.035] p-5 sm:p-6">
      <SectionHeading eyebrow="02 / Cloud" title={pick("Synchronisation cloud", "Cloud sync")} description={pick("Le cloud reste géré par Ludusavi et Rclone. Configurez votre fournisseur dans l'interface officielle avant de synchroniser.", "Cloud is still handled by Ludusavi and Rclone. Configure your provider in the official GUI before syncing.")} />
      <div className="mt-4 flex flex-wrap gap-2"><ActionButton onClick={() => void run("cloud-upload")} disabled={!available || busy}><CloudUpload className="h-3.5 w-3.5" /> {pick("Envoyer vers le cloud", "Upload to cloud")}</ActionButton><ActionButton secondary onClick={() => void run("cloud-download")} disabled={!available || busy}><CloudDownload className="h-3.5 w-3.5" /> {pick("Récupérer du cloud", "Download from cloud")}</ActionButton></div>
      <div className="mt-3 flex items-center gap-2 text-[10px] text-white/40"><ShieldCheck className="h-3.5 w-3.5" /> Rclone · {status?.rclone_version || pick("Non détecté dans le PATH", "Not detected on PATH")}</div>
    </section>

    {notice && <div role="alert" className="rounded-2xl border border-amber-400/20 bg-amber-400/[0.07] px-4 py-3 text-xs text-amber-200">{notice}</div>}
    {(result || busy) && <details className="group overflow-hidden rounded-2xl border border-white/10 bg-black/25" open={!!(result && !result.success)}>
      <summary className="flex cursor-pointer list-none items-center justify-between gap-3 px-4 py-3.5 text-xs font-semibold text-white/80 [&::-webkit-details-marker]:hidden"><span className="flex items-center gap-2">{result?.success ? <CheckCircle2 className="h-4 w-4 text-emerald-300" /> : <HardDrive className="h-4 w-4 text-white/50" />}{busy ? pick("Exécution en cours…", "Running…") : result?.success ? pick("Commande terminée", "Command completed") : pick("Détails de la commande", "Command details")}{result && <span className="rounded-full bg-white/[0.07] px-2 py-0.5 text-[9px] text-white/40">exit {result.exit_code ?? "—"}</span>}</span><ChevronDown className="h-4 w-4 text-white/35 transition group-open:rotate-180" /></summary>
      <div className="border-t border-white/[0.08] p-3">{output ? <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-black/35 p-3 text-[11px] leading-relaxed text-white/65">{output}</pre> : <p className="px-1 py-2 text-[11px] text-white/40">{pick("Aucune sortie détaillée.", "No detailed output.")}</p>}</div>
    </details>}
  </div>;
}
