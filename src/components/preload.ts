import { isLocalMedia, LOCAL, playlist } from "../api";

// Warm the same local cache used by the player, without mounting a second video.
export async function preloadEpisode(src: string, signal: AbortSignal) {
  const url = isLocalMedia(src) ? src : playlist(src);
  if (!url.startsWith(LOCAL + "/hls?")) return;
  const manifest = await fetch(url, { signal });
  if (!manifest.ok) return;
  const text = await manifest.text();
  const first = text.split(/\r?\n/).find(line => line.startsWith(LOCAL + "/seg?u="));
  if (first && !signal.aborted) await (await fetch(first, { signal })).arrayBuffer();
}
