// Small date helpers for personal details (all local time, ISO strings).
import { today } from "./components/ui";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "06-14" → "14 Jun"; "1988-03-02" → "2 Mar 1988". */
export function dayMonth(d: string | null | undefined): string {
  if (!d) return "";
  const md = d.length === 5 ? d : d.slice(5);
  const m = Number(md.slice(0, 2));
  const day = Number(md.slice(3, 5));
  if (!(m >= 1 && m <= 12) || !day) return d;
  return `${day} ${MONTHS[m - 1]}${d.length === 10 ? ` ${d.slice(0, 4)}` : ""}`;
}

/** Age now from a birth year and, when known, the birthday (MM-DD). */
export function age(birthYear: number | null, birthday?: string | null): string | null {
  if (!birthYear) return null;
  const t = today();
  const years = Number(t.slice(0, 4)) - birthYear;
  if (birthday) return String(t.slice(5) >= birthday ? years : years - 1);
  return years > 0 ? `about ${years}` : null;
}

/** Days from today to an ISO date (0 = today). */
export function daysUntil(date: string): number {
  const [y, m, d] = date.split("-").map(Number);
  const n = new Date();
  const a = Date.UTC(n.getFullYear(), n.getMonth(), n.getDate());
  return Math.round((Date.UTC(y, m - 1, d) - a) / 86_400_000);
}

/** "today", "tomorrow", "in 5 days", "Sat 20 Dec". */
export function whenText(date: string): string {
  const n = daysUntil(date);
  if (n === 0) return "today";
  if (n === 1) return "tomorrow";
  if (n > 1 && n < 7) return `in ${n} days`;
  const d = new Date(`${date}T12:00:00`);
  return d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });
}

/** ISO date `days` after today. */
export function addDays(days: number): string {
  const n = new Date();
  n.setDate(n.getDate() + days);
  return `${n.getFullYear()}-${String(n.getMonth() + 1).padStart(2, "0")}-${String(n.getDate()).padStart(2, "0")}`;
}
