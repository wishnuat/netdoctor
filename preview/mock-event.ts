// Mocked @tauri-apps/api/event: streams "now" every second so the sparklines move.
import { verdictFor } from "./scenarios";

const subs = new Set<(e: { payload: unknown }) => void>();
let t = 0;
(window as any).__setScenario = (s: string) => { (window as any).__scenario = s; };
setInterval(() => {
  t += 1;
  const sc = (window as any).__scenario ?? new URLSearchParams(location.search).get("scenario") ?? "good";
  const payload = { verdict: verdictFor(sc, t), cost: { cpu: 0.4, mem: 88 * 1024 * 1024, windowOpen: true } };
  subs.forEach((cb) => cb({ payload }));
}, 1000);

export async function listen(event: string, cb: (e: { payload: unknown }) => void) {
  if (event !== "now") return () => {};
  subs.add(cb);
  return () => subs.delete(cb);
}
