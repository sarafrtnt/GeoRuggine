import { invoke } from "@tauri-apps/api/core";

export async function loginUser(username, password) {
  return await invoke("login", {
    username,
    password,
  });
}

export async function registerUser(username, password) {
  return await invoke("register", {
    username,
    password,
  });
}

export function getRoleFromToken(token) {
  try {
    const parts = token.split(".");

    if (parts.length !== 3) {
      throw new Error("JWT non valido");
    }

    let payload = parts[1]
      .replace(/-/g, "+")
      .replace(/_/g, "/");

    while (payload.length % 4 !== 0) {
      payload += "=";
    }

    const claims = JSON.parse(
      atob(payload)
    );

    return claims.role ?? null;
  } catch {
    return null;
  }
}


/*
 * Recupera le informazioni della sessione corrente
 */
export async function getSession() {
  return await invoke("get_session");
}


/*
 * Esegue il logout tramite il backend Tauri.
 * Interrompe il tracking locale e cancella la sessione Rust.
 * Non termina l'eventuale viaggio sul server.
 */
export async function logoutUser() {
  return await invoke("logout");
}