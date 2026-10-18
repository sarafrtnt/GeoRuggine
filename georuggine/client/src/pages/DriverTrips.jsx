
import {
  useEffect,
  useRef,
  useState
} from "react";

import { listen } from "@tauri-apps/api/event";

import DashboardLayout from "../components/DashboardLayout";
import TrajectoryPanel from "../components/TrajectoryPanel";

import {
  getMyTripHistory,
  getMyTripDetails
} from "../api/tripHistoryApi";

import { useAuth } from "../context/AuthContext";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import "../styles/tripHistory.css";


const PAGE_SIZE = 20;


// ====================================================
// FORMATTAZIONE
// ====================================================

function formatDate(timestamp) {
  const date = new Date(Number(timestamp) * 1000);

  if (Number.isNaN(date.getTime())) {
    return "Data non disponibile";
  }

  return date.toLocaleString("it-IT", {
    day: "2-digit",
    month: "long",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  });
}


function formatDuration(totalSeconds) {
  const seconds = Math.max(
    0,
    Number(totalSeconds) || 0
  );

  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const remaining = Math.floor(seconds % 60);

  if (hours > 0) {
    return `${hours} h ${minutes} min`;
  }

  if (minutes > 0) {
    return `${minutes} min`;
  }

  return `${remaining} sec`;
}


function errorMessage(error, fallback) {
  if (typeof error === "string") {
    return error;
  }

  return error?.message ?? fallback;
}


// ====================================================
// PAGINA STORICO VIAGGI
// ====================================================

