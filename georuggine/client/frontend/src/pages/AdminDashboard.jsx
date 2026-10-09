
import { useState } from "react";
import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

function AdminDashboard() {
  const [userIdInput, setUserIdInput] = useState("");
  const [selectedUserId, setSelectedUserId] = useState(null);
  const [error, setError] = useState("");

  function handleSelectUser(event) {
    event.preventDefault();
    setError("");

    const userId = userIdInput.trim();

    if (!userId) {
      setError("Inserisci l'UUID dell'utente.");
      return;
    }

    // TODO: Verificare il formato UUID.
    // TODO: Verificare che GetUserStats accetti l'identificativo
    // dell'utente e che la sessione abbia il ruolo ADMIN.
    //
    // Il server rimane responsabile dell'autorizzazione.
    setSelectedUserId(userId);
  }

  return (
    <DashboardLayout
      title="Dashboard amministratore"
      role="ADMIN"
    >
      <section className="dashboard-card">
        <h2>Statistiche utenti</h2>

        <p>
          Seleziona un utente per consultarne le statistiche.
        </p>

        <form
          className="admin-user-form"
          onSubmit={handleSelectUser}
        >
          <label htmlFor="userId">
            UUID utente
          </label>

          <input
            id="userId"
            type="text"
            value={userIdInput}
            onChange={(event) =>
              setUserIdInput(event.target.value)
            }
            placeholder="Inserisci UUID"
            required
          />

          <button type="submit">
            Visualizza statistiche
          </button>
        </form>

        {error && (
          <p className="auth-error" role="alert">
            {error}
          </p>
        )}
      </section>

      {selectedUserId && (
        <>
          <p className="admin-selected-user">
            Utente selezionato: {selectedUserId}
          </p>

          {/* TODO: Passare selectedUserId a StatsPanel quando
              implementeremo GetUserStats tramite Tauri.

              Esempio futuro:
              <StatsPanel userId={selectedUserId} />

              Attualmente StatsPanel mostra ancora mock personali,
              NON le statistiche dell'utente selezionato.
          */}
          <StatsPanel />
        </>
      )}

      {/* TODO: Integrare successivamente eventuali funzionalità
          di messaggistica amministratore sviluppate da Asia. */}
    </DashboardLayout>
  );
}

export default AdminDashboard;
