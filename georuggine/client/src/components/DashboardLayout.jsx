{/* Componente riutilizzabile per Driver e Admin Dashboard */}

import { Link } from "react-router-dom";

import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useAuth } from "../context/AuthContext";

import "../styles/dashboard.css";

function DashboardLayout({ title, role, children }) {

  const navigate = useNavigate();
  const { logout } = useAuth();

  const [loggingOut, setLoggingOut] = useState(false);
  const [logoutError, setLogoutError] = useState("");

  async function handleLogout() {
    setLogoutError("");
    setLoggingOut(true);

    try {
      await logout();
      navigate("/login", { replace: true });
    } catch (err) {
      setLogoutError(
        typeof err === "string"
          ? err
          : err?.message ?? "Errore durante il logout."
      );
    } finally {
      setLoggingOut(false);
    }
  }

  return (
    <div className="dashboard-layout">

      <header className="dashboard-header">
        <Link to="/" className="dashboard-brand">
          GeoRuggine
        </Link>

        <span className="dashboard-role">{role}</span>

        <button
          type="button"
          onClick={handleLogout}
          disabled={loggingOut}
        >
          {loggingOut ? "Disconnessione..." : "Logout"}
        </button>
      </header>

      {logoutError && (
        <p className="form-error" role="alert">
          {logoutError}
        </p>
      )}

      <main className="dashboard-main">
        <h1>{title}</h1>
        {children}
      </main>

    </div>
  );
}

export default DashboardLayout;
