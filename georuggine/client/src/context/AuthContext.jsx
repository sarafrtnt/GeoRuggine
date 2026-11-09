
import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";

import { listen } from "@tauri-apps/api/event";

import { getSession, logoutUser } from "../api/authApi";

const AuthContext = createContext(null);

const SESSION_EXPIRED_MESSAGE =
  "La sessione è scaduta. Effettua nuovamente il login.";

export function AuthProvider({ children }) {
  const [session, setSession] = useState(null);
  const [loading, setLoading] = useState(true);

  const [sessionExpiredMessage, setSessionExpiredMessage] =
    useState("");

  /*
   * Identifica le modifiche dell'autenticazione.
   *
   * Se una richiesta di recupero della sessione
   * è ancora in corso quando arriva
   * session-expired, non deve ripristinare
   * una sessione ormai invalidata.
   */
  const authVersion = useRef(0);

  /*
   * Recupera la sessione dal backend Tauri.
   *
   * Manteniamo la stessa interfaccia pubblica
   * utilizzata dalle altre componenti.
   */
  async function refreshSession() {
    const requestVersion = authVersion.current;

    try {
      const currentSession = await getSession();

      /*
       * Ignoriamo i risultati di una richiesta
       * precedente a una invalidazione.
       */
      if (requestVersion === authVersion.current) {
        setSession(currentSession);
      }

      return currentSession;

    } catch (error) {
      console.error(
        "Errore durante il recupero della sessione:",
        error
      );

      if (requestVersion === authVersion.current) {
        setSession(null);
      }

      throw error;

    } finally {
      setLoading(false);
    }
  }

  /*
   * Logout richiesto esplicitamente dall'utente.
   */
  async function logout() {
    await logoutUser();

    authVersion.current += 1;

    setSession(null);
    setSessionExpiredMessage("");

    await refreshSession();
  }

  /*
   * Inizializzazione dell'autenticazione.
   *
   * Registriamo prima il listener per la
   * scadenza della sessione e soltanto dopo
   * recuperiamo la sessione da Sled.
   */
  useEffect(() => {
    let cancelled = false;
    let unlisten = null;

    async function initializeAuth() {
      try {
        const stopListening = await listen(
          "session-expired",
          event => {
            if (cancelled) {
              return;
            }

            /*
             * Invalida eventuali recuperi della
             * sessione ancora in corso.
             */
            authVersion.current += 1;

            /*
             * Il backend Rust ha già invalidato
             * il JWT in memoria e in Sled.
             *
             * Non richiamiamo logoutUser():
             * rischieremmo di interferire con
             * la procedura già eseguita.
             */
            setSession(null);

            setSessionExpiredMessage(
              typeof event.payload === "string"
                && event.payload.trim()
                  ? event.payload
                  : SESSION_EXPIRED_MESSAGE
            );

            setLoading(false);
          }
        );

        if (cancelled) {
          stopListening();
          return;
        }

        unlisten = stopListening;

        /*
         * Ora possiamo leggere la sessione.
         * Eventuali eventi di scadenza verranno
         * già intercettati dal listener.
         */
        await refreshSession();

      } catch (error) {
        if (!cancelled) {
          console.error(
            "Impossibile inizializzare la sessione:",
            error
          );
        }

      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    initializeAuth();

    return () => {
      cancelled = true;

      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  return (
    <AuthContext.Provider
      value={{
        session,
        loading,
        refreshSession,
        logout,
        sessionExpiredMessage,
        clearSessionExpiredMessage: () =>
          setSessionExpiredMessage(""),
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

// Hook per accedere alla sessione da qualsiasi componente.
export function useAuth() {
  const context = useContext(AuthContext);

  if (!context) {
    throw new Error(
      "useAuth deve essere utilizzato all'interno di AuthProvider"
    );
  }

  return context;
}
