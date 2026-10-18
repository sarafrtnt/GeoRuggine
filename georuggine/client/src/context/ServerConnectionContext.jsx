import {
  createContext,
  useContext,
  useEffect,
  useState,
} from "react";

import { listen } from "@tauri-apps/api/event";

import {
  getServerConnectionState
} from "../api/connectionApi";


const ServerConnectionContext =
  createContext(null);


export function ServerConnectionProvider({
  children
}) {

  /*
   * null  = stato iniziale ancora sconosciuto
   * true  = server raggiungibile
   * false = server non raggiungibile
   */
  const [
    connected,
    setConnected
  ] =
    useState(null);


  useEffect(() => {

    let cancelled = false;

    let unlisten = null;


    async function initializeConnectionState() {

      /*
       * Registriamo PRIMA il listener.
       *
       * Così non perdiamo un cambio di stato
       * che avviene mentre stiamo leggendo
       * il valore iniziale dal backend.
       */
      const stopListening =
        await listen(
          "server-connection-changed",
          event => {

            if (!cancelled) {

              setConnected(
                event.payload === true
              );
            }
          }
        );


      if (cancelled) {

        stopListening();

        return;
      }


      unlisten =
        stopListening;


      /*
       * Dopo aver registrato il listener,
       * leggiamo lo stato corrente autorevole
       * dal backend Rust.
       */
      try {

        const currentState =
          await getServerConnectionState();


        if (!cancelled) {

          setConnected(
            currentState === true
          );
        }


      } catch (error) {

        /*
         * Non assumiamo automaticamente offline
         * se fallisce la command locale Tauri.
         *
         * Questo sarebbe un errore interno
         * diverso dall'indisponibilità del server.
         */
        console.error(
          "Impossibile leggere lo stato della connessione:",
          error
        );
      }
    }


    initializeConnectionState();


    return () => {

      cancelled = true;


      if (unlisten) {
        unlisten();
      }
    };

  }, []);


  return (
    <ServerConnectionContext.Provider
      value={{
        connected,

        online:
          connected === true,

        offline:
          connected === false,

        connectionKnown:
          connected !== null,
      }}
    >
      {children}
    </ServerConnectionContext.Provider>
  );
}


export function useServerConnection() {

  const context =
    useContext(
      ServerConnectionContext
    );


  if (!context) {

    throw new Error(
      "useServerConnection deve essere usato dentro ServerConnectionProvider"
    );
  }


  return context;
}