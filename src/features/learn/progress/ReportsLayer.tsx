// The report of a month or of a year. A saved one never changes: preparing the same period
// again makes another.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { Finding } from "../../../ipc/bindings/learn/Finding";
import type { Report } from "../../../ipc/bindings/learn/Report";
import { tools } from "../../../ipc/learnTools";
import { addMonths, monthLabel, todayIso } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { cardsText, countOf, domainLook, longDate, STATUS } from "../labels";
import type { KnowledgeStatus } from "../../../ipc/bindings/learn/KnowledgeStatus";
import { DomainFigures } from "./figures";

const list = () => tools.listReports();
const upperFirst = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
const nameOf = (r: { kind: string; periodStart: string }) => (r.kind === "monthly" ? upperFirst(monthLabel(r.periodStart)) : r.periodStart.slice(0, 4));

/** The last twelve months and the years they are in. */
function periods(today: string) {
  const months = Array.from({ length: 12 }, (_, i) => addMonths(today, -i));
  const years = [...new Set(months.map((m) => Number(m.slice(0, 4))))];
  return {
    months: months.map((m) => ({ id: m.slice(0, 7), label: upperFirst(monthLabel(m)) })),
    years: years.map((y) => ({ id: String(y), label: String(y) })),
  };
}

export function ReportsLayer(props: { onClose: () => void; onOpen: (id: number) => void }) {
  const load = useLoad(list);
  const { months, years } = periods(todayIso());
  const [period, setPeriod] = useState(months[0]!.id);
  const { busy, error, act } = useAct();
  const make = () => {
    const [year, month] = period.split("-").map(Number);
    return act(
      () => tools.makeReport(year!, month ?? null),
      (r) => {
        load.reload();
        props.onOpen(r.id);
      },
    );
  };
  return (
    <Layer label="Informes" onClose={props.onClose}>
      <div className="wide-sheet narrow">
        <h1>Informes</h1>
        <p className="lead">Lo hecho, lo recordado y lo usado en un mes o en un año. Una vez guardado, no cambia.</p>
        <form
          className="row"
          onSubmit={(e) => {
            e.preventDefault();
            void make();
          }}
        >
          <select aria-label="De cuándo" value={period} onChange={(e) => setPeriod(e.target.value)}>
            <optgroup label="Un mes">
              {months.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </optgroup>
            <optgroup label="Un año">
              {years.map((y) => (
                <option key={y.id} value={y.id}>
                  {y.label}
                </option>
              ))}
            </optgroup>
          </select>
          <button type="submit" className="btn btn-primary" disabled={busy}>
            Preparar el informe
          </button>
        </form>
        <Problem text={error ?? load.error} />
        {load.data && load.data.length > 0 && (
          <section>
            <h2>Guardados</h2>
            <ul className="rows">
              {load.data.map((r) => (
                <li key={r.id}>
                  <button type="button" onClick={() => props.onOpen(r.id)}>
                    <b>{nameOf(r)}</b>
                    <span>Del {longDate(r.generatedAt)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </Layer>
  );
}

export function ReportLayer(props: { id: number; state: LearnState; onClose: () => void; onOpenCard: (id: number) => void }) {
  const load = useLoad(useCallback(() => tools.getReport(props.id), [props.id]));
  const [file, setFile] = useState<string>();
  const { busy, error, act } = useAct();
  const r = load.data;
  return (
    <Layer label={r ? `Informe de ${nameOf(r.report)}` : "Informe"} onClose={props.onClose}>
      <div className="wide-sheet">
        <Problem text={load.error} />
        {r && (
          <>
            <h1>{nameOf(r.report)}</h1>
            <p className="muted">Guardado el {longDate(r.generatedAt)}, con lo que había ese día.</p>
            <Sheet report={r.report} domains={props.state.domains} onOpenCard={props.onOpenCard} />
            <Problem text={error} />
            {file && (
              <p className="banner banner-ok" role="status">
                Guardado como «{file}».
              </p>
            )}
            <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.exportReport(props.id), (name) => setFile(name ?? undefined))}>
              Guardarlo en un fichero
            </button>
          </>
        )}
      </div>
    </Layer>
  );
}

function Sheet({ report: r, domains, onOpenCard }: { report: Report; domains: LearnState["domains"]; onOpenCard: (id: number) => void }) {
  const name = (id: string) => domains.find((d) => d.id === id)?.name ?? id;
  const a = r.activity;
  const done = [
    a.focusSessions > 0 && countOf(a.focusSessions, "sesión de estudio", "sesiones de estudio"),
    a.videoSessions > 0 && countOf(a.videoSessions, "vídeo estudiado", "vídeos estudiados"),
    a.reviews > 0 && countOf(a.reviews, "repaso", "repasos"),
    a.applications > 0 && countOf(a.applications, "vez que has usado algo", "veces que has usado algo"),
    a.captured > 0 && `${cardsText(a.captured)} tuyas`,
  ].filter(Boolean);
  return (
    <>
      <p className="lead">{done.length > 0 ? `${done.join(", ")}.` : "No hay nada registrado en este periodo."}</p>
      {r.domains.map((d) => {
        const reached = r.statusReached.filter((s) => s.domainId === d.domainId);
        return (
          <section key={d.domainId} className="report-domain" data-domain={domainLook(d.domainId)} aria-label={d.domainName}>
            <h2>{d.domainName}</h2>
            <DomainFigures data={d} />
            {reached.length > 0 && <p>Tarjetas que han avanzado: {reached.map((s) => `${s.count} en «${STATUS[s.status as KnowledgeStatus] ?? s.status}»`).join(", ")}.</p>}
          </section>
        );
      })}
      {r.applications.length > 0 && (
        <section>
          <h2>Lo que has usado</h2>
          <ul className="rows">
            {r.applications.map((u, i) => (
              <li key={i}>
                <button type="button" onClick={() => onOpenCard(u.itemId)}>
                  <b>{u.itemTitle}</b>
                  <span>
                    {u.description || name(u.domainId)}, {longDate(u.occurredOn)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {(r.goals.active > 0 || r.goals.paused > 0 || r.goals.achievedInPeriod.length > 0) && (
        <section>
          <h2>Metas</h2>
          <p>{[r.goals.active > 0 && `${r.goals.active} en marcha`, r.goals.paused > 0 && `${r.goals.paused} en pausa`].filter(Boolean).join(" y ")}</p>
          <ul>
            {r.goals.achievedInPeriod.map((g) => (
              <li key={g.id}>Conseguida: {g.title}</li>
            ))}
          </ul>
        </section>
      )}
      <Findings title="Qué conviene mirar" items={r.findings.attention} />
      <Findings title="Ideas para seguir" items={r.findings.suggestions} />
      {r.yearly && <Year yearly={r.yearly} name={name} onOpenCard={onOpenCard} />}
      {r.milestones.length > 0 && (
        <section>
          <h2>Hitos</h2>
          <ul>
            {r.milestones.map((m, i) => (
              <li key={i}>
                {longDate(m.date)}: {m.title}
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

function Findings({ title, items }: { title: string; items: Finding[] }) {
  if (items.length === 0) return null;
  return (
    <section>
      <h2>{title}</h2>
      <ul>
        {items.map((f) => (
          <li key={`${f.ruleId}-${f.domainId}`}>
            {f.text} <span className="muted">({f.data})</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Year({ yearly: y, name, onOpenCard }: { yearly: NonNullable<Report["yearly"]>; name: (id: string) => string; onOpenCard: (id: number) => void }) {
  return (
    <>
      {y.strongestRetention.length > 0 && (
        <section>
          <h2>Lo que has recordado después de más tiempo</h2>
          <ul className="rows">
            {y.strongestRetention.map((x) => (
              <li key={x.itemId}>
                <button type="button" onClick={() => onOpenCard(x.itemId)}>
                  <b>{x.title}</b>
                  <span>La recordaste después de {countOf(Math.round(x.intervalDays), "día", "días")}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {(y.capturedByMonth.length > 0 || y.connectionsCreated > 0) && (
        <Fold summary="Tarjetas y conexiones que has creado">
          <ul>
            {y.capturedByMonth.map((m) => (
              <li key={`${m.month}-${m.domainId}`}>
                {upperFirst(monthLabel(`2000-${String(m.month).padStart(2, "0")}-01`).split(" ")[0]!)}, {name(m.domainId)}: {cardsText(m.count)}
              </li>
            ))}
            {y.connectionsCreated > 0 && <li>{countOf(y.connectionsCreated, "conexión", "conexiones")}</li>}
          </ul>
        </Fold>
      )}
      {y.englishSelfAssessments.length > 0 && (
        <Fold summary="El nivel de inglés que te has puesto tú">
          <ul>
            {y.englishSelfAssessments.map((s, i) => (
              <li key={i}>
                {longDate(s.date)}: {s.level}
              </li>
            ))}
          </ul>
        </Fold>
      )}
    </>
  );
}
