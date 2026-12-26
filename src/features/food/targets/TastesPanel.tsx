// What the user likes and what they do not eat. A taste only changes the order; an exclusion
// blocks like an allergy. Each change is saved on its own.
import { useState, type FormEvent } from "react";
import type { ExclusionKind } from "../../../ipc/bindings/food/ExclusionKind";
import type { FoodExclusion } from "../../../ipc/bindings/food/FoodExclusion";
import type { FoodTastes } from "../../../ipc/bindings/food/FoodTastes";
import type { PreferenceLevel } from "../../../ipc/bindings/food/PreferenceLevel";
import type { PrepStyle } from "../../../ipc/bindings/food/PrepStyle";
import type { TasteSubject } from "../../../ipc/bindings/food/TasteSubject";
import type { FoodOrigin } from "../../../ipc/bindings/FoodOrigin";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { todayIso } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Chip } from "../../onboarding/steps";
import { FoodPicker } from "../foods/FoodPicker";
import { ORIGINS } from "../labels";
import { EXCLUSIONS, LEVELS, shortDate, TASTES } from "../toolLabels";

/** The ways of cooking the foods say; the others cannot be checked. */
const STYLES: Partial<Record<PrepStyle, string>> = { raw: "Crudo", boiled: "Hervido", grilled: "A la plancha", roasted: "Asado" };
const NONE = "";

export function TastesPanel() {
  const { data, error } = useLoad(foodApi.getTastes);
  const [fresh, setFresh] = useState<FoodTastes>();
  const t = fresh ?? data;
  return (
    <section className="learn-data" aria-labelledby="food-tastes">
      <h2 id="food-tastes">Gustos y lo que no comes</h2>
      <Problem text={error} />
      {t && (
        <>
          <Tastes tastes={t} onSaved={setFresh} />
          <Exclusions tastes={t} onSaved={setFresh} />
          <Suggestions tastes={t} onSaved={setFresh} />
        </>
      )}
    </section>
  );
}

type PartProps = { tastes: FoodTastes; onSaved: (t: FoodTastes) => void };

function LevelSelect(props: { label: string; value: PreferenceLevel | typeof NONE; disabled?: boolean; onChange: (l: PreferenceLevel) => void }) {
  return (
    <select aria-label={props.label} value={props.value} disabled={props.disabled} onChange={(e) => e.target.value && props.onChange(e.target.value as PreferenceLevel)}>
      {props.value === NONE && <option value={NONE}>Elegir…</option>}
      {TASTES.map((l) => (
        <option key={l} value={l}>
          {LEVELS[l]}
        </option>
      ))}
    </select>
  );
}

