{/* Componente riutilizzabile per Driver e Admin Dashboard */}

import { Link } from "react-router-dom";
import "../styles/dashboard.css";

function DashboardLayout({ title, role, children }) {
  return (
    <div className="dashboard-layout">
      <header className="dashboard-header">
        <Link to="/" className="dashboard-brand">
          GeoRuggine
        </Link>

        <span className="dashboard-role">{role}</span>
      </header>

      <main className="dashboard-main">
        <h1>{title}</h1>
        {children}
      </main>
    </div>
  );
}

export default DashboardLayout;
