
import { useEffect, useState } from "react";

import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

import { getDrivers } from "../api/driversApi";

import {
  useServerConnection
} from "../context/ServerConnectionContext";


function AdminDashboard() {
  const { online } = useServerConnection();

  const [drivers, setDrivers] = useState([]);
  const [loadingDrivers, setLoadingDrivers] = useState(true);
  const [loadError, setLoadError] = useState("");
  const [driversLoaded, setDriversLoaded] = useState(false);

  const [userIdInput, setUserIdInput] = useState("");
  const [selectedUserId, setSelectedUserId] = useState(null);

  const [error, setError] = useState("");
  const [reloadKey, setReloadKey] = useState(0);


  /*
   * Recupera l'elenco tramite Tauri.
   *
   * La command get_drivers gestisce:
   * - recupero online tramite gRPC;
   * - cache Sled quando il server non è raggiungibile.
   *
   * Non blocchiamo più la richiesta quando siamo offline.
   */
  useEffect(() => {
    let cancelled = false;
    let requestInProgress = false;

    async function loadDrivers(showLoading = false) {
      // Evita richieste sovrapposte se una risposta gRPC è lenta.
      if (requestInProgress) return;
      requestInProgress = true;

      if (showLoading) {
        setLoadingDrivers(true);
      }

      try {
        const result = await getDrivers();
        if (cancelled) return;

        const list = Array.isArray(result)
          ? result
          : result?.drivers ?? [];

        setDrivers(list);
        setDriversLoaded(true);
        setLoadError("");

        // Conserva la selezione finché il conducente esiste.
        setUserIdInput(currentId =>
          list.some(driver => driver.user_id === currentId)
            ? currentId
            : ""
        );

        setSelectedUserId(currentId =>
          list.some(driver => driver.user_id === currentId)
            ? currentId
            : null
        );
      } catch (err) {
        if (cancelled) return;

        // Conserva la lista precedentemente caricata.
        setLoadError(
          typeof err === "string"
            ? err
            : err?.message ?? "Impossibile caricare i conducenti."
        );
      } finally {
        requestInProgress = false;
        if (!cancelled) setLoadingDrivers(false);
      }
    }

    // La prima richiesta permette anche di leggere la cache quando offline.
    loadDrivers(true);

    // La lista dei nuovi account viene aggiornata mentre la dashboard è aperta.
    // Nessuna richiesta periodica quando sappiamo di essere offline.
    const refreshTimer = online
      ? setInterval(() => loadDrivers(false), 15000)
      : null;

    return () => {
      cancelled = true;
      if (refreshTimer !== null) clearInterval(refreshTimer);
    };
  }, [online, reloadKey]);


  const selectedDriver = drivers.find(
    driver => driver.user_id === selectedUserId
  );


  function handleSelectUser(event) {
    event.preventDefault();
    setError("");

    if (!online) {
      setError(
        "Sei offline. Per recuperare nuove statistiche è necessaria la connessione."
      );
      return;
    }

    if (
      !drivers.some(
        driver => driver.user_id === userIdInput
      )
    ) {
      setError("Seleziona un conducente valido.");
      return;
    }

    setSelectedUserId(userIdInput);
  }


  const showLoadError =
    Boolean(loadError) && !driversLoaded;

  const showRefreshWarning =
    Boolean(loadError) && driversLoaded && online;


  return (
    <DashboardLayout
      title="Dashboard amministratore"
      role="ADMIN"
    >

      <section className="dashboard-card admin-stats-selection">

        <div className="admin-selection-heading">
          <div>
            <p className="admin-section-eyebrow">
              GESTIONE CONDUCENTI
            </p>

            <h2>Statistiche utenti</h2>

            <p className="admin-selection-description">
              Seleziona un conducente per consultarne
              le statistiche di viaggio.
            </p>
          </div>

          <span className="admin-drivers-count">
            {drivers.length} conducenti
          </span>
        </div>


        <form
          className="admin-driver-form"
          onSubmit={handleSelectUser}
        >

          <div className="admin-driver-field">
            <label htmlFor="driverId">
              Conducente
            </label>

            <select
              id="driverId"
              value={userIdInput}
              onChange={event => {
                setUserIdInput(event.target.value);
                setError("");
              }}
              disabled={
                loadingDrivers ||
                !online ||
                drivers.length === 0
              }
              required
            >
              <option value="">
                {loadingDrivers
                  ? "Caricamento conducenti..."
                  : drivers.length === 0
                    ? "Nessun conducente disponibile"
                    : "Seleziona un conducente"}
              </option>

              {drivers.map(driver => (
                <option
                  key={driver.user_id}
                  value={driver.user_id}
                >
                  {driver.username}
                </option>
              ))}
            </select>
          </div>


          <button
            type="submit"
            className="admin-view-stats-button"
            disabled={
              loadingDrivers ||
              !online ||
              !userIdInput
            }
          >
            Visualizza statistiche
          </button>

        </form>


        {!online && driversLoaded && (
          <p
            className="admin-offline-notice"
            role="status"
          >
            Sei offline. Elenco conducenti disponibile
            dai dati salvati, se presenti.
            Le nuove statistiche richiedono la connessione.
          </p>
        )}


        {showLoadError && (
          <div
            className="admin-selection-feedback"
            role="status"
          >
            <p className="admin-offline-notice">
              {loadError}
            </p>

            {online && (
              <button
                type="button"
                className="admin-retry-button"
                onClick={() =>
                  setReloadKey(key => key + 1)
                }
              >
                Riprova
              </button>
            )}
          </div>
        )}


        {showRefreshWarning && (
          <p
            className="admin-offline-notice"
            role="status"
          >
            Impossibile aggiornare l'elenco.
            Sono ancora disponibili i conducenti
            caricati in precedenza.
          </p>
        )}


        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}

      </section>


      {selectedDriver && (
        <div className="admin-results">

          <div className="admin-selected-driver">
            <span className="admin-selected-avatar">
              {selectedDriver.username
                .charAt(0)
                .toUpperCase()}
            </span>

            <div>
              <span className="admin-selected-label">
                Statistiche del conducente
              </span>

              <strong>
                {selectedDriver.username}
              </strong>
            </div>
          </div>

          <StatsPanel userId={selectedDriver.user_id} />

        </div>
      )}

    </DashboardLayout>
  );
}


export default AdminDashboard;
