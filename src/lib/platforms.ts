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
  "playnite",
  "local",
];
