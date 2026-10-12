mod commands;
mod network;
mod randomwalker;
mod state;

use commands::state::{
    get_client_state,
    get_session,
};

use commands::auth::{
    login,
    logout,
    register,
};

use commands::trip::{
    start_trip,
    recover_trip,
    end_trip,
};

use state::{
    AppState,
    Coordinate,
};

use commands::stats::{
    get_my_stats,
    get_user_stats,
};

use commands::message::{
    get_message_history,
    send_message_to_server,
    send_direct_message,
    send_broadcast_message,
};

#[cfg_attr(
    mobile,
    tauri::mobile_entry_point
)]
pub fn run() {

    let start_position =
        Coordinate::new(
            45.0703,
            7.6869,
        );


    tauri::Builder::default()

        .manage(
            AppState::new(
                start_position
            )
        )

        .invoke_handler(
            tauri::generate_handler![
                register,
                login,
                logout,
                start_trip,
                recover_trip,
                end_trip,
                get_client_state,
                get_session,
                get_my_stats,
                get_user_stats,
                get_message_history,
                send_message_to_server,
                send_direct_message,
                send_broadcast_message
            ]
        )

        .setup(|app| {

            if cfg!(
                debug_assertions
            ) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(
                            log::LevelFilter::Info
                        )
                        .build(),
                )?;
            }


            Ok(())
        })

        .run(
            tauri::generate_context!()
        )

        .expect(
            "error while building tauri application"
        );
}