/** How many cards of a topic are remembered, one mark for each. */
export function Seg(props: { known: number; of: number }) {
  return (
    <span className="seg" role="img" aria-label={`Recuerdas ${props.known} de ${props.of}`}>
      {Array.from({ length: props.of }, (_, i) => (
        <i key={i} data-k={i < props.known ? "" : undefined} />
      ))}
    </span>
  );
}
