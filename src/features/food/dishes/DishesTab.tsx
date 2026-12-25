// Mis platos: the ones the user has made, and the ways to make another.
import { useState } from "react";
import { foodApi } from "../../../ipc/foodApi";
import { EmptyState } from "../../../app/EmptyState";
import { Picks, Problem } from "../../../shared/bits";
import { useLoad } from "../../../shared/useLoad";
import { kcalText, plain, proteinText, servingsText } from "../labels";
import type { DishStart } from "./DishEditor";

type Show = "all" | "favorite" | "archived";

export function DishesTab(props: { version: number; onOpen: (d: DishStart) => void; onPropose: () => void }) {
  return <List key={props.version} {...props} />;
}

function List(props: { onOpen: (d: DishStart) => void; onPropose: () => void }) {
  const { data, error } = useLoad(foodApi.listDishes);
  const [text, setText] = useState("");
  const [show, setShow] = useState<Show>("all");
  const [tag, setTag] = useState("");
  const all = data ?? [];
  const tags = [...new Set(all.flatMap((d) => d.tags))].sort((a, b) => a.localeCompare(b, "es"));
  const wanted = plain(text.trim());
  const list = all.filter((d) => d.archived === (show === "archived") && (show !== "favorite" || d.favorite) && (!tag || d.tags.includes(tag)) && (!wanted || plain(d.name).includes(wanted)));
  if (error) return <Problem text={error} />;
  if (!data) return <p className="loading">Cargando…</p>;
  if (all.length === 0)
    return (
      <EmptyState title="Todavía no tienes platos tuyos" action={{ label: "Crear un plato", onClick: () => props.onOpen({ kind: "new" }) }} other={{ label: "Proponme uno", onClick: props.onPropose }}>
        Hazlos desde cero, abre una receta y pulsa «Hacer mi versión», o pide una propuesta con lo que tienes en casa.
      </EmptyState>
    );
  return (
    <>
      <div className="find">
        <input type="search" aria-label="Buscar en mis platos" placeholder="Buscar en mis platos" value={text} onChange={(e) => setText(e.target.value)} />
        <Picks
          label="Cuáles"
          value={show}
          onChange={setShow}
          options={[{ id: "all" as Show, label: "Todos" }, { id: "favorite", label: "Preferidos" }, ...(all.some((d) => d.archived) ? [{ id: "archived" as Show, label: "Archivados" }] : [])]}
        />
        {tags.length > 0 && (
          <select aria-label="Etiqueta" value={tag} onChange={(e) => setTag(e.target.value)}>
            <option value="">Todas las etiquetas</option>
            {tags.map((t) => (
              <option key={t}>{t}</option>
            ))}
          </select>
        )}
      </div>
      {list.length === 0 && <p>Ningún plato con ese filtro.</p>}
      <ul className="rows" aria-label="Mis platos">
        {list.map((d) => (
          <li key={d.id}>
            <button type="button" onClick={() => props.onOpen({ kind: "dish", id: d.id })}>
              <b>{d.name}</b>
              <span>
                {[`${kcalText(d.energy_kcal)} y ${proteinText(d.protein_g)} por ración`, `salen ${servingsText(d.servings)}`, d.adapted_from && `de «${d.adapted_from}»`, d.tags.join(", ")].filter(Boolean).join(". ")}
              </span>
              {d.favorite && <em>Preferido</em>}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
