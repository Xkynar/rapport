// "Coming up": birthdays and other personal dates in the next few weeks.
import { useEffect, useState } from "react";
import { Cake, CalendarHeart } from "lucide-react";
import { api } from "../../api";
import type { UpcomingDate } from "../../types";
import { useVault } from "../../context";
import { Avatar, Card, today } from "../../components/ui";
import { addDays, whenText } from "../../dates";

export const COMING_UP_DAYS = 30;

export default function ComingUp({ onOpen }: { onOpen: (personId: number) => void }) {
  const { thumbs, people } = useVault();
  const [items, setItems] = useState<UpcomingDate[] | null>(null);
  useEffect(() => { api.upcomingDates(today(), addDays(COMING_UP_DAYS)).then(setItems).catch(() => setItems([])); }, [people]);
  if (!items) return null;
  return (
    <Card title="Coming up" icon={CalendarHeart} count={items.length} className="coming-up">
      {!items.length && <p className="small muted" style={{ margin: 0 }}>Nothing in the next {COMING_UP_DAYS} days. Add birthdays and other dates on someone's Personal tab.</p>}
      <ul className="list plain-rows">
        {items.map((u, i) => (
          <li key={i} className="row coming-row" tabIndex={0} onClick={() => onOpen(u.person.id)} onKeyDown={(e) => e.key === "Enter" && onOpen(u.person.id)}>
            <Avatar id={u.person.id} name={u.person.name} src={thumbs[u.person.id]} size={28} />
            <div className="grow">
              <div className="small"><b>{u.person.name}</b> <span className="muted">· {u.title}{u.detail ? `, ${u.detail}` : ""}</span></div>
            </div>
            {u.kind !== "date" && <Cake size={14} className="faint" aria-hidden />}
            <span className={`xs ${whenText(u.date).startsWith("in") || whenText(u.date).startsWith("to") ? "accent-text" : "faint"}`}>{whenText(u.date)}</span>
          </li>
        ))}
      </ul>
    </Card>
  );
}
