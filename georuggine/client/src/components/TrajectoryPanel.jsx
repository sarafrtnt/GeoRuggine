// nota: una visualizzazione grafica più estetica da valutare dopo

function TrajectoryPanel({ trajectory }) {

  // Se la traiettoria è vuota, non ci sono posizioni da visualizzare
  if (!trajectory || trajectory.length === 0) {
    return (
      <section className="stats-panel">
        <h2>Traiettoria</h2>
        <p>Nessuna posizione disponibile nel periodo selezionato.</p>
      </section>
    );
  }

  // Ordiniamo i punti cronologicamente in una copia della prop
  const sortedPoints = [...trajectory].sort(
    (a, b) => a.timestamp - b.timestamp
  );

  return (
    <section className="stats-panel">
      <h2>Traiettoria</h2>

      <div className="trajectory-table-wrapper">
        <table className="trajectory-table">
          <thead>
            <tr>
              <th>Viaggio</th>
              <th>Data e ora</th>
              <th>Latitudine</th>
              <th>Longitudine</th>
            </tr>
          </thead>

          <tbody>
            {sortedPoints.map((point, index) => (
              <tr key={`${point.trip_id}-${point.timestamp}-${index}`}>
                <td>{point.trip_id}</td>

                <td>
                  {new Date(point.timestamp * 1000).toLocaleString("it-IT")}
                </td>

                <td>{point.latitude.toFixed(6)}</td>

                <td>{point.longitude.toFixed(6)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

export default TrajectoryPanel;
