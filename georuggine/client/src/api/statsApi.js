import { invoke } from "@tauri-apps/api/core";

export async function getMyStats(range) {
  return await invoke("get_my_stats", {
    range,
  });
}

export async function getUserStats(userId, range) {
  return await invoke("get_user_stats", {
    userId,
    range,
  });
}
