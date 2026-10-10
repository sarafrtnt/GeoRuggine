import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { registerUser } from "../api/authApi";
import "../styles/auth.css";

function Register() {
  const navigate = useNavigate();

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [success, setSuccess] = useState(false);

  // TODO: Verificare eventuali vincoli aggiuntivi richiesti
  // dal server per username e password.

  async function handleSubmit(event) {
    event.preventDefault();

    setError("");
    setSuccess(false);

    if (password !== confirmPassword) {
      setError("Le password non coincidono.");
      return;
    }

    setLoading(true);

    try {
      const result = await registerUser(
        username.trim(),
        password
      );

      if (!result.success) {
        setError(
          result.message || "Registrazione non riuscita."
        );
        return;
      }

      setSuccess(true);

      setTimeout(() => {
        navigate("/login");
      }, 1000);
    } catch (err) {
      setError(
        typeof err === "string"
          ? err
          : err?.message ?? "Errore durante la registrazione."
      );
    } finally {
      setLoading(false);
    }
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
            disabled={loading}
          />

          <label htmlFor="password">Password</label>
          <input
            id="password"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoComplete="new-password"
            required
            disabled={loading}
          />

          <label htmlFor="confirmPassword">Conferma password</label>
          <input
            id="confirmPassword"
            type="password"
            value={confirmPassword}
            onChange={(event) => setConfirmPassword(event.target.value)}
            autoComplete="new-password"
            required
            disabled={loading}
          />

          {error && (
            <p className="auth-error" role="alert">
              {error}
            </p>
          )}

          {success && (
            <p>
              Registrazione riuscita. Reindirizzamento al login...
            </p>
          )}

          <button type="submit" disabled={loading}>
            {loading ? "Registrazione in corso..." : "Registrati"}
          </button>
        </form>

        <p>
          Hai già un account? <Link to="/login">Accedi</Link>
        </p>
      </section>
    </main>
  );
}

export default Register;