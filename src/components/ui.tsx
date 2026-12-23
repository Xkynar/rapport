// Reusable building blocks. Specs live in docs/DESIGN.md §8.
import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Building2, FolderKanban, Loader2, Network, Sparkles, User, Pencil, Users, X, type LucideIcon,
} from "lucide-react";
import type { LandscapeKind, PersonRef } from "../types";
import { LEVEL_LABELS, SENTIMENT_LABELS } from "../types";

type BtnVariant = "primary" | "secondary" | "ghost" | "danger" | "danger-fill" | "link";

export function Button({
  variant = "secondary", size, icon: Icon, loading, block, children, className = "", ...rest
}: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: BtnVariant; size?: "sm"; icon?: LucideIcon; loading?: boolean; block?: boolean;
}) {
  return (
    <button
      type="button"
      className={`btn ${variant} ${size ?? ""} ${block ? "block" : ""} ${className}`}
      disabled={loading || rest.disabled}
      {...rest}
    >
      {loading ? <Loader2 size={16} className="spin" aria-hidden /> : Icon && <Icon size={16} aria-hidden />}
      {children}
    </button>
  );
}

export function IconButton({
  icon: Icon, label, size, danger, className = "", ...rest
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { icon: LucideIcon; label: string; size?: "sm"; danger?: boolean }) {
  return (
    <button type="button" className={`icon-btn ${size ?? ""} ${danger ? "danger" : ""} ${className}`} aria-label={label} title={label} {...rest}>
      <Icon size={size === "sm" ? 14 : 16} aria-hidden />
    </button>
  );
}

export function Field({ label, hint, error, children, className = "" }: {
  label: string; hint?: string; error?: string; children: ReactNode; className?: string;
}) {
  return (
    <label className={`field ${className}`}>
      <span className="label">{label}</span>
      {children}
      {error ? <span className="err">{error}</span> : hint ? <span className="hint">{hint}</span> : null}
    </label>
  );
}

export function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button type="button" role="switch" aria-checked={checked} aria-label={label} className="switch" onClick={() => onChange(!checked)} />;
}

