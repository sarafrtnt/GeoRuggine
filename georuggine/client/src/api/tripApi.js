import { invoke } from "@tauri-apps/api/core";

export async function startTrip() {
  return await invoke("start_trip");
}

export async function endTrip() {
  return await invoke("end_trip");
}