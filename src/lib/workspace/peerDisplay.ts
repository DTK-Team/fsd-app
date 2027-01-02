import type { RoomPeerPresence } from "../../adapters/backendAdapter";

export const DISPLAY_NAME_STORAGE_KEY = "fsd.profile.displayName";

const PEER_COLORS = ["#047857", "#7c3aed", "#b45309", "#2563eb", "#db2777", "#0e7490"] as const;
const RAW_ENDPOINT_ID_RE = /^[0-9a-f]{64}$/i;

export function readStoredDisplayName(): string {
  try {
    return localStorage.getItem(DISPLAY_NAME_STORAGE_KEY)?.trim() || "";
  } catch {
    return "";
  }
}

export function isRawPeerId(value: string | undefined, peerId?: string): boolean {
  const trimmed = value?.trim() ?? "";
  if (!trimmed) return true;
  if (peerId && peerId !== "local" && trimmed.toLowerCase() === peerId.trim().toLowerCase()) {
    return true;
  }
  return RAW_ENDPOINT_ID_RE.test(trimmed);
}

export function formatPeerName(
  displayName: string | undefined,
  peerId: string,
  fallback = "Thành viên"
): string {
  const trimmed = displayName?.trim() ?? "";
  if (trimmed && !isRawPeerId(trimmed, peerId)) {
    return trimmed;
  }
  return peerId === "local" ? "You" : fallback;
}

export function peerInitials(displayName: string | undefined, peerId: string): string {
  const label = formatPeerName(displayName, peerId);
  const cleaned = label.replace(/[^a-zA-Z0-9\p{L}\s]/gu, "");
  const parts = cleaned.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  }
  return cleaned.slice(0, 2).toUpperCase() || "?";
}

export function peerColor(peerId: string): string {
  if (peerId === "local") return "#18181b";
  let hash = 0;
  for (let i = 0; i < peerId.length; i += 1) {
    hash = (hash * 31 + peerId.charCodeAt(i)) >>> 0;
  }
  return PEER_COLORS[hash % PEER_COLORS.length];
}

export function sortRoomPeers(peers: readonly RoomPeerPresence[]): RoomPeerPresence[] {
  return peers
    .filter((peer) => peer.role !== "kicked")
    .sort((a, b) => {
      if (a.peerId === "local") return -1;
      if (b.peerId === "local") return 1;
      if (a.online !== b.online) return a.online ? -1 : 1;
      const nameCompare = formatPeerName(a.displayName, a.peerId).localeCompare(
        formatPeerName(b.displayName, b.peerId)
      );
      if (nameCompare !== 0) return nameCompare;
      return a.peerId.localeCompare(b.peerId);
    });
}
