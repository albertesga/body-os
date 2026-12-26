// Own kinds of card with their fields, in Ajustes. A field with data is retired, never deleted.
import { useState } from "react";
import { api } from "../../../ipc/api";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { CardType } from "../../../ipc/bindings/learn/CardType";
import type { FieldDef } from "../../../ipc/bindings/learn/FieldDef";
import type { FieldKind } from "../../../ipc/bindings/learn/FieldKind";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";

const KIND: Record<FieldKind, string> = { text: "Una línea", long_text: "Un texto", list: "Una lista", url: "Un enlace", historical_date: "Una fecha histórica", rating: "Una nota de 1 a 5", choice: "Una opción entre varias" };

export function CardTypes({ state }: { state: LearnState }) {
  const load = useLoad(api.listCardTypes);
  const [editing, setEditing] = useState<CardType | "new" | null>(null);
  const own = (load.data ?? []).filter((t) => !t.isBuiltin);
  const nameOf = (id: string | null) => (id ? (state.domains.find((d) => d.id === id)?.name ?? id) : "Para todo");
  return (
    <section aria-label="Tipos de tarjeta propios">
      <h2>Tipos de tarjeta propios</h2>
      <p className="muted">Además de los que trae la app, con los campos que tú quieras.</p>
      <Problem text={load.error} />
      {editing ? (
        <TypeForm
          state={state}
          type={editing === "new" ? null : editing}
          onCancel={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            load.reload();
          }}
        />
      ) : (
        <>
          <ul className="rows">
            {own.map((t) => (
              <li key={t.id} className="row-line">
                <span>
                  <b>{t.label}</b> {nameOf(t.domainId)}:{" "}
                  {t.fields
                    .filter((f) => !f.archived)
                    .map((f) => f.label)
                    .join(", ")}
                </span>
                <button type="button" className="btn" aria-label={`Cambiar ${t.label}`} onClick={() => setEditing(t)}>
                  Cambiar
                </button>
              </li>
            ))}
          </ul>
          <button type="button" className="btn" onClick={() => setEditing("new")}>
            Nuevo tipo de tarjeta
          </button>
        </>
      )}
    </section>
  );
}

/** A field being edited: `id` keeps its place while it has no key yet. */
type Draft = FieldDef & { id: number };

/** A new field goes without a key: the engine gives it one that never changes afterwards. */
const toSave = (drafts: Draft[]): FieldDef[] =>
  drafts.map(({ key, label, kind, options, archived }) => ({ key, label: label.trim(), kind, ...(kind === "choice" && { options: (options ?? []).filter((o) => o.trim()) }), ...(archived && { archived }) }));

function TypeForm(props: { state: LearnState; type: CardType | null; onSaved: () => void; onCancel: () => void }) {
  const { type } = props;
  const [label, setLabel] = useState(type?.label ?? "");
  const [domainId, setDomainId] = useState(type ? type.domainId : (chosenDomains(props.state)[0]?.id ?? null));
  const [fields, setFields] = useState<Draft[]>(() => (type?.fields ?? [{ key: "", label: "", kind: "long_text" as const }]).map((f, id) => ({ ...f, id })));
  const { busy, error, act } = useAct();
  const change = (id: number, patch: Partial<Draft>) => setFields(fields.map((f) => (f.id === id ? { ...f, ...patch } : f)));
  const save = () => act(() => tools.saveCardType(type?.id ?? null, { domainId, label, fields: toSave(fields) }), props.onSaved);
  return (
    <form
      className="mini-form"
      aria-label={type ? `Cambiar ${type.label}` : "Nuevo tipo de tarjeta"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="pair">
        <label>
          Nombre
          <input autoFocus value={label} placeholder="Receta de discurso" onChange={(e) => setLabel(e.target.value)} />
        </label>
        {!type && (
          <label>
            Para
            <select value={domainId ?? ""} onChange={(e) => setDomainId(e.target.value || null)}>
              {chosenDomains(props.state).map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
              <option value="">Todos los temas</option>
            </select>
          </label>
        )}
      </div>
      <fieldset className="q">
        <legend>Sus campos</legend>
        <ul className="rows">
          {fields.map((f, i) => (
            <li key={f.id} className="field-row">
              <input aria-label={`Nombre del campo ${i + 1}`} disabled={f.archived} value={f.label} onChange={(e) => change(f.id, { label: e.target.value })} />
              <select aria-label={`Qué guarda el campo ${i + 1}`} disabled={!!f.key} value={f.kind} onChange={(e) => change(f.id, { kind: e.target.value as FieldKind })}>
                {(Object.keys(KIND) as FieldKind[]).map((k) => (
                  <option key={k} value={k}>
                    {KIND[k]}
                  </option>
                ))}
              </select>
              <button type="button" className="btn-text" aria-label={`${f.archived ? "Recuperar" : "Quitar"} el campo ${f.label || i + 1}`} onClick={() => (f.key ? change(f.id, { archived: !f.archived }) : setFields(fields.filter((x) => x.id !== f.id)))}>
                {f.archived ? "Recuperar" : "Quitar"}
              </button>
              {f.kind === "choice" && !f.archived && (
                <textarea aria-label={`Opciones del campo ${i + 1}`} rows={3} placeholder="Una opción en cada línea" value={(f.options ?? []).join("\n")} onChange={(e) => change(f.id, { options: e.target.value.split("\n") })} />
              )}
            </li>
          ))}
        </ul>
        {fields.some((f) => f.archived) && <p className="muted">Un campo quitado deja de pedirse. Las tarjetas que lo tenían lo conservan.</p>}
      </fieldset>
      <button type="button" className="btn" onClick={() => setFields([...fields, { id: Math.max(-1, ...fields.map((f) => f.id)) + 1, key: "", label: "", kind: "long_text" }])}>
        Añadir un campo
      </button>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar el tipo
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
