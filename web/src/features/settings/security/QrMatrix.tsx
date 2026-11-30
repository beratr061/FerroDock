const QUIET_ZONE = 4;

export function QrMatrix({ rows, label }: { rows: string[]; label: string }) {
  const size = rows.length + QUIET_ZONE * 2;
  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${size} ${size}`}
      shapeRendering="crispEdges"
      className="size-48 rounded-control bg-qr-quiet"
    >
      {rows.flatMap((row, y) =>
        [...row].map((cell, x) =>
          cell === "1" ? (
            <rect key={`${x}-${y}`} x={x + QUIET_ZONE} y={y + QUIET_ZONE} width={1} height={1} className="fill-qr-module" />
          ) : null,
        ),
      )}
    </svg>
  );
}
