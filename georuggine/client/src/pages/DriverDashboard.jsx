import {
  useEffect,
  useState
} from "react";

import {
  listen
} from "@tauri-apps/api/event";

import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";
import TrajectoryPanel from "../components/TrajectoryPanel";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import {
  startTrip,
  endTrip,
  getClientState,
  getCachedCurrentTrip,
  recoverTrip,
} from "../api/tripApi";


function readableError(err) {

  const message =
    typeof err === "string"
      ? err
      : err?.message ?? "";


  const normalized =
    message.toLowerCase();


  if (
    normalized.includes("transport")
    || normalized.includes("tcp connect")
    || normalized.includes("connectionrefused")
    || normalized.includes("currently unavailable")
    || normalized.includes("connessione al server")
    || normalized.includes("impossibile connettersi")
  ) {
    return "Server non raggiungibile.";
  }


  return (
    message
    || "Si è verificato un errore."
  );
}


function DriverDashboard() {

  const {
    connected,
    online,
    offline,
  } =
    useServerConnection();


  const [tripId, setTripId] =
    useState(null);


  const [status, setStatus] =
    useState("DISCONNECTED");


  const [position, setPosition] =
    useState(null);


  const [trajectory, setTrajectory] =
    useState([]);


  const [loading, setLoading] =
    useState(false);


  const [error, setError] =
    useState("");


  const [
    statsRefreshKey,
    setStatsRefreshKey
  ] =
    useState(0);


  const tripActive =
    tripId !== null;


  async function synchronizeLocalState() {

    const currentState =
      await getClientState();


    setTripId(
      currentState.current_trip_id
      || null
    );


    setStatus(
      currentState.status
      || "DISCONNECTED"
    );


    if (
      currentState.current_trip_id
    ) {

      setPosition(
        currentState.current_position
      );

    } else {

      setPosition(null);
    }


    return currentState;
  }


  async function refreshTrajectoryFromCache() {

    const cachedTrip =
      await getCachedCurrentTrip();


    if (!cachedTrip) {

      setTrajectory([]);

      return null;
    }


    setTrajectory(
      cachedTrip.positions
      || []
    );


    return cachedTrip;
  }


  async function restoreTripFromCache() {

    const cachedTrip =
      await getCachedCurrentTrip();


    if (!cachedTrip) {

      setTripId(null);

      setStatus(
        "DISCONNECTED"
      );

      setPosition(null);

      setTrajectory([]);

      return;
    }


    setTripId(
      cachedTrip.trip_id
    );


    setStatus(
      "DISCONNECTED"
    );


    setTrajectory(
      cachedTrip.positions
      || []
    );


    if (
      cachedTrip.last_position
    ) {

      setPosition({
        latitude:
          cachedTrip.last_position.latitude,

        longitude:
          cachedTrip.last_position.longitude,
      });

    } else {

      setPosition(null);
    }
  }


  async function recoverTrackingFromServer() {

    const recovery =
      await recoverTrip();


    if (
      !recovery.active
      || !recovery.trip_id
    ) {

      setTripId(null);

      setStatus(
        "DISCONNECTED"
      );

      setPosition(null);

      setTrajectory([]);

      return;
    }


    const recoveredState =
      await getClientState();


    setTripId(
      recoveredState.current_trip_id
      || recovery.trip_id
    );


    setStatus(
      recoveredState.status
      || "DISCONNECTED"
    );


    setPosition(
      recoveredState.current_position
    );


    await refreshTrajectoryFromCache();


    setStatsRefreshKey(
      previous =>
        previous + 1
    );
  }


  /*
   * Listener live del tracking.
   */
  useEffect(() => {

    let cancelled = false;
    let unlisten = null;


    async function initializeTrackingListener() {

      const stopListening =
        await listen(
          "tracking-update",
          async event => {

            if (cancelled) {
              return;
            }


            const update =
              event.payload;


            setTripId(
              update.trip_id
            );


            setStatus(
              update.status
            );


            setPosition(
              update.position
            );


            /*
             * Il backend salva la posizione
             * confermata in Sled prima di
             * emettere questo evento.
             *
             * Possiamo quindi rileggere la cache
             * e aggiornare la traiettoria corrente.
             */
            try {

              await refreshTrajectoryFromCache();

            } catch (err) {

              console.error(
                "Errore aggiornamento traiettoria dalla cache:",
                err
              );
            }


            /*
             * Se siamo disconnessi non chiediamo
             * nuove statistiche al server.
             */
            if (
              update.status
              !== "DISCONNECTED"
            ) {

              setStatsRefreshKey(
                previous =>
                  previous + 1
              );
            }
          }
        );


      if (cancelled) {

        stopListening();

        return;
      }


      unlisten =
        stopListening;


      /*
       * Stato locale iniziale.
       */
      try {

        await synchronizeLocalState();

        await refreshTrajectoryFromCache();

      } catch (err) {

        console.error(
          "Errore recupero stato locale:",
          err
        );
      }
    }


    initializeTrackingListener();


    return () => {

      cancelled = true;


      if (unlisten) {
        unlisten();
      }
    };

  }, []);


  /*
   * Sincronizzazione con lo stato globale
   * della connessione.
   */
  useEffect(() => {

    let cancelled = false;


    async function handleConnectionChange() {

      /*
       * Stato iniziale ancora sconosciuto.
       */
      if (connected === null) {
        return;
      }


      /*
       * SERVER OFFLINE
       */
      if (offline) {

        try {

          await restoreTripFromCache();

        } catch (err) {

          console.error(
            "Errore recupero viaggio dalla cache locale:",
            err
          );


          setStatus(
            "DISCONNECTED"
          );
        }


        setError(
          "Sei offline."
        );


        return;
      }


      /*
       * SERVER ONLINE
       */
      if (online) {

        setError("");


        try {

          const currentState =
            await getClientState();


          if (cancelled) {
            return;
          }


          /*
           * Caso 1:
           * trip locale presente e stato valido.
           */
          if (
            currentState.current_trip_id
            && currentState.status
              !== "DISCONNECTED"
          ) {

            setTripId(
              currentState.current_trip_id
            );


            setStatus(
              currentState.status
            );


            setPosition(
              currentState.current_position
            );


            await refreshTrajectoryFromCache();


            return;
          }


          /*
           * Caso 2:
           * trip locale presente ma rimasto
           * DISCONNECTED dopo un periodo offline.
           *
           * Recuperiamo lo stato autorevole
           * dal server e riavviamo il tracking.
           */
          if (
            currentState.current_trip_id
          ) {

            await recoverTrackingFromServer();

            return;
          }


          /*
           * Caso 3:
           * nessun trip locale.
           *
           * Chiediamo comunque al server:
           * potrebbe esistere un viaggio aperto
           * che il client deve recuperare.
           */
          await recoverTrackingFromServer();


        } catch (err) {

          if (!cancelled) {

            setError(
              readableError(
                err
              )
            );
          }
        }
      }
    }


    handleConnectionChange();


    return () => {
      cancelled = true;
    };

  }, [
    connected
  ]);


  async function handleStartTrip() {

    setError("");


    if (offline) {

      setError(
        "Non puoi avviare un viaggio mentre sei offline."
      );

      return;
    }


    setLoading(true);


    try {

      const result =
        await startTrip();


      if (
        result.trip_id
      ) {

        setTripId(
          result.trip_id
        );


        setTrajectory([]);


        return;
      }


      setError(
        result.message
        || "Impossibile avviare il viaggio."
      );


    } catch (err) {

      setError(
        readableError(
          err
        )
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


    if (offline) {

      setError(
        "Non puoi terminare un viaggio mentre sei offline."
      );

      return;
    }


    setLoading(true);


    try {

      const result =
        await endTrip();


      if (
        !result.success
      ) {

        setError(
          result.message
          || "Impossibile terminare il viaggio."
        );


        return;
      }


      setTripId(null);

      setStatus(
        "DISCONNECTED"
      );

      setPosition(null);

      setTrajectory([]);


      setStatsRefreshKey(
        previous =>
          previous + 1
      );


    } catch (err) {

      setError(
        readableError(
          err
        )
      );


    } finally {

      setLoading(false);
    }
  }


  return (
    <DashboardLayout
      title="Dashboard conducente"
      role="DRIVER"
    >

      <section className="dashboard-card trip-overview-card">

        <div className="trip-overview-header">

          <div>

            <p className="trip-overview-label">
              Viaggio corrente
            </p>

            <div className="trip-overview-title-row">

              <h2>
                {
                  tripActive
                    ? "Viaggio in corso"
                    : "Nessun viaggio attivo"
                }
              </h2>


              <span
                className={
                  `trip-status-badge trip-status-${status.toLowerCase()}`
                }
              >
                {status}
              </span>

            </div>

          </div>


          <div className="trip-actions">

            <button
              type="button"
              onClick={
                handleStartTrip
              }
              disabled={
                tripActive
                || loading
              }
            >
              {
                loading
                && !tripActive
                  ? "Avvio..."
                  : "Avvia viaggio"
              }
            </button>


            <button
              type="button"
              onClick={
                handleEndTrip
              }
              disabled={
                !tripActive
                || loading
              }
            >
              {
                loading
                && tripActive
                  ? "Terminazione..."
                  : "Termina viaggio"
              }
            </button>

          </div>

        </div>


        {
          tripActive
          && (
            <div className="trip-overview-details">

              <div className="trip-detail">

                <span className="trip-detail-label">
                  Ultima posizione
                </span>

                <strong>
                  {
                    position
                      ? `${position.latitude.toFixed(6)}, ${position.longitude.toFixed(6)}`
                      : "Non disponibile"
                  }
                </strong>

              </div>


              <div className="trip-detail">

                <span className="trip-detail-label">
                  Posizioni memorizzate
                </span>

                <strong>
                  {trajectory.length}
                </strong>

              </div>

            </div>
          )
        }


        {
          error
          && (
            <div className="trip-feedback">

              <p className="form-error">
                {error}
              </p>

            </div>
          )
        }

      </section>


      {
        tripActive
        && (
          <TrajectoryPanel
            trajectory={
              trajectory
            }
          />
        )
      }


      <StatsPanel
        refreshKey={
          statsRefreshKey
        }
      />


      

    </DashboardLayout>
  );
}


export default DriverDashboard;