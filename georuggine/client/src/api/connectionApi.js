import { invoke } from "@tauri-apps/api/core";


export async function getServerConnectionState() {

  return await invoke(
    "get_server_connection_state"
  );
}