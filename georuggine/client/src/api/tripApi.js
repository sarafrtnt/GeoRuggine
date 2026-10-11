import { invoke } from "@tauri-apps/api/core";

export async function startTrip() {
  return await invoke("start_trip");
}

export async function endTrip() {
  return await invoke("end_trip");
}

export async function getClientState() {
  return await invoke("get_client_state");
}

export async function recoverTrip() {
  return await invoke("recover_trip");
}