export function Segmented<T extends string>({ value, options, onChange, label }: {
  value: T; options: { value: T; label: string; icon?: LucideIcon }[]; onChange: (v: T) => void; label: string;
}) {
  return (
    <div className="segmented" role="group" aria-label={label}>
      {options.map((o) => (
        <button key={o.value} type="button" aria-pressed={o.value === value} onClick={() => onChange(o.value)}>
          {o.icon && <o.icon size={14} aria-hidden />}
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Card({ title, icon: Icon, count, actions, children, className = "" }: {
  title?: string; icon?: LucideIcon; count?: number; actions?: ReactNode; children: ReactNode; className?: string;
}) {
  return (
    <section className={`card ${className}`}>
      {title && (
        <div className="card-head">
          {Icon && <Icon size={16} className="lead" aria-hidden />}
          <h2>{title}</h2>
          {count !== undefined && <span className="count">{count}</span>}
          <span className="spacer" />
          {actions}
        </div>
      )}
      {children}
    </section>
  );
}

export function EmptyState({ icon: Icon, title, children, action, compact }: {
  icon: LucideIcon; title: string; children?: ReactNode; action?: ReactNode; compact?: boolean;
}) {
  if (compact) return <div className="empty compact small">{children ?? title}</div>;
  return (
    <div className="empty">
      <div className="icon"><Icon size={22} aria-hidden /></div>
      <h3>{title}</h3>
      {children && <p>{children}</p>}
      {action}
    </div>
  );
}

// ---------- Avatars ----------

const HUES = ["#7c6bd6", "#2fa89d", "#c2578e", "#5a7bd8", "#a35fc4", "#3f8f6b", "#c2614a", "#4f8fb8"];

export function initials(name: string) {
  const words = name.trim().split(/\s+/).filter(Boolean);
  if (!words.length) return "?";
  const first = words[0][0];
  const last = words.length > 1 ? words[words.length - 1][0] : "";
  return (first + last).toUpperCase();
}

export function avatarColor(id: number) {
  return HUES[Math.abs(id) % HUES.length];
}

export function Avatar({ id, name, src, size = 32, me }: { id: number; name: string; src?: string | null; size?: number; me?: boolean }) {
  return (
    <span
      className={`avatar ${me ? "me" : ""}`}
      style={{ width: size, height: size, fontSize: Math.max(9, Math.round(size * 0.38)), background: src ? "var(--surface-3)" : avatarColor(id) }}
      aria-hidden
    >
      {src ? <img src={src} alt="" draggable={false} /> : initials(name)}
    </span>
  );
}

// ---------- Entities ----------

export const ENTITY: Record<LandscapeKind, { icon: LucideIcon; color: string; label: string }> = {
  person: { icon: User, color: "var(--c-person)", label: "Person" },
  company: { icon: Building2, color: "var(--c-company)", label: "Company" },
  department: { icon: Network, color: "var(--c-department)", label: "Department" },
  team: { icon: Users, color: "var(--c-team)", label: "Team" },
  project: { icon: FolderKanban, color: "var(--c-project)", label: "Project" },
  topic: { icon: Sparkles, color: "var(--c-topic)", label: "Topic" },
};

export function EntityIcon({ kind, size = "md" }: { kind: LandscapeKind; size?: "sm" | "md" }) {
  const e = ENTITY[kind];
  return (
    <span className={`ent ${size === "sm" ? "sm" : ""}`} style={{ "--ent": e.color } as React.CSSProperties} title={e.label}>
      <e.icon size={size === "sm" ? 12 : 15} aria-hidden />
    </span>
  );
}

export function Chip({ kind, label, sub, onClick, onRemove, past, removeLabel, badge, title, editable }: {
  kind?: LandscapeKind; label: string; sub?: string | null; onClick?: () => void; onRemove?: () => void; past?: boolean; removeLabel?: string;
  /** Shows a pencil so it's clear a click edits it. */
  editable?: boolean;
  /** A small tag after the label, e.g. "External". */
  badge?: string | null; title?: string;
}) {
  const e = kind ? ENTITY[kind] : null;
  const content = (
    <>
      {e && <e.icon size={13} style={{ color: e.color, flex: "none" }} aria-hidden />}
      <span>{label}</span>
      {badge && <span className="kind-tag">{badge}</span>}
      {sub && <span className="sub">{sub}</span>}
      {editable && <Pencil size={11} className="edit" aria-hidden />}
      {onRemove && (
        <span role="button" tabIndex={0} className="x" aria-label={removeLabel ?? `Remove ${label}`} title={removeLabel ?? `Remove ${label}`}
          onClick={(ev) => { ev.stopPropagation(); onRemove(); }}
          onKeyDown={(ev) => { if (ev.key === "Enter") { ev.stopPropagation(); onRemove(); } }}>
          <X size={12} />
        </span>
      )}
    </>
  );
  const cls = `chip ${past ? "past" : ""} ${badge ? "has-badge" : ""}`;
  return onClick ? <button type="button" className={cls} onClick={onClick} title={title}>{content}</button> : <span className={cls} title={title}>{content}</span>;
}

// ---------- Scales ----------

export const scaleColor = (v: number) =>
  v >= 2 ? "var(--scale-p2)" : v === 1 ? "var(--scale-p1)" : v === 0 ? "var(--scale-0)" : v === -1 ? "var(--scale-n1)" : "var(--scale-n2)";

export function ScalePill({ value, kind = "sentiment" }: { value: number; kind?: "sentiment" | "level" }) {
  const label = (kind === "sentiment" ? SENTIMENT_LABELS : LEVEL_LABELS)[value];
  return <span className="pill" style={{ "--pill": scaleColor(value) } as React.CSSProperties}>{label}</span>;
}

export function LevelMeter({ value }: { value: number }) {
  const on = value + 3; // -2 → 1 bar … 2 → 5 bars
  return (
    <span className="meter" style={{ "--pill": scaleColor(value) } as React.CSSProperties} title={LEVEL_LABELS[value]} aria-label={LEVEL_LABELS[value]}>
      {[1, 2, 3, 4, 5].map((i) => <i key={i} className={i <= on ? "on" : ""} />)}
    </span>
  );
}

export function ScaleSelect({ value, kind, onChange }: { value: number; kind: "sentiment" | "level"; onChange: (v: number) => void }) {
  const labels = kind === "sentiment" ? SENTIMENT_LABELS : LEVEL_LABELS;
  return (
    <select className="select" value={value} onChange={(e) => onChange(Number(e.target.value))} aria-label={kind === "sentiment" ? "Sentiment" : "Skill level"} style={{ width: 150 }}
      title={kind === "sentiment" ? "How they get along. Acquainted: they know each other, no strong feeling either way." : undefined}>
      {[2, 1, 0, -1, -2].map((v) => (
        <option key={v} value={v}>{v > 0 ? `+${v}` : v} · {labels[v]}</option>
      ))}
    </select>
  );
}

// ---------- Paths ----------

export function PersonPath({ path, thumbs, onOpen }: { path: PersonRef[]; thumbs: Record<string, string>; onOpen: (id: number) => void }) {
  return (
    <div className="path">
      {path.map((p, i) => (
        <span key={p.id} className="row" style={{ gap: 6 }}>
          {i > 0 && <span className="arrow">→</span>}
          <button type="button" className="step" onClick={() => onOpen(p.id)}>
            <Avatar id={p.id} name={p.name} src={thumbs[p.id]} size={20} />
            {p.name}
          </button>
        </span>
      ))}
    </div>
  );
}

// ---------- Menu ----------

export function Menu({ trigger, children }: { trigger: (toggle: () => void) => ReactNode; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => { window.removeEventListener("mousedown", onDown); window.removeEventListener("keydown", onKey); };
  }, [open]);
  return (
    <div className="menu-wrap" ref={ref}>
      {trigger(() => setOpen((o) => !o))}
      {open && <div className="menu" role="menu">{children(() => setOpen(false))}</div>}
    </div>
  );
}

export function Tabs<T extends string>({ value, tabs, onChange }: {
  value: T; tabs: { value: T; label: string; count?: number }[]; onChange: (v: T) => void;
}) {
  return (
    <div className="tabs" role="tablist">
      {tabs.map((t) => (
        <button key={t.value} type="button" role="tab" aria-selected={t.value === value} onClick={() => onChange(t.value)}>
          {t.label}
          {!!t.count && <span className="badge">{t.count}</span>}
        </button>
      ))}
    </div>
  );
}

// ---------- Dates ----------

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** "2026-03" or "2026-03-15" → "Mar 2026". */
export function monthYear(d?: string | null) {
  if (!d) return "";
  const m = Number(d.slice(5, 7));
  return m >= 1 && m <= 12 ? `${MONTHS[m - 1]} ${d.slice(0, 4)}` : d;
}
/** Today as YYYY-MM-DD in local time. */
export function today() {
  const n = new Date();
  return `${n.getFullYear()}-${String(n.getMonth() + 1).padStart(2, "0")}-${String(n.getDate()).padStart(2, "0")}`;
}
