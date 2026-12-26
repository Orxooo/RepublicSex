import { api, isLocalMedia, LOCAL, playlist } from "../api";

const localPart = (url: string) => url.startsWith(LOCAL + "/seg?u=");

async function load(url: string, signal: AbortSignal) {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error("预加载失败");
  return response;
}

// Only follow resources already rewritten by the Rust proxy. A byte-range
// playlist can put an entire film behind one URL, so skip its media body.
async function warmSegment(src: string, at: number, signal: AbortSignal) {
  const url = isLocalMedia(src) ? src : playlist(src);
  if (!url.startsWith(LOCAL + "/hls?")) return;
  let text = await (await load(url, signal)).text();
  if (text.includes("#EXT-X-STREAM-INF:")) {
    const variant = text.split(/\r?\n/).find(localPart);
    if (!variant) return;
    text = await (await load(variant, signal)).text();
  }
  if (text.includes("#EXT-X-BYTERANGE:") || text.includes("BYTERANGE=")) return;

  let key = "", init = "", end = 0;
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("#EXT-X-KEY:")) key = /URI="([^"]+)"/.exec(line)?.[1] ?? "";
    else if (line.startsWith("#EXT-X-MAP:")) init = /URI="([^"]+)"/.exec(line)?.[1] ?? "";
    else if (line.startsWith("#EXTINF:")) end += parseFloat(line.slice(8));
    else if (localPart(line) && end > at) {
      // Let the proxy keep the bytes. Only the player needs the segment payload.
      await Promise.all([key, init, line].filter(localPart).map(part =>
        load(part + "&warm=1", signal)));
      return;
    }
  }
}

export function prepare(id: number, ep: number, at: number) {
  const url = api.preparePlay(id, ep).then(info => info?.video_url, () => "");
  let warmed = false;
  return {
    key: `${id}:${ep}`, created: Date.now(), url,
    async warm(signal: AbortSignal) {
      const src = await url;
      if (src && !warmed && !signal.aborted) {
        await warmSegment(src, at, signal);
        warmed = true;
      }
    },
  };
}
