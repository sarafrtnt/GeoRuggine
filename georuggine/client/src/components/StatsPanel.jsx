import { useEffect, useState } from "react";
import { getMyStats, getUserStats } from "../api/statsApi";
import TrajectoryPanel from "./TrajectoryPanel";
import "../styles/stats.css";


function formatDuration(seconds) {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);

  return `${hours}h ${minutes}min`;
}

// - Senza userId: statistiche personali (GetMyStats). [DRIVER]
// - Con userId (UUID): statistiche dell'utente selezionato (GetUserStats). [ADMIN]
function StatsPanel({ userId = null, refreshKey = 0 }) {
  const [period, setPeriod] = useState("DAY");

  const [statsData, setStatsData] = useState(null);

  const selectionKey = `${userId ?? "me"}:${period}`;

  const stats =
    statsData?.selectionKey === selectionKey
      ? statsData.result
      : null;

  // stati per gestire la richiesta asincrona:
  const [loading, setLoading] = useState(false);
  const [errorData, setErrorData] = useState(null);

  const error =
    errorData?.selectionKey === selectionKey
      ? errorData.message
      : null;

  useEffect(() => {
    let cancelled = false;

    async function loadStats() {
      setLoading(true);
      setErrorData(null);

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

        setStatsData({
          selectionKey,
          result,
        });
      } catch (err) {
        if (!cancelled) {
          setErrorData({
            selectionKey,
            message:
              typeof err === "string"
                ? err
                : err?.message || "Errore durante il recupero delle statistiche.",
          });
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
  }, [selectionKey, refreshKey]);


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

      {loading && !stats && (
        <p role="status">Caricamento statistiche...</p>
      )}

      {!loading && error && (
        <p className="auth-error" role="alert">
          {error}
        </p>
      )}

      {!error && stats && (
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

          <TrajectoryPanel trajectory={stats.trajectory} />
        </>
      )}
    </section>
  );
}

export default StatsPanel;
