import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

// PER TEST END_TO_END
//import { useNavigate } from "react-router-dom";

import {
  startTrip,
  endTrip,
  getClientState,
  recoverTrip,
} from "../api/tripApi";


function DriverDashboard() {
  // PER TEST END_TO_END
  //const navigate = useNavigate();

  const [tripId, setTripId] = useState(null);

  const [status, setStatus] = useState("DISCONNECTED");

  const [position, setPosition] = useState(null);

  const [loading, setLoading] = useState(false);

  const [error, setError] = useState("");

  const [statsRefreshKey, setStatsRefreshKey] = useState(0);


  const tripActive = tripId !== null;


  /*
   * Tracking + recovery dello stato corrente.
   *
   * Gli aggiornamenti del tracking vengono ricevuti
   * tramite l'evento Tauri "tracking-update",
   * emesso dal backend Rust dopo ogni SendPosition.
   *
   * Il listener viene registrato prima di recuperare
   * lo stato corrente. In questo modo evitiamo di
   * perdere eventuali aggiornamenti emessi durante
   * l'inizializzazione della dashboard.
   *
   * Il recupero avviene in due fasi:
   *
   * 1. controlliamo prima ClientState tramite
   *    getClientState();
   *
   * 2. se il client locale non conosce alcun trip,
   *    chiediamo al server tramite recoverTrip()
   *    se esiste un viaggio ancora aperto.
   *
   * In questo modo un semplice refresh della UI
   * non riavvia inutilmente il tracking task,
   * mentre dopo una chiusura completa dell'app
   * il trip può essere recuperato dal server.
   *
   * La logica MOVING / STOPPED / DISCONNECTED
   * continua a essere calcolata lato server.
   */
  useEffect(() => {
    let unlisten = null;
    let cancelled = false;


    async function initializeTracking() {

      /*
       * Registriamo prima il listener degli
       * aggiornamenti live del tracking.
       */
      unlisten =
        await listen(
          "tracking-update",
          (event) => {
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
            setStatsRefreshKey((previous) => previous + 1);
          }
        );


      try {

        /*
         * Prima controlliamo lo stato già mantenuto
         * dal backend Tauri.
         *
         * Questo copre, per esempio, il caso di un
         * refresh della dashboard durante un trip.
         */
        const currentState =
          await getClientState();


        if (cancelled) {
          return;
        }


        /*
         * Se Tauri conosce già il trip attivo,
         * non dobbiamo eseguire una recovery
         * dal server e soprattutto non dobbiamo
         * riavviare il tracking task.
         */
        if (currentState.current_trip_id) {

          setTripId(
            currentState.current_trip_id
          );


          setStatus(
            currentState.status
            || "DISCONNECTED"
          );


          setPosition(
            currentState.current_position
          );


          return;
        }


        /*
         * Il client locale non conosce alcun trip.
         *
         * Potrebbe però esistere ancora un trip
         * aperto lato server, per esempio dopo
         * la chiusura e il riavvio dell'app.
         */
        const recovery =
          await recoverTrip();


        if (cancelled) {
          return;
        }


        /*
         * Nessun trip aperto è stato trovato
         * neppure lato server.
         */
        if (!recovery.active
            || !recovery.trip_id) {

          setTripId(null);

          setStatus(
            "DISCONNECTED"
          );

          setPosition(null);

          return;
        }


        /*
         * recoverTrip() ha ricostruito il ClientState
         * e ha fatto ripartire il tracking task.
         *
         * Recuperiamo quindi lo stato locale appena
         * aggiornato per sincronizzare subito la UI.
         */
        const recoveredState =
          await getClientState();


        if (cancelled) {
          return;
        }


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

      } catch (err) {

        if (!cancelled) {
          setError(
            String(err)
          );
        }
      }
    }


    initializeTracking();


    /*
     * Cleanup del listener Tauri quando
     * la dashboard viene smontata.
     */
    return () => {
      cancelled = true;

      if (unlisten) {
        unlisten();
      }
    };
  }, []);


  async function handleStartTrip() {
    setError("");
    setLoading(true);

    try {
      const result =
        await startTrip();


      /*
       * Il server può restituire il trip_id
       * anche se esisteva già un trip attivo.
       *
       * In questo caso sincronizziamo comunque
       * la UI con il trip restituito dal server.
       */
      if (result.trip_id) {
        setTripId(
          result.trip_id
        );

        return;
      }


      setError(
        result.message
        || "Impossibile avviare il viaggio."
      );

    } catch (err) {
      setError(
        String(err)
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
      const result =
        await endTrip();


      if (!result.success) {
        setError(
          result.message || "Impossibile terminare il viaggio."
        );

        return;
      }


      /*
       * Se EndTrip ha successo, resettiamo
       * anche lo stato mostrato nella dashboard.
       */
      setTripId(null);
      setStatus( "DISCONNECTED" );
      setPosition(null);

      // Recupera le statistiche definitive dopo EndTrip.
      setStatsRefreshKey((previous) => previous + 1);

    } catch (err) {
      setError(
        String(err)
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

      <section className="dashboard-card">

        <h2>
          Viaggio corrente
        </h2>


        <p>
          {
            tripActive
              ? "Viaggio in corso"
              : "Nessun viaggio attivo"
          }
        </p>


        <div className="trip-actions">

          <button
            type="button"
            onClick={handleStartTrip}
            disabled={
              tripActive
              || loading
            }
          >
            {
              loading && !tripActive
                ? "Avvio..."
                : "Avvia viaggio"
            }
          </button>


          <button
            type="button"
            onClick={handleEndTrip}
            disabled={
              !tripActive
              || loading
            }
          >
            {
              loading && tripActive
                ? "Terminazione..."
                : "Termina viaggio"
            }
          </button>

        </div>


        {
          error
          && (
            <p className="form-error">
              {error}
            </p>
          )
        }

      </section>


      <section className="dashboard-grid">

        <div className="dashboard-card">

          <p className="dashboard-stat-label">
            Stato corrente
          </p>


          <p className="dashboard-stat-value">
            {status}
          </p>

        </div>


        <div className="dashboard-card">

          <p className="dashboard-stat-label">
            Ultima posizione
          </p>


          <p className="dashboard-stat-value">
            {
              position
                ? `${position.latitude.toFixed(6)}, ${position.longitude.toFixed(6)}`
                : "Non disponibile"
            }
          </p>

        </div>

      </section>
      
      <StatsPanel refreshKey={statsRefreshKey} />

      {/* Pulsante temporaneo per testare ProtectedRoute --> PER TEST */}
      {/*<button
        type="button"
        onClick={() => navigate("/admin")}
      >
        Test accesso ADMIN
      </button>*/}

    </DashboardLayout>
  );
}


export default DriverDashboard;