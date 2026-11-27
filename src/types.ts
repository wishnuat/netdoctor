export type Health = "good" | "degraded" | "down";
export type Layer = "link" | "router" | "internet" | "dns" | "traffic";

export interface PathStats {
  latency: number | null;
  jitter: number | null;
  loss: number;
  samples: number;
}

export interface Wifi {
  ssid: string;
  quality: number;
  rssi: number | null;
  rxRate: number;
  txRate: number;
  channel: number | null;
  band: string | null;
}

export interface Snapshot {
  t: number;
  connected: boolean;
  interface: string;
  wireless: boolean;
  linkSpeed: number;
  wifi: Wifi | null;
  gateway: string | null;
  router: PathStats;
  internet: PathStats;
  dnsMs: number | null;
  dnsFail: number;
  dnsSamples: number;
  rxBps: number;
  txBps: number;
}

export interface Hop {
  layer: Layer;
  label: string;
  health: Health;
  value: string;
}

export interface Verdict {
  t: number;
  health: Health;
  layer: Layer | null;
  headline: string;
  advice: string;
  hops: Hop[];
  snapshot: Snapshot;
}

export interface Now {
  verdict: Verdict;
  cost: { cpu: number; mem: number; windowOpen: boolean };
}

export interface Moment {
  start: number;
  end: number;
  layer: Layer | null;
  severity: "degraded" | "down";
  worst: string;
}

export interface Timeline {
  /** [t, health, routerMs, internetMs, internetLoss, dnsMs, signal, rx(0.1 Mbps)]; 65535 / 255 = none */
  points: number[][];
  moments: Moment[];
  from: number;
  to: number;
}

export interface SpeedResult {
  mbps: number;
  bytes: number;
  seconds: number;
  server: string;
}

export const LAYER_LABEL: Record<Layer, string> = { link: "Wi-Fi / link", router: "Router", internet: "Internet", dns: "DNS", traffic: "Busy connection" };
export const fmtTime = (s: number) => new Date(s * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
export const fmtDay = (s: number) => new Date(s * 1000).toLocaleDateString([], { weekday: "short", day: "numeric" });
export const fmtMs = (v: number | null | undefined) => (v == null ? "–" : v < 1 ? "<1 ms" : `${Math.round(v)} ms`);
export const fmtRate = (bps: number) => (bps >= 1e6 ? `${(bps / 1e6).toFixed(bps >= 1e7 ? 0 : 1)} Mbps` : bps >= 1e3 ? `${Math.round(bps / 1e3)} kbps` : "0 kbps");
export const fmtBytes = (b: number) => (b >= 1024 ** 2 ? `${Math.round(b / 1024 ** 2)} MB` : `${Math.round(b / 1024)} KB`);
