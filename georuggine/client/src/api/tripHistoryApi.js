
import { invoke } from "@tauri-apps/api/core";

/*
 * Recupera una pagina di viaggi conclusi
 * dell'utente DRIVER autenticato.
 *
 * Il backend applica un limite massimo
 * di 50 viaggi per richiesta.
 */
export async function getMyTripHistory(
  limit = 20,
  offset = 0
) {
  return invoke("get_my_trip_history", {
    limit,
    offset
  });
}

/*
 * Recupera il dettaglio di un viaggio concluso:
 * - informazioni generali;
 * - traiettoria registrata in PostgreSQL.
 *
 * La proprietà del viaggio viene verificata
 * dal server tramite JWT.
 */
export async function getMyTripDetails(tripId) {
  return invoke("get_my_trip_details", {
    tripId
  });
}
