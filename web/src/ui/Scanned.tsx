import { type Ref, useMemo } from "react";
import { encode } from "uqr";

/** A text for the camera of a phone: a QR code. */
export function Scanned({
  text,
  label,
  className,
  ref,
}: {
  text: string;
  label: string;
  className?: string;
  ref?: Ref<SVGSVGElement>;
}) {
  const { size, path } = useMemo(() => {
    const { data, size } = encode(text, { ecc: "M", border: 3 });
    const path = data.flatMap((line, y) =>
      line.flatMap((dark, x) => (dark ? [`M${x} ${y}h1v1h-1z`] : [])),
    );
    return { size, path: path.join("") };
  }, [text]);
  return (
    <svg
      ref={ref}
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      role="img"
      aria-label={label}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}
