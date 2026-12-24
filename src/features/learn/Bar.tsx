/** How much of something there is. The figures always go next to it in words. */
export const Bar = ({ value, of }: { value: number; of: number }) => (
  <span className="bar-track" aria-hidden="true">
    <i style={{ width: `${of > 0 ? Math.min(100, (value / of) * 100) : 0}%` }} />
  </span>
);
