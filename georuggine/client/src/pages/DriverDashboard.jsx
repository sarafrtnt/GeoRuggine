import { useState } from "react";
import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";
import { startTrip, endTrip } from "../api/tripApi";

function DriverDashboard() {
  const [tripId, setTripId] = useState(null);
  const [status, setStatus] = useState("DISCONNECTED");
  const [position, setPosition] = useState(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  const tripActive = tripId !== null;

  async function handleStartTrip() {
    setError("");
    setLoading(true);

    try {
      const result = await startTrip();

      /*
       * Il server può restituire il trip_id anche se
       * esisteva già un viaggio attivo.
       *
       * In entrambi i casi recuperiamo l'identificativo
       * del viaggio e sincronizziamo la UI.
       */
      if (result.trip_id) {
        setTripId(result.trip_id);
        return;
      }

      setError(
        result.message || "Impossibile avviare il viaggio."
      );
    } catch (err) {
      setError(
        typeof err === "string"
          ? err
          : err?.message ?? "Errore durante l'avvio del viaggio."
      );
    } finally {
      setLoading(false);
    }
  }

  async function handleEndTrip() {
    if (!tripId) {
      return;
    }

    setError("");
    setLoading(true);

    try {
      const result = await endTrip();

      if (!result.success) {
        setError(
          result.message || "Impossibile terminare il viaggio."
        );
        return;
      }

      setTripId(null);
      setStatus("DISCONNECTED");
      setPosition(null);
    } catch (err) {
      setError(
        typeof err === "string"
          ? err
          : err?.message ?? "Errore durante la chiusura del viaggio."
      );
    } finally {
      setLoading(false);
    }
  }

  // TODO: Integrare il recupero dello stato del trip.
  //
  // Quando la dashboard viene aperta, potrebbe esserci
  // già un viaggio attivo (ad esempio dopo un cambio pagina).
  //
  // Dovremo recuperare lo stato corrente dal backend Tauri
  // anziché inizializzare sempre tripId a null.
  //
  // Questo sarà importante anche per la recovery del trip.

  // TODO: Integrare gli aggiornamenti del tracking.
  //
  // Concordare con Sara come ricevere:
  // - stato corrente (MOVING/STOPPED/DISCONNECTED);
  // - ultima posizione;
  // - identificativo del trip attivo.
  //
  // Possibili soluzioni:
  // - eventi Tauri emessi dal backend;
  //      --> nel caso aggiungere useEffect che registri il listener e lo rimuova durante il cleanup.
  // - command per recuperare lo stato corrente.

  return (
    <DashboardLayout title="Dashboard conducente" role="DRIVER">
      <section className="dashboard-card">
        <h2>Viaggio corrente</h2>

        <p>
          {tripActive
            ? "Viaggio in corso"
            : "Nessun viaggio attivo"}
        </p>

        <div className="trip-actions">
          <button
            type="button"
            onClick={handleStartTrip}
            disabled={tripActive || loading}
          >
            {loading && !tripActive
              ? "Avvio..."
              : "Avvia viaggio"}
          </button>

          <button
            type="button"
            onClick={handleEndTrip}
            disabled={!tripActive || loading}
          >
            {loading && tripActive
              ? "Chiusura..."
              : "Termina viaggio"}
          </button>
        </div>

        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
      </section>

      <section className="dashboard-grid">
        <div className="dashboard-card">
          <p className="dashboard-stat-label">
            Stato corrente
          </p>

          {/* TODO: Aggiornare status con lo stato reale
              restituito dal backend durante il tracking.
              Non calcolare MOVING/STOPPED in React.
          */}
          <p className="dashboard-stat-value">
            {status}
          </p>
        </div>

        <div className="dashboard-card">
          <p className="dashboard-stat-label">
            Ultima posizione
          </p>

          {/* TODO: Aggiornare position con le coordinate
              ricevute dal backend Tauri durante il tracking.
              Gestire il caso in cui non siano ancora disponibili.
          */}
          <p className="dashboard-stat-value">
            {position
              ? `${position.latitude}, ${position.longitude}`
              : "Non disponibile"}
          </p>
        </div>
      </section>

      {/* TODO: Integrare StatsPanel con le statistiche reali.
          Il componente gestirà GetMyStats tramite Tauri.
          Non sarà necessario calcolare le statistiche qui.
      */}
      <StatsPanel />
    </DashboardLayout>
  );
}

export default DriverDashboard;