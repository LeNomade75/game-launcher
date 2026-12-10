import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { CloudDownload, CloudUpload, ExternalLink, FolderOpen, RefreshCw, RotateCcw, Save, ShieldCheck } from "lucide-react";
import { api, type SaveManagerCommandResult, type SaveManagerStatus } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

function ActionButton({
  children,
  onClick,
  disabled = false,
  secondary = false,
}: {
  children: React.ReactNode;
  onClick: () => void;
  disabled?: boolean;
  secondary?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={`inline-flex items-center justify-center gap-2 rounded-full px-4 py-2.5 text-xs font-semibold transition disabled:cursor-not-allowed disabled:opacity-40 ${secondary ? "border border-white/10 bg-white/[0.06] text-white/80 hover:bg-white/10" : "bg-white text-zinc-950 hover:bg-zinc-200"}`}
    >
      {children}
    </button>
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
      filters: [{ name: "Ludusavi", extensions: ["exe", ""] }],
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
      <section className="rounded-2xl border border-white/[0.08] bg-white/[0.05] p-5 flex flex-col gap-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-3">
            <div className="h-10 w-10 rounded-xl bg-white/10 flex items-center justify-center">
              <Save className="h-5 w-5 text-white" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-white">Ludusavi</h3>
              <p className="mt-1 max-w-2xl text-xs leading-relaxed text-white/50">
                {pick(
                  "Game Launcher pilote l'exécutable officiel de Ludusavi. La détection des jeux, le manifest, les sauvegardes, les restaurations et la configuration cloud restent gérés par Ludusavi.",
                  "Game Launcher drives the official Ludusavi executable. Game detection, the manifest, backups, restores and cloud configuration remain managed by Ludusavi."
                )}
              </p>
            </div>
          </div>
          <ActionButton secondary onClick={() => void refresh()} disabled={busy}>
            <RefreshCw className="h-3.5 w-3.5" /> {pick("Actualiser", "Refresh")}
          </ActionButton>
        </div>

        <div className="rounded-xl border border-white/10 bg-black/20 p-4 flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <div className="text-xs font-semibold text-white">{available ? status?.ludusavi_version : pick("Ludusavi non configuré", "Ludusavi not configured")}</div>
              <div className="mt-1 break-all text-[11px] text-white/45">{status?.ludusavi_path ?? pick("Choisissez l'exécutable officiel (ludusavi.exe).", "Choose the official executable (ludusavi.exe).")}</div>
            </div>
            <span className={`rounded-full px-3 py-1 text-[10px] font-semibold ${available ? "bg-emerald-400/10 text-emerald-200" : "bg-amber-400/10 text-amber-200"}`}>
              {available ? pick("Détecté", "Detected") : pick("À configurer", "Setup required")}
            </span>
          </div>
          <div className="flex flex-wrap gap-2">
            <ActionButton onClick={() => void chooseExecutable()} disabled={busy}>
              <FolderOpen className="h-3.5 w-3.5" /> {pick("Choisir Ludusavi", "Choose Ludusavi")}
            </ActionButton>
            <ActionButton secondary onClick={() => void api.saveManagerLaunchGui().catch((e) => setNotice(String(e)))} disabled={!available || busy}>
              <ExternalLink className="h-3.5 w-3.5" /> {pick("Ouvrir l'interface officielle", "Open official interface")}
            </ActionButton>
          </div>
        </div>

        <div className="rounded-xl border border-white/10 bg-black/20 p-4 flex flex-col gap-2">
          <div className="flex items-center gap-2 text-xs font-semibold text-white">
            <ShieldCheck className="h-4 w-4" /> Rclone
          </div>
          <p className="text-xs leading-relaxed text-white/50">
            {status?.rclone_path
              ? pick("Rclone est détecté dans le PATH. Vérifiez également son chemin dans l'écran Cloud de l'interface officielle Ludusavi.", "Rclone is detected on PATH. Also verify its path in the Cloud section of the official Ludusavi interface.")
              : pick("Rclone n'est pas détecté dans le PATH. Vous pouvez néanmoins indiquer son exécutable dans l'écran Cloud de Ludusavi.", "Rclone was not found on PATH. You can still select its executable in Ludusavi's Cloud section.")}
          </p>
          <div className="break-all text-[11px] text-white/40">{status?.rclone_version ?? status?.rclone_path ?? pick("Non détecté dans le PATH", "Not detected on PATH")}</div>
          <p className="text-[11px] leading-relaxed text-white/35">
            {pick("Configurez le fournisseur, le dossier distant et la synchronisation automatique directement dans Ludusavi. Game Launcher ne stocke aucun identifiant cloud.", "Configure the provider, remote folder and automatic sync directly in Ludusavi. Game Launcher does not store cloud credentials.")}
          </p>
        </div>
      </section>

      <section className="rounded-2xl border border-white/[0.08] bg-white/[0.05] p-5 flex flex-col gap-4">
        <div>
          <h3 className="text-sm font-semibold text-white">{pick("Actions Ludusavi", "Ludusavi actions")}</h3>
          <p className="mt-1 text-xs text-white/45">{pick("Ces actions appellent directement la CLI officielle. Laissez le nom vide pour traiter tous les jeux lorsque c'est applicable.", "These actions call the official CLI directly. Leave the game name empty to process all games where applicable.")}</p>
        </div>
        <label className="flex flex-col gap-1.5 text-xs text-white/65">
          {pick("Nom du jeu (facultatif)", "Game name (optional)")}
          <input value={gameName} onChange={(e) => setGameName(e.target.value)} placeholder={pick("Ex. : Stardew Valley", "e.g. Stardew Valley")} className="h-10 rounded-xl border border-white/10 bg-black/25 px-3 text-sm text-white outline-none focus:border-white/35" />
        </label>
        <div className="flex flex-wrap gap-2">
          <ActionButton onClick={() => void run("preview-backup")} disabled={!available || busy}><Save className="h-3.5 w-3.5" /> {pick("Prévisualiser backup", "Preview backup")}</ActionButton>
          <ActionButton onClick={() => void run("backup")} disabled={!available || busy}><Save className="h-3.5 w-3.5" /> {pick("Sauvegarder", "Back up")}</ActionButton>
          <ActionButton secondary onClick={() => void run("preview-restore")} disabled={!available || busy}><RotateCcw className="h-3.5 w-3.5" /> {pick("Prévisualiser restauration", "Preview restore")}</ActionButton>
          <ActionButton secondary onClick={() => void run("restore")} disabled={!available || busy}><RotateCcw className="h-3.5 w-3.5" /> {pick("Restaurer", "Restore")}</ActionButton>
          <ActionButton secondary onClick={() => void run("backups")} disabled={!available || busy}>{pick("Lister les backups", "List backups")}</ActionButton>
          <ActionButton secondary onClick={() => void run("manifest-update")} disabled={!available || busy}><RefreshCw className="h-3.5 w-3.5" /> {pick("Mettre à jour le manifest", "Update manifest")}</ActionButton>
        </div>
      </section>

      <section className="rounded-2xl border border-white/[0.08] bg-white/[0.05] p-5 flex flex-col gap-3">
        <div>
          <h3 className="text-sm font-semibold text-white">{pick("Cloud via Rclone", "Cloud via Rclone")}</h3>
          <p className="mt-1 text-xs text-white/45">{pick("Les commandes cloud sont celles de Ludusavi. Configurez d'abord Rclone et le remote dans son interface officielle.", "Cloud commands are provided by Ludusavi. Configure Rclone and its remote in the official interface first.")}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <ActionButton onClick={() => void run("cloud-upload")} disabled={!available || busy}><CloudUpload className="h-3.5 w-3.5" /> {pick("Envoyer vers le cloud", "Upload to cloud")}</ActionButton>
          <ActionButton secondary onClick={() => void run("cloud-download")} disabled={!available || busy}><CloudDownload className="h-3.5 w-3.5" /> {pick("Récupérer depuis le cloud", "Download from cloud")}</ActionButton>
        </div>
      </section>

      {(notice || result) && (
        <section className="rounded-2xl border border-white/10 bg-black/30 p-4 flex flex-col gap-2">
          <div className="flex items-center justify-between gap-3">
            <div className="text-xs font-semibold text-white">{busy ? pick("Exécution en cours…", "Running…") : result?.success ? pick("Commande terminée", "Command completed") : pick("Résultat de la commande", "Command output")}</div>
            {result && <span className="text-[10px] text-white/40">exit {result.exit_code ?? "—"}</span>}
          </div>
          {notice && <p role="status" className="text-xs text-amber-200">{notice}</p>}
          {output && <pre className="max-h-72 overflow-auto whitespace-pre-wrap break-words rounded-xl bg-black/30 p-3 text-[11px] leading-relaxed text-white/65">{output}</pre>}
        </section>
      )}
    </div>
  );
}