function Tastes({ tastes: t, onSaved }: PartProps) {
  const groups = useLoad(foodApi.listFoodGroups);
  const { busy, error, act } = useAct();
  const [group, setGroup] = useState("");
  const [style, setStyle] = useState("");
  const set = (subject: TasteSubject, level: PreferenceLevel) => void act(() => foodApi.setTaste(subject, level), onSaved);
  return (
    <section>
      <h3>Lo que te gusta</h3>
      <p>Cambia el orden de las recetas y de las propuestas. Lo que no te gusta sale más abajo, pero sale.</p>
      <Problem text={error ?? groups.error} />
      {t.tastes.length > 0 && (
        <ul className="rows" aria-label="Tus gustos">
          {t.tastes.map((x) => (
            <li key={JSON.stringify(x.subject)} className="row-line">
              <b>{x.name}</b>
              {x.level === "exclude" ? <em>{LEVELS.exclude}</em> : <LevelSelect label={`Cuánto te gusta: ${x.name}`} value={x.level} disabled={busy} onChange={(l) => set(x.subject, l)} />}
            </li>
          ))}
        </ul>
      )}
      <FoodPicker label="Un alimento que te gusta" busy={busy} onPick={(f) => set({ kind: "food", food_id: f.id }, "like")} />
      <div className="dish-form">
        <label>
          Un tipo de alimento
          <select value={group} disabled={busy} onChange={(e) => setGroup(e.target.value)}>
            <option value="">Elegir…</option>
            {groups.data?.map((g) => (
              <option key={g.id} value={g.id}>
                {g.name}
              </option>
            ))}
          </select>
        </label>
        {group && (
          <LevelSelect
            label="Cuánto te gusta ese tipo"
            value={NONE}
            disabled={busy}
            onChange={(l) => {
              set({ kind: "group", group_id: group }, l);
              setGroup("");
            }}
          />
        )}
        <label>
          Una forma de cocinar
          <select value={style} disabled={busy} onChange={(e) => setStyle(e.target.value)}>
            <option value="">Elegir…</option>
            {Object.entries(STYLES).map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        {style && (
          <LevelSelect
            label="Cuánto te gusta así"
            value={NONE}
            disabled={busy}
            onChange={(l) => {
              set({ kind: "cooked", style: style as PrepStyle }, l);
              setStyle("");
            }}
          />
        )}
      </div>
    </section>
  );
}

const exclusionText = (e: FoodExclusion) => [EXCLUSIONS[e.kind], e.ends_on && `hasta el ${shortDate(e.ends_on)}, incluido`, !e.active && "ya no cuenta", e.note].filter(Boolean).join(", ");

function Exclusions({ tastes: t, onSaved }: PartProps) {
  const { busy, error, act } = useAct();
  const [adding, setAdding] = useState(false);
  return (
    <section>
      <h3>Lo que no comes</h3>
      <p>Bloquea como una alergia: no sale en ninguna propuesta. Las alergias y tu forma de comer se cambian arriba. Lo ya planificado se queda, y la Semana avisa.</p>
      <Problem text={error} />
      {t.exclusions.length + t.restrictions.length > 0 && (
        <ul className="rows" aria-label="Lo que no comes">
          {t.exclusions.map((e) => (
            <li key={e.id} className="row-line">
              <span>
                <b>{e.name}</b>
                {exclusionText(e)}
              </span>
              <button type="button" className="btn-text" disabled={busy} aria-label={`Volver a comer ${e.name}`} onClick={() => void act(() => foodApi.removeExclusion(e.id), onSaved)}>
                Quitar
              </button>
            </li>
          ))}
          {t.restrictions.map((r) => (
            <li key={`r${r.index}`} className="row-line">
              <span>
                <b>{r.name}</b>
                {r.allergy ? "Alergia" : "Intolerancia"}, de Food OS{!r.blocks && ". Solo es una nota: no se puede comprobar en las recetas"}
              </span>
              <button type="button" className="btn-text" disabled={busy} aria-label={`Quitar ${r.name}`} onClick={() => void act(() => foodApi.removeRestriction(r.index, r.name), onSaved)}>
                Quitar
              </button>
            </li>
          ))}
        </ul>
      )}
      {adding ? (
        <NewExclusion
          onClose={() => setAdding(false)}
          onSaved={(x) => {
            setAdding(false);
            onSaved(x);
          }}
        />
      ) : (
        <button type="button" className="btn" onClick={() => setAdding(true)}>
          Añadir algo que no comes
        </button>
      )}
    </section>
  );
}

type What = "food" | "food_group" | "origin";

function NewExclusion(props: { onSaved: (t: FoodTastes) => void; onClose: () => void }) {
  const groups = useLoad(foodApi.listFoodGroups);
  const [what, setWhat] = useState<What>("food");
  const [chosen, setChosen] = useState<{ id: string; name: string }[]>([]);
  const [kind, setKind] = useState<ExclusionKind>("personal");
  const [until, setUntil] = useState("");
  const [note, setNote] = useState("");
  const { busy, error, act } = useAct();
  const today = todayIso();
  const toggle = (x: { id: string; name: string }) => setChosen(chosen.some((c) => c.id === x.id) ? chosen.filter((c) => c.id !== x.id) : [...chosen, x]);
  const chips = (all: { id: string; name: string }[], label: string) => (
    <div className="chips" role="group" aria-label={label}>
      {all.map((x) => (
        <Chip key={x.id} pressed={chosen.some((c) => c.id === x.id)} onClick={() => toggle(x)}>
          {x.name}
        </Chip>
      ))}
    </div>
  );
  const save = (e: FormEvent) => {
    e.preventDefault();
    void act(
      () => foodApi.addExclusions({ kind, scope: what, values: chosen.map((c) => c.id), note: note.trim() || null, ends_on: kind === "temporary" ? until : null }, today),
      props.onSaved,
    );
  };
  return (
    <form className="mini-form" aria-label="Algo que no comes" onSubmit={save}>
      <Picks
        label="Qué es"
        value={what}
        onChange={(w: What) => {
          setWhat(w);
          setChosen([]);
        }}
        options={[
          { id: "food", label: "Un alimento" },
          { id: "food_group", label: "Un tipo" },
          { id: "origin", label: "Un origen" },
        ]}
      />
      {what === "food" && (
        <>
          {chosen.length > 0 && chips(chosen, "Elegidos")}
          <FoodPicker label="Buscar el alimento" any onPick={(f) => !chosen.some((c) => c.id === f.id) && setChosen([...chosen, { id: f.id, name: f.name }])} />
        </>
      )}
      {what === "food_group" && (
        <>
          <Problem text={groups.error} />
          {chips(groups.data ?? [], "Tipos de alimento")}
          <p className="muted small">Son los tipos de la fuente de cada alimento. Si algo no tiene tipo, exclúyelo como alimento.</p>
        </>
      )}
      {what === "origin" &&
        chips(
          (Object.keys(ORIGINS) as FoodOrigin[]).map((id) => ({ id, name: ORIGINS[id] })),
          "Orígenes",
        )}
      <div className="pair">
        <label>
          Por qué
          <select value={kind} onChange={(e) => setKind(e.target.value as ExclusionKind)}>
            {(Object.keys(EXCLUSIONS) as ExclusionKind[]).map((k) => (
              <option key={k} value={k}>
                {EXCLUSIONS[k]}
              </option>
            ))}
          </select>
        </label>
        {kind === "temporary" && (
          <label>
            Hasta el
            <input type="date" min={today} value={until} required onChange={(e) => setUntil(e.target.value)} />
          </label>
        )}
        <label>
          Nota, si quieres
          <input value={note} maxLength={200} onChange={(e) => setNote(e.target.value)} />
        </label>
      </div>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || chosen.length === 0 || (kind === "temporary" && !until)}>
          No lo como
        </button>
        <button type="button" className="btn-text" onClick={props.onClose}>
          Cancelar
        </button>
      </div>
    </form>
  );
}

