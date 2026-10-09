
import { useState } from "react";
import { Link } from "react-router-dom";
import "../styles/auth.css";

// TODO: Importare useNavigate per reindirizzare l'utente
// alla dashboard corretta dopo il login.

// TODO: Importare la funzione per il login tramite Tauri.
// Preferibilmente da un modulo condiviso (es. authApi.js),
// evitando di utilizzare invoke() direttamente nella pagina.

// TODO: Integrare la gestione condivisa della sessione
// per permettere ad App.jsx e alle altre pagine di conoscere
// lo stato di autenticazione e il ruolo dell'utente.

function Login() {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");


  // TODO: Aggiungere gli stati per gestire la richiesta:
  // const [loading, setLoading] = useState(false);
  // const [error, setError] = useState("");

  // TODO: Rendere handleSubmit asincrona.
  //
  // 1. Impostare loading = true.
  // 2. Invocare la command Tauri di login.
  // 3. Attendere la risposta del server.
  // 4. In caso di successo, aggiornare la sessione client.
  // 5. Recuperare il ruolo DRIVER/ADMIN tramite il
  //    meccanismo concordato con Sara.
  // 6. Reindirizzare alla dashboard appropriata.
  // 7. Gestire credenziali errate, errori di rete e
  //    indisponibilità del server.
  // 8. Ripristinare loading = false in finally.

  function handleSubmit(event) {
    event.preventDefault();

    //!!! TODO: Sostituire questo mock con il login reale (chiamata asincrona alla command Tauri di autenticazione)
    console.log("Richiesta di login per:", username);
  }

  return (
    <main className="auth-page">
      <section className="auth-card">
        <h1>GeoRuggine</h1>
        <h2>Accedi</h2>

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
            autoComplete="current-password"
            required
          />

          {/* TODO: Disabilitare il pulsante durante loading
              ed eventualmente mostrare "Accesso in corso...".
          */}
          <button type="submit">Accedi</button>

          {/* TODO: Visualizzare gli errori di autenticazione
              tramite error e la classe auth-error.
              Usare role="alert" per renderli accessibili.
          */}
        </form>

        <p>
          Non hai un account? <Link to="/register">Registrati</Link>
        </p>
      </section>
    </main>
  );
}

export default Login;
