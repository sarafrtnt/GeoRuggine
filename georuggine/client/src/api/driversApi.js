import { invoke } from "@tauri-apps/api/core";

// Recupera dal server i DRIVER (solo per utenti ADMIN).
// Risultato: [{ user_id, username }, ...]
export async function getDrivers() {
  return await invoke("get_drivers");
}