function DriverTrips() {
  const { session } = useAuth();

  const { online, connected } =
    useServerConnection();

  // Elenco viaggi.
  const [trips, setTrips] = useState([]);
  const [totalCount, setTotalCount] = useState(0);

  const [page, setPage] = useState(0);
  const [refreshKey, setRefreshKey] = useState(0);

  const [loadingTrips, setLoadingTrips] =
    useState(true);

  const [historyLoaded, setHistoryLoaded] =
    useState(false);

  const [historyError, setHistoryError] =
    useState("");

  const [historyFromCache, setHistoryFromCache] =
    useState(false);

  // Dettaglio selezionato.
  const [selectedTripId, setSelectedTripId] =
    useState(null);

  const [details, setDetails] = useState(null);

  const [loadingDetails, setLoadingDetails] =
    useState(false);

  const [detailsError, setDetailsError] =
    useState("");

  const [detailsFromCache, setDetailsFromCache] =
    useState(false);

  // Sincronizzazione automatica.
  const [syncProgress, setSyncProgress] =
    useState(null);

  const [syncListenerReady, setSyncListenerReady] =
    useState(false);

  // Controllo delle risposte asincrone.
  const historyRequestId = useRef(0);
  const detailsRequestId = useRef(0);

  const totalPages = Math.ceil(
    totalCount / PAGE_SIZE
  );

  const selectedDetails =
    details?.trip?.trip_id === selectedTripId
      ? details
      : null;

  const syncTotal =
    Number(syncProgress?.total ?? 0);

  const syncCompleted =
    Number(syncProgress?.completed ?? 0);

  const syncFailed =
    Number(syncProgress?.failed ?? 0);

  const syncProcessed =
    syncCompleted + syncFailed;

  const syncPercentage =
    syncTotal > 0
      ? Math.min(
          100,
          Math.round(
            (syncProcessed / syncTotal) * 100
          )
        )
      : 0;

  const syncRunning =
    Boolean(syncProgress?.running);

  /*
   * Una sincronizzazione è completata
   * correttamente se il task non è più attivo,
   * non segnala errori e ha elaborato
   * tutti i dettagli previsti.
   *
   * Questo NON certifica che tutti i dettagli
   * siano ancora presenti in Sled: il database
   * applica limiti complessivi di spazio.
   */
  const syncCompletedSuccessfully =
    syncProgress !== null &&
    !syncRunning &&
    syncFailed === 0 &&
    syncProcessed === syncTotal;

  const syncIncomplete =
    syncProgress !== null &&
    !syncRunning &&
    !syncCompletedSuccessfully;


  // ====================================================
  // LISTENER EVENTI TAURI
  // ====================================================

  useEffect(() => {
    let cancelled = false;
    let unlisten = null;

    setSyncListenerReady(false);
    setSyncProgress(null);

    async function subscribe() {
      try {
        const stopListening = await listen(
          "trip-history-sync",
          event => {
            const progress = event.payload;

            if (
              cancelled ||
              !progress ||
              progress.username !== session?.username
            ) {
              return;
            }

            setSyncProgress({
              completed:
                Number(progress.completed) || 0,

              total:
                Number(progress.total) || 0,

              failed:
                Number(progress.failed) || 0,

              running:
                Boolean(progress.running)
            });
          }
        );

        if (cancelled) {
          stopListening();
          return;
        }

        unlisten = stopListening;

      } catch (error) {
        console.error(
          "Impossibile ascoltare la sincronizzazione:",
          error
        );

      } finally {
        if (!cancelled) {
          setSyncListenerReady(true);
        }
      }
    }

    subscribe();

    return () => {
      cancelled = true;

      if (unlisten) {
        unlisten();
      }
    };
  }, [session?.username]);


  // ====================================================
  // CARICAMENTO STORICO
  // ====================================================

  useEffect(() => {
    if (
      connected === null ||
      !syncListenerReady
    ) {
      return;
    }

    let cancelled = false;

    const requestId =
      ++historyRequestId.current;

    async function loadHistory() {
      setLoadingTrips(true);
      setHistoryError("");

      try {
        const result = await getMyTripHistory(
          PAGE_SIZE,
          page * PAGE_SIZE
        );

        if (
          cancelled ||
          requestId !== historyRequestId.current
        ) {
          return;
        }

        const list = Array.isArray(result?.trips)
          ? result.trips
          : [];

        setTrips(list);

        setTotalCount(
          Number(result?.total_count) || 0
        );

        setHistoryFromCache(
          Boolean(result?.from_cache)
        );

        setHistoryLoaded(true);

        setSelectedTripId(currentId =>
          list.some(
            trip => trip.trip_id === currentId
          )
            ? currentId
            : null
        );

      } catch (error) {
        if (
          cancelled ||
          requestId !== historyRequestId.current
        ) {
          return;
        }

        setHistoryError(
          errorMessage(
            error,
            "Impossibile recuperare lo storico dei viaggi."
          )
        );

        // I dati già caricati rimangono visibili.

      } finally {
        if (
          !cancelled &&
          requestId === historyRequestId.current
        ) {
          setLoadingTrips(false);
        }
      }
    }

    loadHistory();

    return () => {
      cancelled = true;
    };
  }, [
    connected,
    online,
    page,
    refreshKey,
    syncListenerReady,
    session?.username
  ]);


  // ====================================================
  // CARICAMENTO DETTAGLI
  // ====================================================

  useEffect(() => {
    const requestId =
      ++detailsRequestId.current;

    if (!selectedTripId) {
      setDetails(null);
      setDetailsError("");
      setDetailsFromCache(false);
      setLoadingDetails(false);
      return;
    }

    if (connected === null) {
      return;
    }

    let cancelled = false;

    async function loadDetails() {
      setLoadingDetails(true);
      setDetailsError("");

      try {
        const result = await getMyTripDetails(
          selectedTripId
        );

        if (
          cancelled ||
          requestId !== detailsRequestId.current
        ) {
          return;
        }

        setDetails(result);

        setDetailsFromCache(
          Boolean(result?.from_cache)
        );

      } catch (error) {
        if (
          cancelled ||
          requestId !== detailsRequestId.current
        ) {
          return;
        }

        setDetails(current =>
          current?.trip?.trip_id === selectedTripId
            ? current
            : null
        );

        setDetailsError(
          errorMessage(
            error,
            "Impossibile recuperare i dettagli del viaggio."
          )
        );

      } finally {
        if (
          !cancelled &&
          requestId === detailsRequestId.current
        ) {
          setLoadingDetails(false);
        }
      }
    }

    loadDetails();

    return () => {
      cancelled = true;
    };
  }, [
    selectedTripId,
    connected,
    online,
    refreshKey
  ]);


  // ====================================================
  // AZIONI UTENTE
  // ====================================================

  function selectTrip(tripId) {
    if (tripId === selectedTripId) {
      return;
    }

    setSelectedTripId(tripId);
    setDetails(null);
    setDetailsError("");
    setDetailsFromCache(false);
  }


  function changePage(nextPage) {
    if (
      loadingTrips ||
      nextPage < 0 ||
      nextPage >= totalPages
    ) {
      return;
    }

    setPage(nextPage);

    setSelectedTripId(null);
    setDetails(null);
    setDetailsError("");
    setDetailsFromCache(false);
  }


  function refreshHistory() {
    if (!online || loadingTrips) {
      return;
    }

    /*
     * Nascondiamo lo stato della precedente
     * sincronizzazione mentre attendiamo
     * quello della nuova operazione.
     */
    setSyncProgress(null);

    setRefreshKey(value => value + 1);
  }


  // ====================================================
  // INTERFACCIA
  // ====================================================

  return (
    <DashboardLayout
      title="Storico viaggi"
      role="DRIVER"
    >
      <div className="trip-history-page">

        {/* INTESTAZIONE */}

        <div className="trip-history-intro">

          <div>
            <p className="trip-history-eyebrow">
              ARCHIVIO PERSONALE
            </p>

            <h2>I miei viaggi</h2>

            <p className="trip-history-description">
              Consulta i viaggi conclusi e le posizioni
              registrate durante ogni percorso.
            </p>
          </div>

          <button
            type="button"
            className="trip-history-refresh"
            onClick={refreshHistory}
            disabled={!online || loadingTrips}
          >
            {loadingTrips
              ? "Aggiornamento..."
              : "Aggiorna"}
          </button>

        </div>


        {/* AVVISO OFFLINE */}

        {!online && connected !== null && (
          <div
            className="trip-history-notice"
            role="status"
          >
            Sei offline. Puoi consultare lo storico
            e le traiettorie precedentemente salvati
            sul dispositivo.
          </div>
        )}


        {/* DATI RECUPERATI DALLA CACHE */}

        {online && historyFromCache && (
          <div
            className="trip-history-notice"
            role="status"
          >
            Stai visualizzando uno storico salvato
            localmente. La versione del server non
            è attualmente disponibile.
          </div>
        )}


        {/* SINCRONIZZAZIONE AUTOMATICA */}

        {online && syncProgress && (
          <>
            {syncCompletedSuccessfully ? (

              /*
               * Sincronizzazione terminata:
               * mostriamo solo una conferma compatta.
               */
              <div
                role="status"
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: "9px",
                  color: "#34744a",
                  fontSize: "13px",
                  fontWeight: 600,
                  lineHeight: 1.5
                }}
              >
                <span
                  aria-hidden="true"
                  style={{
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    width: "21px",
                    height: "21px",
                    flexShrink: 0,
                    borderRadius: "50%",
                    background: "#e4f5e9",
                    color: "#287747",
                    fontSize: "13px",
                    fontWeight: 800
                  }}
                >
                  ✓
                </span>

                <span>
                  Sincronizzazione completata ·{" "}
                  {syncCompleted}{" "}
                  {syncCompleted === 1
                    ? "dettaglio elaborato"
                    : "dettagli elaborati"}
                </span>
              </div>

            ) : (

              /*
               * Durante il download, oppure
               * in presenza di problemi, manteniamo
               * la barra con tutte le informazioni.
               */
              <div
                className="trip-history-sync"
                role="status"
                aria-live="polite"
              >

                <div className="trip-history-sync-heading">

                  <div>
                    <strong>
                      {syncRunning
                        ? "Sincronizzazione dei viaggi"
                        : syncFailed > 0
                          ? "Sincronizzazione terminata con elementi mancanti"
                          : "Sincronizzazione interrotta"}
                    </strong>

                    <span>
                      {syncCompleted} di {syncTotal} dettagli
                      elaborati correttamente
                      {syncFailed > 0 &&
                        ` · ${syncFailed} non salvati`}
                    </span>
                  </div>

                  <span className="trip-history-sync-percent">
                    {syncPercentage}%
                  </span>

                </div>


                <div
                  className="trip-history-sync-track"
                  role="progressbar"
                  aria-label="Avanzamento sincronizzazione viaggi"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={syncPercentage}
                >
                  <div
                    className="trip-history-sync-fill"
                    style={{
                      width: `${syncPercentage}%`
                    }}
                  />
                </div>


                {syncIncomplete && (
                  <p className="trip-history-sync-note">
                    Alcuni dettagli potrebbero non essere
                    disponibili offline. La sincronizzazione
                    verrà ritentata al prossimo aggiornamento
                    online.
                  </p>
                )}

              </div>
            )}
          </>
        )}


        {/* ELENCO E DETTAGLI */}

        <div className="trip-history-grid">

          <section className="trip-history-list-card">

            <div className="trip-history-section-header">

              <div>
                <p className="trip-history-eyebrow">
                  VIAGGI CONCLUSI
                </p>

                <h3>Elenco viaggi</h3>
              </div>

              {historyLoaded && (
                <span className="trip-history-count">
                  {totalCount}
                </span>
              )}

            </div>


            {loadingTrips && (
              <p className="trip-history-state">
                Caricamento viaggi...
              </p>
            )}


            {historyError && (
              <p
                className="trip-history-error"
                role="alert"
              >
                {historyError}
              </p>
            )}


            {!loadingTrips &&
              !historyError &&
              historyLoaded &&
              trips.length === 0 && (
                <div className="trip-history-empty">

                  <strong>
                    Nessun viaggio concluso
                  </strong>

                  <p>
                    {historyFromCache
                      ? "Nessun viaggio disponibile nella pagina salvata."
                      : "I tuoi viaggi compariranno qui dopo la loro conclusione."}
                  </p>

                </div>
              )}


            {!loadingTrips &&
              !historyLoaded &&
              !historyError &&
              !online && (
                <div className="trip-history-empty">

                  <strong>
                    Storico non disponibile offline
                  </strong>

                  <p>
                    Collegati almeno una volta al server
                    per sincronizzare i tuoi viaggi.
                  </p>

                </div>
              )}


            {trips.length > 0 && (
              <div className="trip-history-items">

                {trips.map(trip => {
                  const isSelected =
                    trip.trip_id === selectedTripId;

                  return (
                    <button
                      type="button"
                      key={trip.trip_id}
                      onClick={() =>
                        selectTrip(trip.trip_id)
                      }
                      className={`trip-history-item ${
                        isSelected
                          ? "trip-history-item-active"
                          : ""
                      }`}
                    >

                      <span className="trip-history-item-icon">
                        ↗
                      </span>

                      <span className="trip-history-item-content">

                        <strong>
                          {formatDate(trip.start_time)}
                        </strong>

                        <small>
                          Durata:{" "}
                          {formatDuration(
                            trip.duration_secs
                          )}
                        </small>

                      </span>

                      <span className="trip-history-item-arrow">
                        ›
                      </span>

                    </button>
                  );
                })}

              </div>
            )}


            {totalPages > 1 && (
              <div className="trip-history-pagination">

                <button
                  type="button"
                  onClick={() =>
                    changePage(page - 1)
                  }
                  disabled={
                    loadingTrips ||
                    page === 0
                  }
                >
                  Precedente
                </button>

                <span>
                  Pagina {page + 1} di {totalPages}
                </span>

                <button
                  type="button"
                  onClick={() =>
                    changePage(page + 1)
                  }
                  disabled={
                    loadingTrips ||
                    page >= totalPages - 1
                  }
                >
                  Successiva
                </button>

              </div>
            )}

          </section>


          {/* DETTAGLIO DEL VIAGGIO */}

          <section className="trip-history-details-card">

            <div className="trip-history-section-header">

              <div>
                <p className="trip-history-eyebrow">
                  DETTAGLIO VIAGGIO
                </p>

                <h3>
                  {selectedTripId
                    ? "Informazioni sul percorso"
                    : "Seleziona un viaggio"}
                </h3>
              </div>

            </div>


            {!selectedTripId && (
              <div className="trip-history-detail-empty">

                <span className="trip-history-detail-symbol">
                  ↗
                </span>

                <strong>
                  Nessun viaggio selezionato
                </strong>

                <p>
                  Scegli un viaggio dall'elenco per
                  visualizzare date, durata e traiettoria.
                </p>

              </div>
            )}


            {selectedTripId && loadingDetails && (
              <p className="trip-history-state">
                Caricamento dettagli...
              </p>
            )}


            {selectedTripId && detailsError && (
              <p
                className="trip-history-error"
                role="alert"
              >
                {detailsError}
              </p>
            )}


            {selectedTripId &&
              !loadingDetails &&
              !selectedDetails &&
              !detailsError && (
                <p className="trip-history-state">
                  Dettaglio non disponibile.
                </p>
              )}


            {selectedDetails && (
              <div className="trip-history-detail-content">

                {detailsFromCache && (
                  <div
                    className="trip-history-notice"
                    role="status"
                  >
                    Dettaglio recuperato dalla cache locale.
                  </div>
                )}


                <div className="trip-history-summary">

                  <div className="trip-history-summary-field">

                    <span>Inizio</span>

                    <strong>
                      {formatDate(
                        selectedDetails.trip.start_time
                      )}
                    </strong>

                  </div>


                  <div className="trip-history-summary-field">

                    <span>Fine</span>

                    <strong>
                      {formatDate(
                        selectedDetails.trip.end_time
                      )}
                    </strong>

                  </div>


                  <div className="trip-history-summary-field">

                    <span>Durata</span>

                    <strong>
                      {formatDuration(
                        selectedDetails.trip.duration_secs
                      )}
                    </strong>

                  </div>


                  <div className="trip-history-summary-field">

                    <span>Posizioni registrate</span>

                    <strong>
                      {selectedDetails.trajectory?.length ?? 0}
                    </strong>

                  </div>

                </div>


                <TrajectoryPanel
                  title="Traiettoria del viaggio"
                  emptyMessage={
                    "Nessuna posizione registrata per questo viaggio."
                  }
                  trajectory={
                    selectedDetails.trajectory ?? []
                  }
                />


                <p className="trip-history-trip-id">
                  ID viaggio:{" "}
                  {selectedDetails.trip.trip_id}
                </p>

              </div>
            )}

          </section>

        </div>

      </div>

    </DashboardLayout>
  );
}


export default DriverTrips;
