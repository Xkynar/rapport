import type { OrgUnit } from "./types";

/** Case- and accent-insensitive, number-aware ("Team 2" before "Team 10"). */
const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

export const compareText = (a: string, b: string) => collator.compare(a, b);

/** Returns a sorted copy, ordered by the given label. */
export function sortBy<T>(items: readonly T[], label: (item: T) => string): T[] {
  return items.map((item) => [label(item), item] as const)
    .sort((a, b) => compareText(a[0], b[0]))
    .map(([, item]) => item);
}

/** "X Corp › Engineering › Payments (PAY)": tells same-named teams apart and groups a picker by company. */
export function unitPath(units: readonly OrgUnit[], u: OrgUnit): string {
  const names = [u.alias ? `${u.name} (${u.alias})` : u.name];
  let cur = u.parent_id;
  for (let i = 0; cur != null && i < 20; i++) {
    const p = units.find((x) => x.id === cur);
    if (!p) break;
    names.unshift(p.name);
    cur = p.parent_id;
  }
  return names.join(" › ");
}

/** Unit picker options, labelled by path and sorted so children follow their parent. */
export function unitOptions(units: readonly OrgUnit[], keep: (u: OrgUnit) => boolean = () => true) {
  return sortBy(units.filter(keep).map((u) => ({ id: u.id, label: unitPath(units, u) })), (o) => o.label);
}
