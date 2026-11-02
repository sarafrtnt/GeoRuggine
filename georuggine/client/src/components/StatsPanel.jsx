
import {
  useEffect,
  useState
} from "react";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import {
  getMyStats,
  getUserStats
} from "../api/statsApi";

import "../styles/stats.css";


/*
 * Serializza le operazioni Tauri di avvio
 * e arresto delle sottoscrizioni statistiche.
 *
 * La coda è condivisa tra le eventuali
 * istanze di StatsPanel.
 *
 * Questo evita che un vecchio start venga
 * eseguito dopo lo start di un nuovo pannello.
 */
let statsSubscriptionQueue = Promise.resolve();


function enqueueStatsSubscription(operation) {
  const nextOperation = statsSubscriptionQueue
    .catch(() => {})
    .then(operation);

  statsSubscriptionQueue =
    nextOperation.catch(() => {});

  return nextOperation;
}


/*
 * Identificativo univoco della sottoscrizione.
 *
 * Viene utilizzato sia per avviare sia
 * per arrestare lo stesso stream.
 */
function createSubscriptionId() {
  return crypto.randomUUID();
}


function formatDuration(seconds) {
  const hours = Math.floor(seconds / 3600);

  const minutes =
    Math.floor((seconds % 3600) / 60);

  return `${hours}h ${minutes}min`;
}


function readableStatsError(err) {
  const message =
    typeof err === "string"
      ? err
      : err?.message ?? "";

  const normalized = message.toLowerCase();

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
    offline
  } = useServerConnection();


  const [period, setPeriod] =
    useState("DAY");


  /*
   * Cache separata per conducente e periodo.
   *
   * Manteniamo gli ultimi dati caricati
   * anche quando la connessione non è
   * più disponibile.
   */
  const [statsCache, setStatsCache] =
    useState({});


  const [loading, setLoading] =
    useState(false);


  const [error, setError] =
    useState("");


  /*
   * Incrementato a ogni notifica gRPC.
   *
   * La notifica non contiene le statistiche:
   * determina soltanto un nuovo recupero
   * dei dati dal server.
   */
  const [streamRefreshKey, setStreamRefreshKey] =
    useState(0);


  const selectionKey =
    `${userId ?? "me"}:${period}`;


  const stats =
    statsCache[selectionKey] ?? null;


  /*
   * ------------------------------------------------
   * STREAMING STATISTICHE ADMIN
   * ------------------------------------------------
   *
   * Quando viene visualizzato un conducente:
   *
   * 1. Generiamo un subscriptionId.
   * 2. Registriamo il listener Tauri.
   * 3. Avviamo SubscribeStats.
   * 4. Filtriamo gli eventi per conducente
   *    e identificativo della sottoscrizione.
   *
   * Alla pulizia dell'effetto:
   *
   * - rimuoviamo il listener;
   * - arrestiamo soltanto lo stream
   *   appartenente a questo effetto.
   *
   * Il DRIVER mantiene il meccanismo
   * di refresh già esistente.
   */
  useEffect(() => {
    if (!userId || !online) {
      return;
    }

    let cancelled = false;
    let unlisten = null;

    const subscriptionId =
      createSubscriptionId();


    async function initializeSubscription() {
      try {
        /*
         * Registriamo prima il listener,
         * per non perdere l'evento iniziale
         * di sincronizzazione dello stream.
         */
        const removeListener = await listen(
          "stats-changed",
          event => {
            if (cancelled) {
              return;
            }

            const payload = event.payload;

            if (!payload) {
              return;
            }

            /*
             * Ignoriamo gli eventi provenienti
             * da sottoscrizioni precedenti.
             */
            if (
              payload.subscription_id !==
              subscriptionId
            ) {
              return;
            }

            /*
             * Gli eventi devono riguardare
             * il conducente visualizzato.
             *
             * kind = 0 è la sincronizzazione
             * iniziale o successiva a un retry.
             */
            if (
              payload.user_id !== userId
              && !(
                payload.kind === 0
                && payload.user_id === ""
              )
            ) {
              return;
            }

            setStreamRefreshKey(
              previous => previous + 1
            );
          }
        );

        /*
         * Se il componente è stato smontato
         * durante la registrazione del listener,
         * non avviamo alcuno stream.
         */
        if (cancelled) {
          removeListener();
          return;
        }

        unlisten = removeListener;

        /*
         * La coda è condivisa tra le istanze
         * di StatsPanel.
         *
         * Anche se l'utente cambia rapidamente
         * conducente, start e stop vengono
         * eseguiti nell'ordine richiesto.
         */
        await enqueueStatsSubscription(
          async () => {
            if (cancelled) {
              return;
            }

            await invoke(
              "start_stats_subscription",
              {
                userId,
                subscriptionId
              }
            );
          }
        );

      } catch (err) {
        if (!cancelled) {
          console.error(
            "Errore sottoscrizione statistiche:",
            err
          );
        }
      }
    }


    initializeSubscription();


    return () => {
      cancelled = true;

      if (unlisten) {
        unlisten();
      }

      /*
       * L'arresto viene eseguito nella
       * stessa coda condivisa.
       *
       * Rust verifica inoltre che
       * subscriptionId coincida con
       * quello dello stream attivo.
       */
      enqueueStatsSubscription(
        () => invoke(
          "stop_stats_subscription",
          { subscriptionId }
        )
      ).catch(err => {
        console.error(
          "Errore arresto sottoscrizione statistiche:",
          err
        );
      });
    };

  }, [userId, online]);


  /*
   * ------------------------------------------------
   * RECUPERO STATISTICHE
   * ------------------------------------------------
   *
   * Ricarichiamo i dati quando:
   *
   * - cambia il conducente;
   * - cambia il periodo;
   * - torna la connessione;
   * - cambia il refreshKey del DRIVER;
   * - arriva una notifica gRPC.
   *
   * Le richieste non vengono effettuate
   * quando il server è offline.
   */
  useEffect(() => {
    let cancelled = false;


    async function loadStats() {
      /*
       * Il context sta ancora inizializzando
       * lo stato della connessione.
       */
      if (connected === null) {
        return;
      }


      /*
       * OFFLINE:
       *
       * Nessuna richiesta gRPC.
       * Mostriamo la cache disponibile.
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
        const result = userId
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
            [selectionKey]: result
          })
        );


        setError("");

      } catch (err) {
        if (!cancelled) {
          setError(
            readableStatsError(err)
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
    streamRefreshKey,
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
          onChange={event =>
            setPeriod(event.target.value)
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


      {loading && !stats && (
        <p role="status">
          Caricamento statistiche...
        </p>
      )}


      {error && (
        <p
          className="auth-error"
          role="status"
        >
          {error}
        </p>
      )}


      {stats && (
        <div className="stats-grid">

          <article className="stats-card">

            <h3>
              Distanza totale
            </h3>

            <p>
              {stats.total_distance_km.toFixed(2)} km
            </p>

          </article>


          <article className="stats-card">

            <h3>
              Velocità media
            </h3>

            <p>
              {stats.average_speed_kmh.toFixed(2)} km/h
            </p>

          </article>


          <article className="stats-card">

            <h3>
              Tempo in movimento
            </h3>

            <p>
              {formatDuration(stats.movement_duration_secs)}
            </p>

          </article>


          <article className="stats-card">

            <h3>
              Durata delle pause
            </h3>

            <p>
              {formatDuration(stats.pause_duration_secs)}
            </p>

          </article>

        </div>
      )}

    </section>
  );
}


export default StatsPanel;
