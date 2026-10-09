
import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

function DriverDashboard() {
  // Dati dimostrativi: saranno sostituiti dalle command Tauri quando verranno implementate
  {/*
    TODO: Sostituire questo oggetto statico con i dati reali.
    Verosimilmente sarà una cosa tipo:
    
    const [tripId, setTripId] = useState(null);
    const [status, setStatus] = useState("DISCONNECTED");
    const [position, setPosition] = useState(null);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState(null);

    Il trip sarà considerato attivo quando esiste un tripId.
    const tripActive = tripId !== null;
  
 */}
  const trip = {
    active: false,
    status: "DISCONNECTED",
    position: null,
  };

  // TODO: Implementare handleStartTrip().
  //
  // 1. Impostare loading = true.
  // 2. Invocare la command Tauri start_trip.
  // 3. Attendere la risposta del server.
  // 4. Recuperare il trip UUID restituito.
  // 5. Aggiornare lo stato React solo dopo il successo.
  // 6. Gestire eventuali errori.
  //
  // IMPORTANTE: non simulare l'avvio del viaggio
  // modificando soltanto lo stato React.


  // TODO: Implementare handleEndTrip().
  //
  // 1. Verificare che esista un trip attivo.
  // 2. Impostare loading = true.
  // 3. Invocare la command Tauri end_trip.
  // 4. Attendere la conferma del server.
  // 5. Azzerare tripId, status e position dopo il successo.
  // 6. Gestire eventuali errori.
  //
  // Il tracking effettivo sarà gestito da Sara nel backend Rust.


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
          {trip.active
            ? "Viaggio in corso"
            : "Nessun viaggio attivo"}
        </p>

        <div className="trip-actions">
          {/* TODO: Collegare il pulsante a handleStartTrip.
              Aggiungere onClick={handleStartTrip}.
              Disabilitarlo anche durante loading.
              Sostituire trip.active con tripActive.
          */}
          <button type="button" disabled={trip.active}>
            Avvia viaggio
          </button>

          {/* TODO: Collegare il pulsante a handleEndTrip.
              Aggiungere onClick={handleEndTrip}.
              Disabilitarlo anche durante loading.
              Sostituire trip.active con tripActive.
          */}
          <button type="button" disabled={!trip.active}>
            Termina viaggio
          </button>
        </div>

        {/* TODO: Visualizzare eventuali errori restituiti
            dalle command Tauri (es. sessione scaduta,
            connessione assente, trip non valido).
        */}
      </section>

      <section className="dashboard-grid">
        <div className="dashboard-card">
          <p className="dashboard-stat-label">
            Stato corrente
          </p>
          
          {/* TODO: Sostituire trip.status con lo stato reale
              restituito dal backend.
              Non calcolare MOVING/STOPPED in React.
          */}
          <p className="dashboard-stat-value">
            {trip.status}
          </p>
        </div>

        <div className="dashboard-card">
          <p className="dashboard-stat-label">
            Ultima posizione
          </p>

          {/* TODO: Sostituire trip.position con le coordinate
              ricevute dal backend Tauri.
              Gestire il caso in cui non siano ancora disponibili.
          */}
          <p className="dashboard-stat-value">
            {trip.position
              ? `${trip.position.latitude}, ${trip.position.longitude}`
              : "Non disponibile"}
          </p>
        </div>
      </section>

      {/* TODO: Integrare StatsPanel con le statistiche reali.
          Il componente gestirà GetMyStats tramite Tauri.
          Non sarà necessario calcolare le statistiche qui.
      */}
      <StatsPanel/>
    </DashboardLayout>
  );
}

export default DriverDashboard;
