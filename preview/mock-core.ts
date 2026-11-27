// Browser-only stand-in for @tauri-apps/api/core: fictional data for UI review, screenshots and the demo video.
// ?scenario=good | wifi | isp | dns   (the demo video switches scenarios live via window.__setScenario)
import { verdictFor } from "./scenarios";

const now = Math.floor(Date.now() / 1000);

export function timeline(hours: number) {
  const from = now - hours * 3600, step = Math.max(3, Math.floor((hours * 3600) / 720));
  const pts: number[][] = [];
  for (let t = from; t <= now; t += step) {
    const k = (t - from) / (now - from);
    const bump = (c: number, w: number) => Math.exp(-(((k - c) / w) ** 2));
    const isp = bump(0.42, 0.02), wifi = bump(0.78, 0.015);
    const inet = Math.round(19 + 4 * Math.sin(t / 700) ** 2 + 170 * isp + 60 * wifi);
    const router = Math.round(3 + 2 * Math.sin(t / 300) ** 2 + 90 * wifi);
    const loss = Math.round(45 * isp + 18 * wifi);
    const health = isp > 0.35 || wifi > 0.35 ? 1 : 0;
    pts.push([t, health, router, inet, loss, Math.round(14 + 6 * Math.random()), Math.round(84 - 55 * wifi), 12]);
  }
  const at = (k: number) => Math.round(from + k * (now - from));
  return {
    from, to: now, points: pts,
    moments: [
      { start: at(0.77), end: at(0.79), layer: "link", severity: "degraded", worst: "signal down to 29 %" },
      { start: at(0.41), end: at(0.435), layer: "internet", severity: "degraded", worst: "up to 46 % packet loss" },
    ],
  };
}

export async function invoke(cmd: string): Promise<any> {
  if (cmd === "get_now") return { verdict: verdictFor((window as any).__scenario ?? new URLSearchParams(location.search).get("scenario") ?? "good", 0), cost: { cpu: 0.4, mem: 88 * 1024 * 1024, windowOpen: true } };
  if (cmd === "get_timeline") return timeline((arguments[1] as any)?.hours ?? 1);
  if (cmd === "speed_test") {
    await new Promise((r) => setTimeout(r, 2600));
    return { mbps: 87.4, bytes: 25_000_000, seconds: 2.29, server: "speed.cloudflare.com" };
  }
  return null;
}
