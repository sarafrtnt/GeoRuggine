import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { getRoleFromToken, loginUser } from "../api/authApi";
import "../styles/auth.css";

// TODO: Integrare la gestione condivisa della sessione
// per permettere ad App.jsx e alle altre pagine di conoscere
// lo stato di autenticazione e il ruolo dell'utente.

function Login() {
  const navigate = useNavigate();

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  async function handleSubmit(event) {
    event.preventDefault();

    setError("");
    setLoading(true);

    try {
      const result = await loginUser(
        username.trim(),
        password
      );

      const role = getRoleFromToken(result.token);

      if (!role) {
        throw new Error(
          "Impossibile determinare il ruolo dell'utente."
        );
      }

      // Il JWT viene mantenuto nello stato Rust del client.
      // Questi dati servono solo alla UI React.
      sessionStorage.setItem("username", result.username);
      sessionStorage.setItem("role", role);

      if (role.toUpperCase() === "ADMIN") {
        navigate("/admin");
        return;
      }

      if (role.toUpperCase() === "DRIVER") {
        navigate("/driver");
        return;
      }

      throw new Error("Ruolo utente non riconosciuto.");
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

        <form onSubmit={handleSubmit}>
          <label htmlFor="username">Username</label>
          <input
            id="username"
            type="text"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            autoComplete="username"
            required
            disabled={loading}
          />

          <label htmlFor="password">Password</label>
          <input
            id="password"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoComplete="current-password"
            required
            disabled={loading}
          />

          <button type="submit" disabled={loading}>
            {loading ? "Accesso in corso..." : "Accedi"}
          </button>

          {error && (
            <p className="auth-error" role="alert">
              {error}
            </p>
          )}
        </form>

        <p>
          Non hai un account? <Link to="/register">Registrati</Link>
        </p>
      </section>
    </main>
  );
}

export default Login;