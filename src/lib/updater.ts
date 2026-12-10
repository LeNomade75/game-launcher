import { useSyncExternalStore } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

/**
 * Signed in-app updates (tauri-plugin-updater). Releases publish a `latest.json`
 * manifest; the update is downloaded in the background, verified against the
 * public key in tauri.conf.json, then installed without any installer window
 * (Windows runs the NSIS setup in quiet mode) and Kuro restarts itself.
 */

export type UpdatePhase =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "installing"
  | "error";

export interface UpdaterStatus {
  phase: UpdatePhase;
  /** Version offered by the latest release, when one is newer. */
  version?: string;
  /** Download progress, 0..1 (absent when the size is unknown). */
  progress?: number;
  error?: string;
  lastChecked?: number;
}

let status: UpdaterStatus = { phase: "idle" };
let pending: Update | null = null;
let checking: Promise<Update | null> | null = null;
let installing = false;
const listeners = new Set<() => void>();

function setStatus(next: Partial<UpdaterStatus>) {
  status = { ...status, ...next };
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useUpdaterStatus(): UpdaterStatus {
  return useSyncExternalStore(subscribe, () => status);
}

export function hasPendingUpdate(): boolean {
  return pending !== null;
}

/** Asks the release endpoint for a newer signed build. Throws if the endpoint is unreachable or the manifest is missing. */
export function checkForUpdates(): Promise<Update | null> {
  if (installing) return Promise.resolve(pending);
  checking ??= (async () => {
    setStatus({ phase: "checking", error: undefined });
    try {
      const update = await check({ timeout: 15_000 });
      pending = update;
      setStatus(
        update
          ? { phase: "available", version: update.version, lastChecked: Date.now() }
          : { phase: "up-to-date", version: undefined, lastChecked: Date.now() }
      );
      return update;
    } catch (err) {
      setStatus({ phase: "error", error: String(err), lastChecked: Date.now() });
      throw err;
    } finally {
      checking = null;
    }
  })();
  return checking;
}

/** Downloads, verifies and installs the pending update, then restarts Kuro. */
export async function installPendingUpdate(): Promise<void> {
  if (!pending || installing) return;
  installing = true;
  let total = 0;
  let received = 0;
  try {
    setStatus({ phase: "downloading", progress: 0, error: undefined });
    await pending.downloadAndInstall((ev) => {
      if (ev.event === "Started") {
        total = ev.data.contentLength ?? 0;
      } else if (ev.event === "Progress") {
        received += ev.data.chunkLength;
        if (total > 0) setStatus({ progress: Math.min(1, received / total) });
      } else if (ev.event === "Finished") {
        setStatus({ phase: "installing", progress: 1 });
      }
    });
    // Windows exits during the quiet install and the installer relaunches Kuro;
    // macOS and Linux (AppImage) swap the bundle in place and need a restart.
    await relaunch();
  } catch (err) {
    setStatus({ phase: "error", error: String(err) });
    throw err;
  } finally {
    installing = false;
  }
}