function Suggestions({ tastes: t, onSaved }: PartProps) {
  const { busy, error, act } = useAct();
  return (
    <section>
      <h3>Sugerencias</h3>
      <label className="wk-check">
        <input type="checkbox" checked={t.learning} disabled={busy} onChange={(e) => void act(() => foodApi.setLearning(e.target.checked, false), onSaved)} />
        Sugerirme gustos con lo que repito, quito o cambio
      </label>
      <p className="muted small">Se queda en este ordenador. Ningún gusto cambia sin que lo aceptes.</p>
      <Problem text={error} />
      {t.suggestions.length > 0 && (
        <ul className="rows" aria-label="Gustos sugeridos">
          {t.suggestions.map((s) => (
            <li key={s.id} className="row-line">
              <span>
                <b>
                  {s.name}: {LEVELS[s.proposed].toLowerCase()}
                </b>
                {s.reason}
              </span>
              <div className="row">
                <button type="button" className="btn" disabled={busy} aria-label={`Aceptar ${s.name}`} onClick={() => void act(() => foodApi.decideSuggestion(s.id, true), onSaved)}>
                  Sí
                </button>
                <button type="button" className="btn-text" disabled={busy} aria-label={`Descartar ${s.name}`} onClick={() => void act(() => foodApi.decideSuggestion(s.id, false), onSaved)}>
                  No
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
      {!t.learning && t.observed > 0 && (
        <Fold summary="Lo que se observó antes">
          <p>Sigue guardado y no se usa.</p>
          <button type="button" className="btn" disabled={busy} onClick={() => void act(() => foodApi.setLearning(false, true), onSaved)}>
            Borrar lo observado
          </button>
        </Fold>
      )}
    </section>
  );
}
