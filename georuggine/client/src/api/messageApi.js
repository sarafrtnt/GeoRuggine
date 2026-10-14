import { invoke } from "@tauri-apps/api/core";


// Recupera lo storico locale dei messaggi
// salvato in Sled per l'utente autenticato.
export async function getCachedMessageHistory() {
    return await invoke("get_cached_message_history");
}


// Recupera dal server lo storico dei messaggi
// dell'utente autenticato.
export async function getMessageHistory() {
    return await invoke("get_message_history");
}


// Invia un messaggio dal DRIVER al server.
export async function sendMessageToServer(content) {
    return await invoke("send_message_to_server", {
        content,
    });
}


// Invia un messaggio diretto dall'ADMIN a uno specifico DRIVER.
export async function sendDirectMessage(receiverId, content) {
    return await invoke("send_direct_message", {
        receiverId,
        content,
    });
}


// Invia un messaggio broadcast dall'ADMIN a tutti i DRIVER.
export async function sendBroadcastMessage(content) {
    return await invoke("send_broadcast_message", {
        content,
    });
}