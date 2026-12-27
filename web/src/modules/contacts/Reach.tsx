/** The ways to reach someone, each opening the right program. */
export function Mail({ address }: { address: string }) {
  return <a href={`mailto:${encodeURIComponent(address).replace("%40", "@")}`}>{address}</a>;
}

export function Phone({ number }: { number: string }) {
  // The « (0) » of an international number is not dialled.
  const dialled = number.replace(/^(\+.*?)\(0\)/, "$1").replace(/[^+\d]/g, "");
  return dialled ? <a href={`tel:${dialled}`}>{number}</a> : <>{number}</>;
}
