import { Navigate, Route, Routes } from "react-router-dom";

import Login from "./pages/Login";
import Register from "./pages/Register";
import DriverDashboard from "./pages/DriverDashboard";
import AdminDashboard from "./pages/AdminDashboard";

function App() {
  return (
    <Routes>
      <Route path="/" element={<Navigate to="/login" replace />} />
      <Route path="/login" element={<Login />} />
      <Route path="/register" element={<Register />} />

      {/* TODO -> successivamente aggiungere protezione in base a sessione e ruolo */}
      <Route path="/driver" element={<DriverDashboard />} />
      <Route path="/admin" element={<AdminDashboard />} />

      {/* Si può optare per una pagina NotFound */}
      <Route path="*" element={<Navigate to="/login" replace />} />
    </Routes>
  );
}

export default App;