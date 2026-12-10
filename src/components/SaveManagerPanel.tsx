import { useCallback, useEffect, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  ChevronDown,
  CloudDownload,
  CloudUpload,
  ExternalLink,
  FolderOpen,
  HardDrive,
  RefreshCw,
  RotateCcw,
  Save,
  ShieldCheck,
} from "lucide-react";
import { api, type SaveManagerCommandResult, type SaveManagerStatus } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

function ActionButton({
  children,
  onClick,
  disabled = false,
  secondary = false,
}: {
  children: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  secondary?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`inline-flex items-center justify-center gap-2 rounded-xl px-4 py-3 text-xs font-semibold transition duration-200 disabled:cursor-not-allowed disabled:opacity-40 ${secondary ? "border border-white/10 bg-white/[0.045] text-white/80 hover:border-white/20 hover:bg-white/[0.09]" : "bg-white text-zinc-950 hover:bg-zinc-200"}`}
    >
      {children}
    </button>
  );
}

function SectionHeading({ eyebrow, title, description }: { eyebrow: string; title: string; description: string }) {
  return (
    <div className="flex flex-col gap-1">
      <div className="text-[10px] font-bold uppercase tracking-[0.18em] text-white/35">{eyebrow}</div>
      <h3 className="text-sm font-semibold text-white">{title}</h3>
      <p className="max-w-2xl text-xs leading-relaxed text-white/45">{description}</p>
    </div>
  );
}

