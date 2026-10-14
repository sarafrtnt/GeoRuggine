
function TrajectoryPanel({
  trajectory,
  title = "Traiettoria viaggio corrente",
  emptyMessage = "Nessuna posizione disponibile per il viaggio corrente."
}) {
  const points = Array.isArray(trajectory)
    ? trajectory
    : [];

  const pointCount = points.length;

  const sortedPoints = [...points].sort(
    (a, b) =>
      Number(a.timestamp) - Number(b.timestamp)
  );

  return (
    <section className="stats-panel">

      <div className="trajectory-header">
        <div>
          <p className="trajectory-eyebrow">
            Percorso
          </p>

          <h2>{title}</h2>
        </div>

        <span className="trajectory-count">
          {pointCount === 1
            ? "1 punto"
            : `${pointCount} punti`}
        </span>
      </div>

      {pointCount === 0 ? (
        <p className="trajectory-empty">
          {emptyMessage}
        </p>
      ) : (
        <div className="trajectory-table-wrapper">
          <table className="trajectory-table">
            <thead>
              <tr>
                <th>Data e ora</th>
                <th>Latitudine</th>
                <th>Longitudine</th>
              </tr>
            </thead>

            <tbody>
              {sortedPoints.map((point, index) => (
                <tr
                  key={`${point.trip_id ?? ""}-${point.timestamp}-${index}`}
                >
                  <td>
                    {new Date(
                      Number(point.timestamp) * 1000
                    ).toLocaleString("it-IT")}
                  </td>

                  <td>
                    {Number(point.latitude).toFixed(6)}
                  </td>

                  <td>
                    {Number(point.longitude).toFixed(6)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

    </section>
  );
}

export default TrajectoryPanel;
