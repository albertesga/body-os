// Body OS report template. All texts and numbers come pre-formatted from Rust
// (`view.rs`); this file only lays them out. It reads nothing but /data.json and the
// SVG figures the renderer provides.
#let d = json("/data.json")

#let ink = rgb("#1f2933")
#let muted = rgb("#5f6b78")
#let line-c = rgb("#d9dee3")
#let soft = rgb("#f3f5f7")
#let accent = rgb("#0f766e")
#let accent-soft = rgb("#e7f3f1")

#let tag-style = (
  improved: (sym: "↑", fill: rgb("#e3f2ee"), stroke: rgb("#0f766e")),
  worsened: (sym: "↓", fill: rgb("#fbeceb"), stroke: rgb("#b4413a")),
  nsig: (sym: "≈", fill: rgb("#f4f1e6"), stroke: rgb("#8a7a3d")),
  same: (sym: "=", fill: soft, stroke: rgb("#7b8794")),
  neutral: (sym: "~", fill: soft, stroke: rgb("#7b8794")),
  toward: (sym: "→", fill: soft, stroke: rgb("#7b8794")),
  away: (sym: "←", fill: soft, stroke: rgb("#7b8794")),
  nodata: (sym: "–", fill: white, stroke: rgb("#b8c0c8")),
)

#let status(tag, label) = {
  let s = tag-style.at(tag)
  box(
    inset: (x: 4pt, y: 2pt),
    radius: 2pt,
    fill: s.fill,
    stroke: 0.5pt + s.stroke,
    text(size: 7.5pt, fill: ink)[#strong(s.sym) #label],
  )
}

#set document(title: d.kind + " · " + d.period, author: "Body OS")
#set text(font: "Inter", size: 9pt, fill: ink, lang: "es")
#set par(justify: false, leading: 0.6em)
#set heading(numbering: "1.")
#show heading.where(level: 1): it => {
  block(above: 22pt, below: 10pt, sticky: true, {
    text(size: 15pt, weight: "bold", fill: ink, it)
    v(-4pt)
    line(length: 100%, stroke: 1.2pt + accent)
  })
}
#show heading.where(level: 2): it => block(above: 12pt, below: 6pt, sticky: true, text(size: 11pt, weight: "semibold", fill: accent, it))
#show heading.where(level: 3): it => block(above: 10pt, below: 4pt, sticky: true, text(size: 9.5pt, weight: "semibold", it))

#set table(stroke: (x, y) => (bottom: if y == 0 { 0.8pt + ink } else { 0.4pt + line-c }), inset: (x: 5pt, y: 4pt))
#show table.cell.where(y: 0): set text(weight: "semibold", size: 8pt)

