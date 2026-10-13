import { Navigate, Route, Routes } from "react-router-dom";

import Login from "./pages/Login";
import Register from "./pages/Register";
import DriverDashboard from "./pages/DriverDashboard";
import AdminDashboard from "./pages/AdminDashboard";
import ProtectedRoute from "./components/ProtectedRoute";
import { useAuth } from "./context/AuthContext";


function InitialRoute() {
  const { session, loading } = useAuth();

  if (loading) {
    return <p>Verifica della sessione in corso...</p>;
  }

  if (!session?.authenticated) {
    return <Navigate to="/login" replace />;
  }

  if (session.role === "ADMIN") {
    return <Navigate to="/admin" replace />;
  }

  if (session.role === "DRIVER") {
    return <Navigate to="/driver" replace />;
  }

  return <Navigate to="/login" replace />;
}


function App() {
  return (
    <Routes>
      <Route path="/" element={<InitialRoute />} />

      <Route
        path="/login"
        element={<Login />}
      />

      <Route
        path="/register"
        element={<Register />}
      />

      <Route
        path="/driver"
        element={
          <ProtectedRoute allowedRole="DRIVER">
            <DriverDashboard />
          </ProtectedRoute>
        }
      />

      <Route
        path="/admin"
        element={
          <ProtectedRoute allowedRole="ADMIN">
            <AdminDashboard />
          </ProtectedRoute>
        }
      />

      {/* Si può optare per una pagina NotFound */}
      <Route
        path="*"
        element={<Navigate to="/" replace />}
      />
    </Routes>
  );
}

export default App;