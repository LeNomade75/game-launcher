import { useState } from "react";
import { User, Users } from "lucide-react";
import type { SteamProfile } from "../types";
import { personaStateLabel, resolveImageSrc } from "../lib/tauri";
import { useI18n } from "../lib/i18n";

interface FriendsDockProps {
  friends: SteamProfile[];
}

function FriendAvatar({ friend }: { friend: SteamProfile }) {
  const [failed, setFailed] = useState(false);
  const src = resolveImageSrc(friend.avatar_url);
  const inGame = Boolean(friend.game_extra_info);
  const isOnline = friend.persona_state > 0;
  const dotClass = inGame
    ? "bg-emerald-400"
    : isOnline
      ? "bg-sky-400"
      : "bg-zinc-500";

  return (
    <div className="group relative">
      <div className="w-10 h-10 rounded-full overflow-hidden bg-zinc-800 group-hover:scale-110 transition-transform">
        {src && !failed ? (
          <img
            src={src}
            alt={friend.persona_name}
            onError={() => setFailed(true)}
            className="w-full h-full object-cover"
          />
        ) : (
          <div className="w-full h-full flex items-center justify-center text-white/60 text-xs font-semibold">
            {friend.persona_name.slice(0, 2).toUpperCase() || (
              <User className="w-4 h-4" />
            )}
          </div>
        )}
      </div>
      <span
        className={`absolute -bottom-0.5 -right-0.5 w-3 h-3 rounded-full border-2 border-black ${dotClass}`}
      />

      {/* Hover Tooltip */}
      <div className="pointer-events-none opacity-0 group-hover:opacity-100 transition-opacity duration-150 absolute right-14 top-1/2 -translate-y-1/2 z-50 whitespace-nowrap px-3 py-2 rounded-xl bg-black/90 backdrop-blur-xl shadow-2xl text-left">
        <div className="text-xs font-semibold text-white">
          {friend.persona_name}
        </div>
        <div className="flex items-center gap-1.5 text-[11px] text-white/70 mt-0.5">
          <span className={`w-1.5 h-1.5 rounded-full ${dotClass}`} />
          <span>
            {personaStateLabel(friend.persona_state, friend.game_extra_info)}
          </span>
        </div>
      </div>
    </div>
  );
}

export function FriendsDock({ friends }: FriendsDockProps) {
  const { pick } = useI18n();
  if (friends.length === 0) {
    return null;
  }

  // Cap at 7 avatars so the vertical pill never collides with TopBar on 768px-820px heights
  const visibleFriends = friends.slice(0, 7);

  return (
    <aside
      aria-label={pick("Amis Steam", "Steam Friends", "Amigos de Steam", "Steam-Freunde")}
      className="fixed right-5 top-1/2 -translate-y-1/2 z-30 flex flex-col items-center gap-3 px-2.5 py-3.5 rounded-full bg-black border-0 shadow-[0_12px_36px_rgba(0,0,0,0.65)]"
    >
      <div
        title={`${friends.length} ${pick("ami(s) en ligne", "friend(s) online", "amigo(s) en línea", "Freund(e) online")}`}
        className="w-10 h-7 flex items-center justify-center text-white/85"
      >
        <Users className="w-[18px] h-[18px]" />
      </div>

      <div className="flex flex-col items-center gap-2.5">
        {visibleFriends.map((friend) => (
          <FriendAvatar key={friend.steam_id} friend={friend} />
        ))}
        {friends.length > visibleFriends.length && (
          <span className="text-[11px] font-semibold text-white/60 pt-0.5">
            +{friends.length - visibleFriends.length}
          </span>
        )}
      </div>
    </aside>
  );
}
