// Componente riutilizzabile per Driver e Admin Dashboard

import {
  Link,
  NavLink,
  useNavigate
} from "react-router-dom";

import {
  useState
} from "react";

import {
  useAuth
} from "../context/AuthContext";

import {
  useServerConnection
} from "../context/ServerConnectionContext";

import "../styles/dashboard.css";


function DashboardLayout({
  title,
  role,
  children
}) {

  const navigate =
    useNavigate();


  const {
    session,
    logout
  } =
    useAuth();


  const {
    connected,
    online
  } =
    useServerConnection();


  const [loggingOut, setLoggingOut] =
    useState(false);


  const [logoutError, setLogoutError] =
    useState("");


  const normalizedRole =
    role?.toUpperCase();


  const dashboardPath =
    normalizedRole === "ADMIN"
      ? "/admin"
      : "/driver";


  const messagesPath =
    normalizedRole === "ADMIN"
      ? "/admin/messages"
      : "/driver/messages";


  async function handleLogout() {

    setLogoutError("");

    setLoggingOut(true);


    try {

      await logout();

      navigate(
        "/login",
        {
          replace: true
        }
      );

    } catch (err) {

      setLogoutError(
        typeof err === "string"
          ? err
          : err?.message
            ?? "Errore durante il logout."
      );

    } finally {

      setLoggingOut(false);
    }
  }


  return (
    <div className="dashboard-layout">

      <header className="dashboard-header">

        <div className="dashboard-header-left">

          <Link
            to={dashboardPath}
            className="dashboard-brand"
          >
            <span className="dashboard-brand-mark">
              G
            </span>

            <span>
              GeoRuggine
            </span>
          </Link>


          <nav
            className="dashboard-navigation"
            aria-label="Navigazione principale"
          >

            <NavLink
              to={dashboardPath}
              end
              className={
                ({ isActive }) =>
                  `dashboard-nav-link ${
                    isActive
                      ? "dashboard-nav-link-active"
                      : ""
                  }`
              }
            >
              Dashboard
            </NavLink>


            <NavLink
              to={messagesPath}
              className={
                ({ isActive }) =>
                  `dashboard-nav-link ${
                    isActive
                      ? "dashboard-nav-link-active"
                      : ""
                  }`
              }
            >
              Messaggi
            </NavLink>

          </nav>

        </div>


        <div className="dashboard-header-right">

          <div
            className={
              `connection-badge ${
                online
                  ? "connection-badge-online"
                  : "connection-badge-offline"
              }`
            }
          >
            <span className="connection-dot" />

            {
              connected === null
                ? "Connessione..."
                : online
                  ? "Online"
                  : "Offline"
            }
          </div>


          <div className="dashboard-user">

            <div className="dashboard-user-avatar">
              {
                session?.username
                  ?.charAt(0)
                  ?.toUpperCase()
                || "U"
              }
            </div>


            <div className="dashboard-user-info">

              <span className="dashboard-username">
                {
                  session?.username
                  || "Utente"
                }
              </span>

              <span className="dashboard-role">
                {role}
              </span>

            </div>

          </div>


          <button
            type="button"
            className="dashboard-logout"
            onClick={handleLogout}
            disabled={loggingOut}
          >
            {
              loggingOut
                ? "Disconnessione..."
                : "Logout"
            }
          </button>

        </div>

      </header>


      {
        logoutError
        && (
          <div className="dashboard-global-error">

            <p
              className="form-error"
              role="alert"
            >
              {logoutError}
            </p>

          </div>
        )
      }


      <main className="dashboard-main">

        <div className="dashboard-page-header">

          <div>

            <p className="dashboard-page-eyebrow">
              GeoRuggine
            </p>

            <h1>
              {title}
            </h1>

          </div>

        </div>


        {children}

      </main>

    </div>
  );
}


export default DashboardLayout;