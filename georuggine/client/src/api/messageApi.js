import { invoke } from "@tauri-apps/api/core";

// Recupera dal server lo storico dei messaggi
// dell'utente autenticato.
export async function getMessageHistory() {
    return await invoke("get_message_history");
}