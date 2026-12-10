# Vocabulario de músculos (ids)

Ids en kebab-case inglés; etiqueta española para la UI. Ampliar solo con revisión.

| id | es | grupo (para volumen semanal) |
|---|---|---|
| pectoralis-major | Pectoral mayor | chest |
| deltoid-anterior | Deltoides anterior | shoulders |
| deltoid-lateral | Deltoides lateral | shoulders |
| deltoid-posterior | Deltoides posterior | shoulders |
| latissimus-dorsi | Dorsal ancho | back |
| trapezius | Trapecio | back |
| rhomboids | Romboides | back |
| erector-spinae | Erectores espinales | lower-back |
| biceps-brachii | Bíceps braquial | arms |
| brachialis | Braquial | arms |
| triceps-brachii | Tríceps braquial | arms |
| forearm-flexors | Flexores del antebrazo | forearms |
| forearm-extensors | Extensores del antebrazo | forearms |
| rectus-abdominis | Recto abdominal | core |
| obliques | Oblicuos | core |
| transversus-abdominis | Transverso abdominal | core |
| quadriceps | Cuádriceps | quads |
| hamstrings | Isquiotibiales | hamstrings |
| gluteus-maximus | Glúteo mayor | glutes |
| gluteus-medius | Glúteo medio | glutes |
| adductors | Aductores | adductors |
| gastrocnemius | Gastrocnemio | calves |
| soleus | Sóleo | calves |
| tibialis-anterior | Tibial anterior | shins |

El campo "grupo" es el que usa performance-analytics para contar series por grupo muscular.

El mapa corporal usa regiones más finas (p. ej. `pectoralis-major-clavicular`,
`trapezius-upper`) definidas en `data/anatomy/regions.json`; cada región apunta a uno de estos
ids con `muscle_id`, así que ejercicios y volumen siguen usando esta lista.

## Fuentes
- **C** Haff GG, Triplett NT (eds.). NSCA Essentials of Strength Training and Conditioning, 4.ª ed. Human Kinetics, 2016 (técnica de ejercicios y anatomía funcional).
