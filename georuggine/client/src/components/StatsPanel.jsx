import { useEffect, useState } from "react";
import { getMyStats, getUserStats } from "../api/statsApi";
import "../styles/stats.css";


function formatDuration(seconds) {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);

  return `${hours}h ${minutes}min`;
}

// - Senza userId: statistiche personali (GetMyStats). [DRIVER]
// - Con userId (UUID): statistiche dell'utente selezionato (GetUserStats). [ADMIN]
function StatsPanel() {
  const [period, setPeriod] = useState("DAY");

  const [stats, setStats] = useState(null);

  // stati per gestire la richiesta asincrona:
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState(null);

  useEffect(() => {
    let cancelled = false;

    async function loadStats() {
      setLoading(true);
      setError("");
      setStats(null);

      try {
        const result = userId
          ? await getUserStats(userId, period)
          : await getMyStats(period);

        if (cancelled) return;

        if (!result.success) {
          throw new Error(
            result.message || "Impossibile recuperare le statistiche."
          );
        }

        setStats(result);
      } catch (err) {
        if (!cancelled) {
          setError(
            typeof err === "string"
              ? err
              : err?.message || "Errore durante il recupero delle statistiche."
          );
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    loadStats();

    return () => {
      cancelled = true;
    };
  }, [period, userId]);


  return (
    <section className="stats-panel">
      <div className="stats-header">
        <h2>Statistiche di viaggio</h2>

        <select
          value={period}
          // Il cambio di periodo attiva anche
          // una nuova richiesta al server tramite useEffect
          onChange={(event) => setPeriod(event.target.value)}
          aria-label="Periodo delle statistiche"
        >
          <option value="DAY">Giorno</option>
          <option value="WEEK">Settimana</option>
          <option value="MONTH">Mese</option>
        </select>
      </div>

      {loading && (
        <p role="status">Caricamento statistiche...</p>
      )}

      {!loading && error && (
        <p className="auth-error" role="alert">
          {error}
        </p>
      )}

      {!loading && !error && stats && (
        <>
          <div className="stats-grid">
            <article className="stats-card">
              <h3>Distanza totale</h3>
              <p>{stats.total_distance_km.toFixed(2)} km</p>
            </article>

            <article className="stats-card">
              <h3>Velocità media</h3>
              <p>{stats.average_speed_kmh.toFixed(2)} km/h</p>
            </article>

            <article className="stats-card">
              <h3>Tempo in movimento</h3>
              <p>{formatDuration(stats.movement_duration_secs)}</p>
            </article>

            <article className="stats-card">
              <h3>Durata delle pause</h3>
              <p>{formatDuration(stats.pause_duration_secs)}</p>
            </article>
          </div>

          {stats.trajectory.length === 0 && (
            <p>Nessuna posizione registrata nel periodo selezionato.</p>
          )}

          {/* TODO: Visualizzare i punti contenuti in
              stats.trajectory tramite un componente dedicato.
              La risposta include trip_id, latitude,
              longitude e timestamp. */}
        </>
      )}
    </section>
  );
}

export default StatsPanel;
