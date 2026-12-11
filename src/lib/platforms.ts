import type { GameSource } from "../types";

export const PLATFORM_LABELS: Record<GameSource, string> = {
  steam: "Steam",
  epic: "Epic",
  riot: "Riot",
  battlenet: "Battle.net",
  ubisoft: "Ubisoft",
  ea: "EA",
  gog: "GOG",
  xbox: "Xbox",
  roblox: "Roblox",
  prism: "Prism Launcher",
  multimc: "MultiMC",
  atlauncher: "ATLauncher",
  playnite: "Playnite",
  local: "Local",
};

export const PLATFORM_ORDER: GameSource[] = [
  "steam",
  "epic",
  "riot",
  "battlenet",
  "ubisoft",
  "ea",
  "gog",
  "xbox",
  "roblox",
  "prism",
  "multimc",
  "atlauncher",
  "playnite",
  "local",
];