#set page(
  paper: "a4",
  margin: (top: 2.2cm, bottom: 2cm, x: 1.8cm),
  header: context {
    if counter(page).get().first() > 1 {
      set text(size: 7.5pt, fill: muted)
      grid(columns: (1fr, auto), [*Body OS* · #d.kind · #d.period], [Generado el #d.generated])
      v(-6pt)
      line(length: 100%, stroke: 0.4pt + line-c)
    }
  },
  footer: context {
    set text(size: 7pt, fill: muted)
    line(length: 100%, stroke: 0.4pt + line-c)
    v(-6pt)
    grid(
      columns: (1fr, auto),
      [Reglas de métricas v#d.metric_version · formato v#d.format_version · Body OS no diagnostica ni sustituye a un profesional de la salud.],
      [#counter(page).display() / #counter(page).final().first()],
    )
  },
)

// ---------- Cover ----------
#block(width: 100%, inset: (x: 0pt, y: 0pt), {
  v(1.2cm)
  text(size: 10pt, weight: "semibold", fill: accent, tracking: 1pt, upper("Body OS"))
  v(2pt)
  text(size: 28pt, weight: "bold", d.kind)
  v(-8pt)
  text(size: 20pt, fill: muted, d.period)
  v(16pt)
  line(length: 100%, stroke: 1.5pt + accent)
  v(8pt)
  grid(
    columns: (auto, 1fr),
    column-gutter: 14pt,
    row-gutter: 7pt,
    text(fill: muted)[Periodo], d.period_range,
    text(fill: muted)[Datos hasta], [#d.data_until #if d.partial [ (periodo en curso)]],
    text(fill: muted)[Generado], d.generated,
    text(fill: muted)[Unidad de peso], d.weight_unit,
    text(fill: muted)[Registros de origen], [#d.sources guardados en la instantánea del informe],
  )
  v(18pt)
  block(fill: soft, inset: 10pt, radius: 3pt, width: 100%, {
    text(weight: "semibold")[Cómo leer este informe]
    v(2pt)
    set text(size: 8.5pt)
    [Todos los datos salen de tu historial guardado en este equipo y se congelaron al generar el informe. No hay puntuación global: cada métrica se compara solo consigo misma, con la misma fuente, lado y método.]
    v(4pt)
    [#d.compare_text]
    v(6pt)
    grid(
      columns: (auto, 1fr),
      column-gutter: 8pt,
      row-gutter: 5pt,
      status("improved", "Mejora observada"), [Cambio en el sentido de mejora que supera el error de medición verificado. Sin dato de fiabilidad se indica «sin dato de fiabilidad».],
      status("nsig", "Posiblemente no significativo"), [El cambio no supera el error de medición conocido (MDC95).],
      status("same", "Sin variación"), [Igual a la precisión mostrada.],
      status("worsened", "Deterioro observado"), [Cambio en el sentido contrario a la mejora que supera el error de medición verificado. Sin dato de fiabilidad se indica «sin dato de fiabilidad».],
      status("neutral", "Sin valoración"), [Métrica sin sentido de mejora (peso, cintura…) y sin objetivo.],
      status("toward", "Hacia / lejos de tu objetivo"), [Métrica sin sentido de mejora con objetivo activo: solo dice si se acerca o se aleja de él.],
      status("nodata", "Sin datos suficientes"), [Falta uno de los dos valores: no se concluye nada.],
    )
  })
})
#v(14pt)
#text(size: 11pt, weight: "semibold")[Contenido]
#outline(title: none, depth: 1, indent: 0pt)
#pagebreak()

// ---------- helpers ----------
#let kv-table(rows) = table(
  columns: (1fr, auto),
  stroke: (x, y) => (bottom: 0.4pt + line-c),
  ..rows.map(r => (r.at(0), align(right, strong(r.at(1))))).flatten(),
)

#let empty(t) = block(fill: soft, inset: 8pt, radius: 3pt, width: 100%, text(fill: muted, t))

#let series-block(s) = block(breakable: false, below: 14pt, {
  grid(
    columns: (1fr, auto),
    text(weight: "semibold", size: 10pt, s.title),
    align(right)[#text(size: 13pt, weight: "bold", s.value) #if s.value_date != "" { text(size: 7.5pt, fill: muted)[\ #s.value_date] }],
  )
  text(size: 7.5pt, fill: muted, s.notes.join(" · "))
  if s.chart != none {
    v(2pt)
    image(s.chart, width: 100%)
  } else {
    v(2pt)
    text(size: 7.5pt, fill: muted)[Un solo registro en el gráfico: sin línea de evolución.]
  }
  if s.monthly.len() > 0 {
    v(2pt)
    text(size: 7.5pt, fill: muted)[Valor por mes: ] + text(size: 7.5pt, s.monthly.map(m => m.month + " " + m.value).join(" · "))
  }
  v(4pt)
  table(
    columns: (1.5fr, 0.9fr, 1fr, 0.9fr, 0.6fr, 2fr),
    table.header([Referencia], [Fecha], [Valor], [Cambio], [%], [Estado]),
    ..s.comparisons.map(c => (c.reference, c.date, c.value, c.abs, c.pct, status(c.tag, c.status))).flatten(),
  )
  if s.trend != none {
    v(2pt)
    [Inicio → final del año (#s.points_in_period medidas): #status(s.trend_tag, s.trend)]
  }
})

// ---------- 1. Summary ----------
= #if d.monthly [Resumen del mes] else [Resumen del año]
#grid(
  columns: (1fr, 1fr),
  column-gutter: 18pt,
  kv-table(d.facts),
  {
    text(weight: "semibold")[Cambios frente a #if d.monthly [el mes anterior] else [el año anterior]]
    v(2pt)
    if d.changes.len() == 0 { empty(d.none_text) } else {
      for g in d.changes {
        block(below: 6pt)[#status(g.tag, g.label) \ #text(size: 8.5pt, g.items.join(", "))]
      }
    }
  },
)

// ---------- 2–3. Training and adherence ----------
#if d.monthly [
  = Entrenamientos realizados
  #if d.sessions.len() == 0 { empty(d.none_text) } else {
    table(
      columns: (auto, 1.3fr, auto, auto, 2.4fr),
      table.header([Fecha], [Sesión], [Duración], [Series], [Ejercicios]),
      ..d.sessions.flatten().map(x => text(size: 8pt, x)),
    )
    text(size: 7.5pt, fill: muted)[Series: series de trabajo completadas, sin calentamiento. El tonelaje no se suma entre ejercicios distintos.]
  }

  = Adherencia semanal
  #if d.adherence.all(w => w.ratio == none) and d.adherence.all(w => w.text == "Sin plan") { empty("Sin sesiones planificadas en el calendario este mes.") }
  #table(
    columns: (1.3fr, 2fr, 1.2fr),
    table.header([Semana], [Sesiones planificadas], []),
    ..d.adherence.map(w => (w.week, w.text, if w.ratio == none { [] } else {
      box(width: 100%, height: 6pt, radius: 2pt, fill: soft, box(width: w.ratio * 100%, height: 6pt, radius: 2pt, fill: accent))
    })).flatten(),
  )
  #text(size: 7.5pt, fill: muted)[Semanas de lunes a domingo, contando solo los días del mes. Una semana sin sesiones planificadas es «Sin plan», no 0 %. Las sesiones posteriores a la fecha de los datos son pendientes.]
] else [
  = Entrenamiento acumulado
  #table(
    columns: (1fr, 1fr, 1fr, 1fr, 1.4fr),
    table.header([Mes], [Sesiones], [Tiempo], [Series], [Planificadas completadas]),
    ..d.months.flatten(),
  )
]

// ---------- Metric sections ----------
#for sec in d.sections [
  = #sec.title
  #if sec.at("map", default: none) != none [
    #grid(
      columns: (1.1fr, 1fr),
      column-gutter: 14pt,
      image(sec.map, width: 100%),
      {
        text(weight: "semibold")[Mapa del periodo]
        v(2pt)
        for l in sec.legend [
          #box(image(l.at(0), height: 7pt)) #text(size: 8pt, l.at(1)) \
        ]
        v(4pt)
        text(size: 7.5pt, fill: muted)[Estado de tus datos en el periodo, no tamaño ni activación muscular. La tendencia usa solo el 1RM estimado del ejercicio de referencia de cada músculo (≥ 4 sesiones).]
      },
    )
    #if sec.muscles.len() > 0 {
      table(
        columns: (1.6fr, auto, auto, 1.3fr, 1.8fr),
        table.header([Región], [Directas], [Indirectas], [Actividad], [Tendencia de fuerza]),
        ..sec.muscles.flatten().map(x => text(size: 8pt, x)),
      )
    }
  ]
  #if sec.empty != none { empty(sec.empty) }
  #for sub in sec.subsections [
    #if sub.note != none [
      == #sub.name
      #empty(sub.note)
    ] else if sub.series.len() > 0 [
      == #sub.name
      #for s in sub.series { series-block(s) }
    ]
  ]
]

