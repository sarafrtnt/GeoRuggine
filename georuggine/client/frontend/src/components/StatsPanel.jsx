// TODO: Importare anche useEffect per recuperare le statistiche
// quando cambia il periodo o l'utente selezionato.
import { useState } from "react";
import "../styles/stats.css";

{/* I mock verranno sostituiti con dati reali/statistiche passate dal server */}

// TODO: Eliminare mockStats quando saranno disponibili
// le statistiche reali tramite le command Tauri.
const mockStats = {
  DAY: {
    distanceKm: 12.5,
    averageSpeedKmh: 35.2,
    movingSeconds: 1200,
    stoppedSeconds: 300,
    disconnectedSeconds: 60,
  },
  WEEK: {
    distanceKm: 85.7,
    averageSpeedKmh: 42.1,
    movingSeconds: 7200,
    stoppedSeconds: 1800,
    disconnectedSeconds: 120,
  },
  MONTH: {
    distanceKm: 340.2,
    averageSpeedKmh: 38.6,
    movingSeconds: 28800,
    stoppedSeconds: 5400,
    disconnectedSeconds: 600,
  },
};

// TODO: Verificare le unità di misura restituite dal server.
// Se le durate saranno espresse in secondi, questa funzione
// potrà rimanere invariata.
function formatDuration(seconds) {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);

  return `${hours}h ${minutes}min`;
}

// TODO: Aggiungere eventualmente la prop userId.
// - Senza userId: statistiche personali (GetMyStats).
// - Con userId: statistiche dell'utente selezionato (GetUserStats).
function StatsPanel() {
  const [period, setPeriod] = useState("DAY");

  // TODO: Sostituire la lettura dei mock con uno stato React:
  // const [stats, setStats] = useState(null);
  const stats = mockStats[period];

  // TODO: Aggiungere gli stati per gestire la richiesta asincrona:
  // const [loading, setLoading] = useState(false);
  // const [error, setError] = useState(null);

  // TODO: Aggiungere useEffect per:
  // 1. Richiedere le statistiche tramite command Tauri.
  // 2. Eseguire GetMyStats oppure GetUserStats.
  // 3. Aggiornare stats con la risposta del server.
  // 4. Gestire loading, error e assenza di dati.
  // 5. Ignorare eventuali risposte asincrone obsolete.
  //
  // L'effetto dipenderà da period e, se presente, userId.

  return (
    <section className="stats-panel">
      <div className="stats-header">
        <h2>Statistiche di viaggio</h2>

        <select
          value={period}
          // TODO: Il cambio di periodo attiverà anche
          // una nuova richiesta al server tramite useEffect.
          onChange={(event) => setPeriod(event.target.value)}
          aria-label="Periodo delle statistiche"
        >
          <option value="DAY">Giorno</option>
          <option value="WEEK">Settimana</option>
          <option value="MONTH">Mese</option>
        </select>
      </div>

      {/* TODO: Gestire i diversi stati della richiesta:
          - loading: mostrare un messaggio di caricamento.
          - error: mostrare un messaggio di errore.
          - stats null/vuote: mostrare "Nessun dato disponibile".
          - successo: visualizzare le card.
      */}

      <div className="stats-grid">
        <article className="stats-card">
          <h3>Distanza totale</h3>
          {/* TODO: Verificare nomi dei campi e unità
              restituite dal server. */}
          <p>{stats.distanceKm.toFixed(2)} km</p>
        </article>

        <article className="stats-card">
          <h3>Velocità media</h3>
          {/* TODO: Verificare nomi dei campi e unità
              restituite dal server. */}
          <p>{stats.averageSpeedKmh.toFixed(2)} km/h</p>
        </article>

        <article className="stats-card">
          <h3>Tempo in movimento</h3>
          <p>{formatDuration(stats.movingSeconds)}</p>
        </article>

        <article className="stats-card">
          <h3>Tempo in sosta</h3>
          <p>{formatDuration(stats.stoppedSeconds)}</p>
        </article>

        <article className="stats-card">
          <h3>Tempo disconnesso</h3>
          <p>{formatDuration(stats.disconnectedSeconds)}</p>
        </article>
      </div>

      {/* TODO: Aggiungere la visualizzazione della traiettoria
          quando avremo verificato i dati effettivamente
          disponibili nelle risposte del server. */}
    </section>
  );
}

export default StatsPanel;
