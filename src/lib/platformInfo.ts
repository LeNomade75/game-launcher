import { useEffect, useState } from "react";
import { api } from "./tauri";
import type { PlatformInfo } from "../types";

let cached: PlatformInfo | null = null;
let pending: Promise<PlatformInfo | null> | null = null;

/** Resolve platform info once, before first render, so gated UI never pops in. */
export function preloadPlatformInfo(): Promise<PlatformInfo | null> {
  return load();
}

function load(): Promise<PlatformInfo | null> {
  if (cached) return Promise.resolve(cached);
  pending ??= api
    .getPlatformInfo()
    .then((info) => (cached = info))
    .catch(() => null);
  return pending;
}

/** What this OS/machine supports. `null` until loaded; treat null as "not available". */
export function usePlatformInfo(): PlatformInfo | null {
  const [info, setInfo] = useState<PlatformInfo | null>(cached);
  useEffect(() => {
    let alive = true;
    void load().then((i) => alive && setInfo(i));
    return () => {
      alive = false;
    };
  }, []);
  return info;
}