// ---------- Goals ----------
= #if d.monthly [Objetivos y retos] else [Objetivos completados y pendientes]
#if d.goals.len() == 0 { empty("Sin objetivos en este periodo.") }
#for g in d.goals {
  block(breakable: false, below: 10pt, inset: 8pt, radius: 3pt, stroke: 0.5pt + line-c, width: 100%, {
    grid(columns: (1fr, auto), text(weight: "semibold", g.title), text(size: 8pt, fill: muted, g.status))
    v(3pt)
    if g.pct != none {
      box(width: 100%, height: 7pt, radius: 3pt, fill: soft, box(width: g.pct * 1%, height: 7pt, radius: 3pt, fill: accent))
      v(1pt)
      text(size: 8pt)[#g.pct % · #g.progress]
    } else {
      text(size: 8pt, g.progress)
    }
    if g.state != none { text(size: 8pt, fill: muted)[ · #g.state] }
    if g.detail != "" { linebreak(); text(size: 7.5pt, fill: muted, g.detail) }
  })
}
#text(size: 7.5pt, fill: muted)[Estado y progreso a la fecha de generación; intentos, etapas y fechas de completado, del periodo.]

// ---------- Records ----------
= #if d.monthly [Marcas personales] else [Mejores resultados]
#if d.records.len() == 0 { empty("Ninguna serie superó su mejor valor anterior en este periodo.") } else {
  table(
    columns: (1.5fr, 1.3fr, 1.3fr, 1.6fr),
    table.header([Serie], [Marca], [Marca anterior], [Estado]),
    ..d.records.flatten().map(x => text(size: 8pt, x)),
  )
  text(size: 7.5pt, fill: muted)[Una primera medida no cuenta como marca. Una marca dentro del error de medición se indica como posiblemente no significativa.]
}

// ---------- Missing ----------
= Métricas que faltan por medir
#if d.missing.len() == 0 { empty("Todas las métricas vigentes tienen al menos un resultado en el periodo.") }
#for m in d.missing [
  == #m.section
  #text(size: 8.5pt, m.items.join(" · "))
]

// ---------- Priorities ----------
= Próximas prioridades
#text(size: 8pt, fill: muted)[Solo hechos derivados de tus datos, cada uno con su regla. No son consejos de entrenamiento.]
#v(4pt)
#if d.priorities.len() == 0 { empty("Sin prioridades derivadas de tus datos.") }
#for p in d.priorities {
  block(below: 7pt, inset: (left: 8pt, y: 3pt), stroke: (left: 2pt + accent), {
    text(weight: "semibold", p.subject)
    if p.date != none { text(fill: muted)[ · #p.date] }
    if p.detail != none { text(fill: muted)[ · #p.detail] }
    linebreak()
    text(size: 7.5pt, fill: muted, p.rule)
  })
}