export default function SaveManagerPanel() {
  const { pick } = useI18n();
  const [status, setStatus] = useState<SaveManagerStatus | null>(null);
  const [gameName, setGameName] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<SaveManagerCommandResult | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setStatus(await api.saveManagerStatus());
      setNotice(null);
    } catch (error) {
      setNotice(String(error));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const chooseExecutable = async () => {
    const selected = await open({
      multiple: false,
      title: pick("Sélectionner l'exécutable Ludusavi", "Select the Ludusavi executable"),
    });
    if (typeof selected !== "string" || !selected) return;
    setBusy(true);
    setNotice(null);
    try {
      setStatus(await api.saveManagerSetLudusaviPath(selected));
    } catch (error) {
      setNotice(String(error));
    } finally {
      setBusy(false);
    }
  };

  const run = async (action: string) => {
    if (!status?.ludusavi_path) {
      setNotice(pick("Sélectionnez d'abord l'exécutable Ludusavi.", "Select the Ludusavi executable first."));
      return;
    }
    if (action === "backup" && !gameName.trim() && !window.confirm(pick(
      "Ludusavi va sauvegarder tous les jeux détectés. Continuer ?",
      "Ludusavi will back up every detected game. Continue?"
    ))) return;
    if (action === "restore" && !window.confirm(pick(
      "Ludusavi va lancer la restauration. Vérifiez les jeux et les fichiers concernés avant de confirmer dans Ludusavi.",
      "Ludusavi will start the restore operation. Review the affected games and files before confirming in Ludusavi."
    ))) return;
    if (action === "cloud-upload" && !window.confirm(pick(
      "Ludusavi va envoyer les sauvegardes locales vers le cloud et remplacer les sauvegardes distantes correspondantes. Continuer ?",
      "Ludusavi will upload local backups and overwrite corresponding remote backups. Continue?"
    ))) return;
    if (action === "cloud-download" && !window.confirm(pick(
      "Ludusavi va télécharger les sauvegardes cloud et remplacer les sauvegardes locales correspondantes. Continuer ?",
      "Ludusavi will download cloud backups and overwrite corresponding local backups. Continue?"
    ))) return;

    setBusy(true);
    setNotice(null);
    setResult(null);
    try {
      const response = await api.saveManagerRun(action, gameName.trim() || undefined);
      setResult(response);
      if (!response.success) {
        setNotice(response.stderr || pick("Ludusavi a renvoyé une erreur.", "Ludusavi returned an error."));
      }
    } catch (error) {
      setNotice(String(error));
    } finally {
      setBusy(false);
    }
  };

  const available = !!status?.ludusavi_path;
  const output = result ? [result.stdout, result.stderr].filter(Boolean).join("\n\n") : "";

  return (
    <div className="flex flex-col gap-5 pb-8">
      <section className="relative overflow-hidden rounded-3xl border border-white/[0.09] bg-gradient-to-br from-white/[0.09] via-white/[0.045] to-transparent p-5 sm:p-6">
        <div className="pointer-events-none absolute -right-16 -top-24 h-64 w-64 rounded-full bg-white/[0.045] blur-3xl" />
        <div className="relative flex flex-col gap-5">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div className="flex items-start gap-4">
              <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl border border-white/10 bg-white/[0.08] shadow-inner">
                <Save className="h-6 w-6 text-white" />
              </div>
              <div className="min-w-0">
                <div className="mb-1 flex flex-wrap items-center gap-2">
                  <h2 className="text-lg font-bold tracking-tight text-white">Save Manager</h2>
                  <span className="rounded-full border border-white/10 bg-black/20 px-2.5 py-1 text-[9px] font-bold uppercase tracking-wider text-white/45">Powered by Ludusavi</span>
                </div>
                <p className="max-w-2xl text-xs leading-relaxed text-white/50">
                  {pick(
                    "Gérez vos sauvegardes de jeux depuis Game Launcher. La détection, le manifest et les opérations restent exécutés par Ludusavi, le moteur officiel.",
                    "Manage your game saves from Game Launcher. Detection, the manifest and save operations are still handled by the official Ludusavi engine."
                  )}
                </p>
              </div>
            </div>
            <button type="button" onClick={() => void refresh()} disabled={busy} className="inline-flex items-center gap-2 rounded-xl border border-white/10 bg-black/20 px-3.5 py-2.5 text-xs font-semibold text-white/75 transition hover:bg-white/[0.08] disabled:opacity-40">
              <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
              {pick("Actualiser", "Refresh")}
            </button>
          </div>

          <div className="grid gap-3 sm:grid-cols-3">
            <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5">
              <div className="mb-2 flex items-center gap-2 text-[10px] font-semibold uppercase tracking-wider text-white/40"><HardDrive className="h-3.5 w-3.5" /> Ludusavi</div>
              <div className="flex items-center gap-2">
                <span className={`h-2 w-2 rounded-full ${available ? "bg-emerald-400 shadow-[0_0_10px_rgba(52,211,153,0.5)]" : "bg-amber-400"}`} />
                <span className="text-xs font-semibold text-white">{available ? (status?.ludusavi_version || pick("Détecté", "Detected")) : pick("Non configuré", "Not configured")}</span>
              </div>
            </div>
            <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5">
              <div className="mb-2 flex items-center gap-2 text-[10px] font-semibold uppercase tracking-wider text-white/40"><ShieldCheck className="h-3.5 w-3.5" /> Rclone</div>
              <div className="flex items-center gap-2">
                <span className={`h-2 w-2 rounded-full ${status?.rclone_path ? "bg-emerald-400" : "bg-white/25"}`} />
                <span className="text-xs font-semibold text-white">{status?.rclone_version || (status?.rclone_path ? pick("Détecté", "Detected") : pick("Non détecté", "Not detected"))}</span>
              </div>
            </div>
            <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-3.5">
              <div className="mb-2 flex items-center gap-2 text-[10px] font-semibold uppercase tracking-wider text-white/40"><CheckCircle2 className="h-3.5 w-3.5" /> Moteur</div>
              <div className="text-xs font-semibold text-white">{pick("Ludusavi officiel", "Official Ludusavi")}</div>
            </div>
          </div>

          <div className="flex flex-col gap-3 rounded-2xl border border-white/[0.08] bg-black/20 p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-white">{available ? status?.ludusavi_path : pick("Aucun exécutable sélectionné", "No executable selected")}</div>
                <div className="mt-1 text-[10px] text-white/35">{pick("Chemin de l'exécutable Ludusavi", "Ludusavi executable path")}</div>
              </div>
              <span className={`rounded-full px-2.5 py-1 text-[9px] font-bold uppercase tracking-wider ${available ? "bg-emerald-400/10 text-emerald-300" : "bg-amber-400/10 text-amber-200"}`}>
                {available ? pick("Prêt", "Ready") : pick("Configuration requise", "Setup required")}
              </span>
            </div>
            <div className="flex flex-wrap gap-2">
              <ActionButton onClick={() => void chooseExecutable()} disabled={busy}>
                <FolderOpen className="h-3.5 w-3.5" /> {pick("Choisir Ludusavi", "Choose Ludusavi")}
              </ActionButton>
              <ActionButton secondary onClick={() => void api.saveManagerLaunchGui().catch((e) => setNotice(String(e)))} disabled={!available || busy}>
                <ExternalLink className="h-3.5 w-3.5" /> {pick("Ouvrir Ludusavi", "Open Ludusavi")}
              </ActionButton>
            </div>
          </div>
        </div>
      </section>

      <section className="rounded-3xl border border-white/[0.08] bg-white/[0.035] p-5 sm:p-6">
        <SectionHeading
          eyebrow="01 / Local"
          title={pick("Sauvegardes locales", "Local backups")}
          description={pick("Prévisualisez les fichiers concernés, créez une sauvegarde ou restaurez un état précédent. Les opérations sont exécutées par la CLI Ludusavi.", "Preview affected files, create a backup or restore a previous state. Operations are executed by the Ludusavi CLI.")}
        />
        <label className="mt-5 flex flex-col gap-2 text-xs font-medium text-white/65">
          {pick("Filtrer par nom de jeu (facultatif)", "Filter by game name (optional)")}
          <input value={gameName} onChange={(e) => setGameName(e.target.value)} placeholder={pick("Tous les jeux ou ex. : Stardew Valley", "All games or e.g. Stardew Valley")} className="h-11 rounded-xl border border-white/10 bg-black/25 px-3.5 text-sm text-white outline-none transition placeholder:text-white/25 focus:border-white/30" />
        </label>
        <div className="mt-4 grid gap-2 sm:grid-cols-2">
          <button type="button" onClick={() => void run("preview-backup")} disabled={!available || busy} className="group flex items-center gap-3 rounded-2xl border border-white/10 bg-black/20 p-4 text-left transition hover:border-white/20 hover:bg-white/[0.06] disabled:opacity-40">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><Save className="h-4 w-4" /></span>
            <span className="min-w-0 flex-1"><span className="block text-xs font-semibold text-white">{pick("Prévisualiser", "Preview backup")}</span><span className="mt-1 block text-[10px] text-white/40">{pick("Voir les fichiers qui seront copiés", "Review files before backing up")}</span></span>
            <ChevronDown className="h-4 w-4 -rotate-90 text-white/30 transition group-hover:translate-x-0.5" />
          </button>
          <button type="button" onClick={() => void run("backup")} disabled={!available || busy} className="group flex items-center gap-3 rounded-2xl border border-white/10 bg-black/20 p-4 text-left transition hover:border-white/20 hover:bg-white/[0.06] disabled:opacity-40">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><HardDrive className="h-4 w-4" /></span>
            <span className="min-w-0 flex-1"><span className="block text-xs font-semibold text-white">{pick("Créer une sauvegarde", "Create backup")}</span><span className="mt-1 block text-[10px] text-white/40">{pick("Protéger la progression de vos jeux", "Protect your game progress")}</span></span>
            <ChevronDown className="h-4 w-4 -rotate-90 text-white/30 transition group-hover:translate-x-0.5" />
          </button>
          <button type="button" onClick={() => void run("preview-restore")} disabled={!available || busy} className="group flex items-center gap-3 rounded-2xl border border-white/10 bg-black/20 p-4 text-left transition hover:border-white/20 hover:bg-white/[0.06] disabled:opacity-40">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><RotateCcw className="h-4 w-4" /></span>
            <span className="min-w-0 flex-1"><span className="block text-xs font-semibold text-white">{pick("Prévisualiser la restauration", "Preview restore")}</span><span className="mt-1 block text-[10px] text-white/40">{pick("Vérifier les fichiers à restaurer", "Review files to be restored")}</span></span>
            <ChevronDown className="h-4 w-4 -rotate-90 text-white/30 transition group-hover:translate-x-0.5" />
          </button>
          <button type="button" onClick={() => void run("restore")} disabled={!available || busy} className="group flex items-center gap-3 rounded-2xl border border-white/10 bg-black/20 p-4 text-left transition hover:border-white/20 hover:bg-white/[0.06] disabled:opacity-40">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><RotateCcw className="h-4 w-4" /></span>
            <span className="min-w-0 flex-1"><span className="block text-xs font-semibold text-white">{pick("Restaurer une sauvegarde", "Restore backup")}</span><span className="mt-1 block text-[10px] text-white/40">{pick("Récupérer une ancienne progression", "Recover a previous game state")}</span></span>
            <ChevronDown className="h-4 w-4 -rotate-90 text-white/30 transition group-hover:translate-x-0.5" />
          </button>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <ActionButton secondary onClick={() => void run("backups")} disabled={!available || busy}>{pick("Lister les sauvegardes", "List backups")}</ActionButton>
          <ActionButton secondary onClick={() => void run("manifest-update")} disabled={!available || busy}><RefreshCw className="h-3.5 w-3.5" /> {pick("Actualiser le manifest", "Update manifest")}</ActionButton>
        </div>
      </section>

      <section className="rounded-3xl border border-white/[0.08] bg-white/[0.035] p-5 sm:p-6">
        <SectionHeading
          eyebrow="02 / Cloud"
          title={pick("Synchronisation cloud", "Cloud sync")}
          description={pick("Utilisez le système cloud natif de Ludusavi avec Rclone. Configurez d'abord votre fournisseur et votre remote dans l'interface officielle.", "Use Ludusavi's native cloud system with Rclone. Configure your provider and remote in the official interface first.")}
        />
        <div className="mt-5 grid gap-3 sm:grid-cols-2">
          <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-4">
            <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><CloudUpload className="h-5 w-5" /></div>
            <div className="text-xs font-semibold text-white">{pick("Envoyer vers le cloud", "Upload to cloud")}</div>
            <p className="mb-4 mt-1 min-h-8 text-[10px] leading-relaxed text-white/40">{pick("Envoie vos sauvegardes locales vers votre espace distant.", "Upload your local backups to your remote storage.")}</p>
            <ActionButton onClick={() => void run("cloud-upload")} disabled={!available || busy}><CloudUpload className="h-3.5 w-3.5" /> {pick("Envoyer", "Upload")}</ActionButton>
          </div>
          <div className="rounded-2xl border border-white/[0.08] bg-black/20 p-4">
            <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-xl bg-white/[0.08] text-white/75"><CloudDownload className="h-5 w-5" /></div>
            <div className="text-xs font-semibold text-white">{pick("Récupérer depuis le cloud", "Download from cloud")}</div>
            <p className="mb-4 mt-1 min-h-8 text-[10px] leading-relaxed text-white/40">{pick("Récupère les sauvegardes distantes sur cet appareil.", "Download remote backups to this device.")}</p>
            <ActionButton secondary onClick={() => void run("cloud-download")} disabled={!available || busy}><CloudDownload className="h-3.5 w-3.5" /> {pick("Télécharger", "Download")}</ActionButton>
          </div>
        </div>
        <div className="mt-3 rounded-xl border border-white/[0.07] bg-black/15 p-3">
          <div className="flex items-center gap-2 text-[10px] font-semibold text-white/65"><ShieldCheck className="h-3.5 w-3.5" /> Rclone · {status?.rclone_version || (status?.rclone_path ? pick("Détecté", "Detected") : pick("Non détecté dans le PATH", "Not detected on PATH"))}</div>
          <p className="mt-1 text-[10px] leading-relaxed text-white/35">{pick("Les identifiants cloud restent gérés par Ludusavi/Rclone. Game Launcher ne stocke aucun secret cloud.", "Cloud credentials remain managed by Ludusavi/Rclone. Game Launcher does not store cloud secrets.")}</p>
        </div>
      </section>

      {busy && (
        <div role="status" className="flex items-center gap-3 rounded-2xl border border-white/10 bg-white/[0.04] px-4 py-3 text-xs text-white/65">
          <RefreshCw className="h-4 w-4 animate-spin" /> {pick("Ludusavi exécute la commande…", "Ludusavi is running the command…")}
        </div>
      )}
      {notice && <div role="alert" className="rounded-2xl border border-amber-400/20 bg-amber-400/[0.07] px-4 py-3 text-xs text-amber-200">{notice}</div>}

      {(result || notice) && (
        <details className="group overflow-hidden rounded-2xl border border-white/10 bg-black/25" open={!!(result && !result.success)}>
          <summary className="flex cursor-pointer list-none items-center justify-between gap-3 px-4 py-3.5 text-xs font-semibold text-white/80 marker:hidden [&::-webkit-details-marker]:hidden">
            <span className="flex items-center gap-2">
              {result?.success ? <CheckCircle2 className="h-4 w-4 text-emerald-300" /> : <HardDrive className="h-4 w-4 text-white/50" />}
              {busy ? pick("Exécution en cours…", "Running…") : result?.success ? pick("Commande terminée", "Command completed") : pick("Détails de la commande", "Command details")}
              {result && <span className="rounded-full bg-white/[0.07] px-2 py-0.5 text-[9px] font-medium text-white/40">exit {result.exit_code ?? "—"}</span>}
            </span>
            <ChevronDown className="h-4 w-4 text-white/35 transition group-open:rotate-180" />
          </summary>
          <div className="border-t border-white/[0.08] p-3">
            {output ? <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-black/35 p-3 text-[11px] leading-relaxed text-white/65">{output}</pre> : <p className="px-1 py-2 text-[11px] text-white/40">{pick("Aucune sortie détaillée fournie par la commande.", "The command returned no detailed output.")}</p>}
          </div>
        </details>
      )}
    </div>
  );
}
