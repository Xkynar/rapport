// Fields for shared tags (roles, interests) that suggest the ones already in
// use, so "developer" and "Developer" stay one. New ones are fine: just type.
import { useEffect, useId, useState, type InputHTMLAttributes } from "react";
import { api } from "../api";
import type { RoleCount } from "../types";

function tagStore(load: () => Promise<RoleCount[]>) {
  let cache: RoleCount[] | null = null;
  let pending: Promise<RoleCount[]> | null = null;
  const listeners = new Set<() => void>();
  const fetchAll = () => {
    pending ??= load().then((r) => { cache = r; return r; }).finally(() => { pending = null; });
    return pending;
  };
  /** Tags in use, shared by every field; refreshed by `forget`. */
  const use = (): RoleCount[] => {
    const [tags, setTags] = useState<RoleCount[]>(cache ?? []);
    useEffect(() => {
      let live = true;
      const refresh = () => { fetchAll().then((r) => { if (live) setTags(r); }).catch(() => {}); };
      if (!cache) refresh(); else setTags(cache);
      listeners.add(refresh);
      return () => { live = false; listeners.delete(refresh); };
    }, []);
    return tags;
  };
  /** Call after something may have added, renamed or removed a tag. */
  const forget = () => { cache = null; listeners.forEach((l) => l()); };
  return { use, forget };
}

const roles = tagStore(() => api.listRoles());
const interests = tagStore(() => api.listInterests());
export const useRoles = roles.use;
export const forgetRoles = roles.forget;
export const useInterests = interests.use;
export const forgetInterests = interests.forget;

type InputProps = { value: string; onChange: (v: string) => void } & Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange" | "list">;

function TagInput({ tags, value, onChange, ...rest }: InputProps & { tags: RoleCount[] }) {
  const id = useId();
  return (
    <>
      <input className="input" autoComplete="off" {...rest} list={id} value={value} onChange={(e) => onChange(e.target.value)} />
      <datalist id={id}>{tags.map((r) => <option key={r.name} value={r.name} />)}</datalist>
    </>
  );
}

export function RoleInput(props: InputProps) {
  return <TagInput tags={useRoles()} {...props} />;
}

export function InterestInput(props: InputProps) {
  return <TagInput tags={useInterests()} {...props} />;
}
