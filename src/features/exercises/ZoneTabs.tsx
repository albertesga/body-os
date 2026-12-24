import { ZONES, ZONE_LABELS, type Zone } from "../../shared/zones";

/** One tab per zone; tapping the active one shows everything again. */
export function ZoneTabs(props: { zone: Zone | undefined; onChange: (zone: Zone | undefined) => void }) {
  return (
    <div className="zone-tabs" role="group" aria-label="Zona" data-on={props.zone !== undefined || undefined}>
      {ZONES.map((z) => (
        <button key={z} type="button" data-zone={z} aria-pressed={props.zone === z} onClick={() => props.onChange(props.zone === z ? undefined : z)}>
          {ZONE_LABELS[z]}
        </button>
      ))}
    </div>
  );
}
