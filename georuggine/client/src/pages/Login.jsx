
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";

import { loginUser } from "../api/authApi";
import { useAuth } from "../context/AuthContext";

import "../styles/auth.css";

function Login() {
  const navigate = useNavigate();

  const {
    refreshSession,
    sessionExpiredMessage,
    clearSessionExpiredMessage
  } = useAuth();

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  async function handleSubmit(event) {
    event.preventDefault();

    setError("");
    setLoading(true);

    try {
      await loginUser(username, password);

      // Recupera la sessione aggiornata dal backend Rust.
      const currentSession = await refreshSession();

      if (!currentSession?.authenticated) {
        throw new Error(
          "Impossibile recuperare la sessione dopo il login."
        );
      }

      /*
       * Il nuovo login è riuscito.
       * Il vecchio messaggio di sessione
       * scaduta non è più necessario.
       */
      clearSessionExpiredMessage();

      // Reindirizza in base al ruolo.
      if (currentSession.role === "ADMIN") {
        navigate("/admin");
      } else if (currentSession.role === "DRIVER") {
        navigate("/driver");
      } else {
        throw new Error("Ruolo utente non riconosciuto.");
      }

    } catch (err) {
      setError(
        typeof err === "string"
          ? err
          : err?.message ?? "Errore durante il login."
      );

    } finally {
      setLoading(false);
    }
  }

  return (
    <main className="auth-page">
      <section className="auth-card">

        <h1>GeoRuggine</h1>
        <h2>Accedi</h2>

        {sessionExpiredMessage && (
          <p className="auth-error" role="alert">
            {sessionExpiredMessage}
          </p>
        )}

        <form onSubmit={handleSubmit}>

          <label htmlFor="username">
            Username
          </label>

          <input
            id="username"
            type="text"
            value={username}
            onChange={event =>
              setUsername(event.target.value)
            }
            autoComplete="username"
            required
            disabled={loading}
          />

          <label htmlFor="password">
            Password
          </label>

          <input
            id="password"
            type="password"
            value={password}
            onChange={event =>
              setPassword(event.target.value)
            }
            autoComplete="current-password"
            required
            disabled={loading}
          />

          <button
            type="submit"
            disabled={loading}
          >
            {loading ? "Accesso in corso..." : "Accedi"}
          </button>

          {error && (
            <p className="auth-error" role="alert">
              {error}
            </p>
          )}

        </form>

        <p>
          Non hai un account?{" "}
          <Link to="/register">
            Registrati
          </Link>
        </p>

      </section>
    </main>
  );
}

export default Login;
