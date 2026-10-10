import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

import {
  startTrip,
  endTrip,
} from "../api/tripApi";


function DriverDashboard() {
  const [tripId, setTripId] =
    useState(null);

  const [status, setStatus] =
    useState("DISCONNECTED");

  const [position, setPosition] =
    useState(null);

  const [loading, setLoading] =
    useState(false);

  const [error, setError] =
    useState("");


  const tripActive =
    tripId !== null;


  /*
   * Gli aggiornamenti del tracking vengono ricevuti
   * tramite l'evento Tauri "tracking-update",
   * emesso dal backend Rust dopo ogni SendPosition.
   *
   * Il listener viene registrato nel useEffect
   * e rimosso nel cleanup quando la dashboard
   * viene smontata.
   *
   * Ogni aggiornamento contiene:
   * - identificativo del trip attivo;
   * - stato restituito dal server
   *   (MOVING / STOPPED / DISCONNECTED);
   * - ultima posizione ricevuta.
   *
   * La logica MOVING / STOPPED non viene calcolata
   * lato React: il server rimane autorevole
   * sulla macchina a stati.
   */
  useEffect(() => {
    let unlisten = null;


    async function registerTrackingListener() {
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
          }
        );
    }


    registerTrackingListener();


    return () => {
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
       * In questo caso sincronizziamo
       * comunque la UI.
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

    } catch (err) {
      setError(
        String(err)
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


      {/*
       * TODO: Integrare StatsPanel con le statistiche reali.
       * Il componente gestirà GetMyStats tramite Tauri.
       * Non sarà necessario calcolare le statistiche qui.
       */}
      <StatsPanel />

    </DashboardLayout>
  );
}


export default DriverDashboard;