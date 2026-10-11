
import { useState } from "react";
import DashboardLayout from "../components/DashboardLayout";
import StatsPanel from "../components/StatsPanel";

// Verifica validità UUID
function isValidUuid(value) {
  return /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(value);
}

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

    if (!isValidUuid(userId)) {
      setError("Inserisci un UUID valido.");
      return;
    }
    // Nota: il server rimane responsabile dell'autorizzazione
    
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

          <StatsPanel userId={selectedUserId}/>
        </>
      )}

      {/* TODO: Integrare successivamente eventuali funzionalità
          di messaggistica amministratore */}
    </DashboardLayout>
  );
}

export default AdminDashboard;
