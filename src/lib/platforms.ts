import type { GameSource } from "../types";

export const PLATFORM_LABELS: Record<GameSource, string> = {
  steam: "Steam",
  epic: "Epic",
  riot: "Riot",
  battlenet: "Battle.net",
  ubisoft: "Ubisoft",
  ea: "EA",
  rockstar: "Rockstar",
  recomp: "Recomp",
  gog: "GOG",
  xbox: "Xbox",
  roblox: "Roblox",
  prism: "Prism",
  curseforge: "CurseForge",
  modrinth: "Modrinth",
  local: "Local",
};

export const PLATFORM_ORDER: GameSource[] = [
  "steam",
  "epic",
  "riot",
  "battlenet",
  "ubisoft",
  "ea",
  "rockstar",
  "recomp",
  "gog",
  "xbox",
  "roblox",
  "prism",
  "curseforge",
  "modrinth",
  "local",
];
