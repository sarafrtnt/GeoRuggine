import {
  createContext,
  useContext,
  useEffect,
  useState,
} from "react";

import { getSession, logoutUser } from "../api/authApi";

const AuthContext = createContext(null);

export function AuthProvider({ children }) {
  const [session, setSession] = useState(null);
  const [loading, setLoading] = useState(true);

  // Recupera la sessione dal backend Tauri
  async function refreshSession() {
    try {
      const currentSession = await getSession();
      setSession(currentSession);

      return currentSession; 
    } catch (error) {
      console.error(
        "Errore durante il recupero della sessione:",
        error
      );

      setSession(null);
      throw error;
    } finally {
      setLoading(false);
    }
  }

  async function logout() {
    
    await logoutUser();
    await refreshSession();

  }

  // Controlla la sessione all'avvio dell'applicazione
  useEffect(() => {
    refreshSession().catch((error) => {
      console.error(
        "Impossibile inizializzare la sessione:",
        error
      );
    });
  }, []);

  return (
    <AuthContext.Provider
      value={{
        session,
        loading,
        refreshSession,
        logout,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

// Hook per accedere alla sessione da qualsiasi componente
export function useAuth() {
  const context = useContext(AuthContext);

  if (!context) {
    throw new Error(
      "useAuth deve essere utilizzato all'interno di AuthProvider"
    );
  }

  return context;
}