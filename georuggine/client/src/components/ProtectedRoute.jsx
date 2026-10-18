
import { Navigate } from "react-router-dom";
import { useAuth } from "../context/AuthContext";
import LoadingScreen from "./LoadingScreen";

function ProtectedRoute({ children, allowedRole }) {
  const { session, loading } = useAuth();

  // Attende il recupero della sessione da Rust
  if (loading) {
    return <LoadingScreen />;
  }

  // Nessun utente autenticato
  if (!session?.authenticated) {
    return <Navigate to="/login" replace />;
  }

  // Utente autenticato, ma con ruolo non autorizzato
  if (session.role !== allowedRole) {
    if (session.role === "ADMIN") {
      return <Navigate to="/admin" replace />;
    }

    if (session.role === "DRIVER") {
      return <Navigate to="/driver" replace />;
    }

    return <Navigate to="/login" replace />;
  }

  // Utente autenticato e autorizzato
  return children;
}

export default ProtectedRoute;
