import {
  useEffect,
  useState
} from "react";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import {
  getMyStats,
  getUserStats
} from "../api/statsApi";

import "../styles/stats.css";


function formatDuration(seconds) {

  const hours =
    Math.floor(
      seconds / 3600
    );

  const minutes =
    Math.floor(
      (seconds % 3600) / 60
    );


  return `${hours}h ${minutes}min`;
}


function readableStatsError(err) {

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

    return (
      "Server non raggiungibile."
    );
  }


  return (
    message
    || "Impossibile recuperare le statistiche."
  );
}


function StatsPanel({
  userId = null,
  refreshKey = 0
}) {

  const {
    connected,
    online,
    offline,
  } =
    useServerConnection();


  const [period, setPeriod] =
    useState("DAY");


  /*
   * Salviamo separatamente i dati di:
   *
   * user + DAY
   * user + WEEK
   * user + MONTH
   *
   * così possiamo riutilizzare gli ultimi
   * dati già caricati anche offline.
   */
  const [
    statsCache,
    setStatsCache
  ] =
    useState({});


  const [loading, setLoading] =
    useState(false);


  const [error, setError] =
    useState("");


  const selectionKey =
    `${userId ?? "me"}:${period}`;


  const stats =
    statsCache[
      selectionKey
    ]
    ?? null;


  useEffect(() => {

    let cancelled = false;


    async function loadStats() {

      /*
       * Il context sta ancora leggendo
       * lo stato iniziale.
       */
      if (connected === null) {
        return;
      }


      /*
       * OFFLINE:
       *
       * niente RPC.
       *
       * Se esiste già una copia in memoria
       * verrà mostrata.
       */
      if (offline) {

        setLoading(false);


        if (stats) {

          setError(
            "Sei offline. Stai visualizzando gli ultimi dati disponibili."
          );

        } else {

          setError(
            "Sei offline. I dati per questo periodo non sono disponibili."
          );
        }


        return;
      }


      if (!online) {
        return;
      }


      setLoading(true);

      setError("");


      try {

        const result =
          userId
            ? await getUserStats(
                userId,
                period
              )
            : await getMyStats(
                period
              );


        if (cancelled) {
          return;
        }


        if (!result.success) {

          throw new Error(
            result.message
            || "Impossibile recuperare le statistiche."
          );
        }


        setStatsCache(
          previous => ({
            ...previous,

            [selectionKey]:
              result,
          })
        );


        setError("");


      } catch (err) {

        if (!cancelled) {

          setError(
            readableStatsError(
              err
            )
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

  }, [
    selectionKey,
    refreshKey,
    connected
  ]);


  return (
    <section className="stats-panel">

      <div className="stats-header">

        <h2>
          Statistiche di viaggio
        </h2>


        <select
          value={period}
          onChange={
            event =>
              setPeriod(
                event.target.value
              )
          }
          aria-label="Periodo delle statistiche"
        >
          <option value="DAY">
            Giorno
          </option>

          <option value="WEEK">
            Settimana
          </option>

          <option value="MONTH">
            Mese
          </option>
        </select>

      </div>


      {
        loading
        && !stats
        && (
          <p role="status">
            Caricamento statistiche...
          </p>
        )
      }


      {
        error
        && (
          <p
            className="auth-error"
            role="status"
          >
            {error}
          </p>
        )
      }


      {
        stats
        && (
          <div className="stats-grid">

            <article className="stats-card">

              <h3>
                Distanza totale
              </h3>

              <p>
                {
                  stats
                    .total_distance_km
                    .toFixed(2)
                } km
              </p>

            </article>


            <article className="stats-card">

              <h3>
                Velocità media
              </h3>

              <p>
                {
                  stats
                    .average_speed_kmh
                    .toFixed(2)
                } km/h
              </p>

            </article>


            <article className="stats-card">

              <h3>
                Tempo in movimento
              </h3>

              <p>
                {
                  formatDuration(
                    stats
                      .movement_duration_secs
                  )
                }
              </p>

            </article>


            <article className="stats-card">

              <h3>
                Durata delle pause
              </h3>

              <p>
                {
                  formatDuration(
                    stats
                      .pause_duration_secs
                  )
                }
              </p>

            </article>

          </div>
        )
      }

    </section>
  );
}


export default StatsPanel;