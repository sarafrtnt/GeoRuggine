
import {
  Navigate,
  Route,
  Routes
} from "react-router-dom";

import Login from "./pages/Login";
import Register from "./pages/Register";

import DriverDashboard from "./pages/DriverDashboard";
import DriverMessages from "./pages/DriverMessages";
import DriverTrips from "./pages/DriverTrips";

import AdminDashboard from "./pages/AdminDashboard";
import AdminMessages from "./pages/AdminMessages";

import ProtectedRoute from "./components/ProtectedRoute";
import LoadingScreen from "./components/LoadingScreen";

import { useAuth } from "./context/AuthContext";


function InitialRoute() {
  const { session, loading } = useAuth();

  if (loading) {
    return <LoadingScreen />;
  }

  if (!session?.authenticated) {
    return (
      <Navigate to="/login" replace />
    );
  }

  if (session.role === "ADMIN") {
    return (
      <Navigate to="/admin" replace />
    );
  }

  if (session.role === "DRIVER") {
    return (
      <Navigate to="/driver" replace />
    );
  }

  return (
    <Navigate to="/login" replace />
  );
}


function App() {
  return (
    <Routes>

      <Route
        path="/"
        element={<InitialRoute />}
      />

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
        path="/driver/trips"
        element={
          <ProtectedRoute allowedRole="DRIVER">
            <DriverTrips />
          </ProtectedRoute>
        }
      />

      <Route
        path="/driver/messages"
        element={
          <ProtectedRoute allowedRole="DRIVER">
            <DriverMessages />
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

      <Route
        path="/admin/messages"
        element={
          <ProtectedRoute allowedRole="ADMIN">
            <AdminMessages />
          </ProtectedRoute>
        }
      />

      <Route
        path="*"
        element={
          <Navigate to="/" replace />
        }
      />

    </Routes>
  );
}


export default App;
