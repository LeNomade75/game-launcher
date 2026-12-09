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
  "gog",
  "xbox",
  "prism",
  "curseforge",
  "modrinth",
  "local",
];
