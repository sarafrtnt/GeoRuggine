import { useState } from "react";
import { Link } from "react-router-dom";
import "../styles/auth.css";

// TODO: Importare useNavigate per reindirizzare
// l'utente alla pagina Login dopo la registrazione.

// TODO: Importare la funzione di registrazione tramite Tauri,
// preferibilmente dal modulo authApi.js condiviso.

function Register() {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [error, setError] = useState("");

  // TODO: Aggiungere gli stati per la richiesta asincrona:
  // const [loading, setLoading] = useState(false);
  // const [success, setSuccess] = useState(false);

  // TODO: Rendere handleSubmit asincrona.
  //
  // 1. Mantenere il controllo sulla conferma password.
  // 2. Verificare eventuali vincoli aggiuntivi richiesti
  //    dal server per username e password.
  // 3. Impostare loading = true.
  // 4. Invocare la command Tauri di registrazione.
  // 5. Attendere la risposta del server.
  // 6. Gestire username già esistente, dati non validi,
  //    errori di connessione e altri errori restituiti.
  // 7. In caso di successo, mostrare una conferma e
  //    consentire il passaggio alla pagina Login.
  // 8. Ripristinare loading = false in finally.
  function handleSubmit(event) {
    event.preventDefault();
    setError("");

    if (password !== confirmPassword) {
      setError("Le password non coincidono.");
      return;
    }

    // In seguito chiameremo la command Tauri di registrazione.
    // TODO: Sostituire questo mock con Register tramite Tauri
    // Inviare username e password, NON confirmPassword
    console.log("Registrazione richiesta per:", username);
  }

  return (
    <main className="auth-page">
      <section className="auth-card">
        <h1>GeoRuggine</h1>
        <h2>Registrati</h2>

        <form onSubmit={handleSubmit}>
          <label htmlFor="username">Username</label>
          <input
            id="username"
            type="text"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            autoComplete="username"
            required
          />

          <label htmlFor="password">Password</label>
          <input
            id="password"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoComplete="new-password"
            required
          />

          <label htmlFor="confirmPassword">Conferma password</label>
          <input
            id="confirmPassword"
            type="password"
            value={confirmPassword}
            onChange={(event) => setConfirmPassword(event.target.value)}
            autoComplete="new-password"
            required
          />

          {error && <p className="auth-error" role="alert">{error}</p>}

          {/* TODO: Disabilitare il pulsante durante loading
              ed eventualmente mostrare "Registrazione in corso...".
          */}
          <button type="submit">Registrati</button>

          {/* TODO: Mostrare un messaggio di registrazione riuscita
              prima di navigare verso Login.
              Evitare di mostrare un successo prima che il server
              abbia confermato la creazione dell'account.
          */}
        </form>

        <p>
          Hai già un account? <Link to="/login">Accedi</Link>
        </p>
      </section>
    </main>
  );
}

export default Register;
