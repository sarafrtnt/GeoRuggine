
mod commands;
mod database;
mod network;
mod randomwalker;
mod state;

use commands::state::{
    get_cached_current_trip,
    get_client_state,
    get_server_connection_state,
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

use commands::trip_history::{
    get_my_trip_history,
    get_my_trip_details,
};

use database::connection::LocalDatabase;

use state::{
    AppState,
    Coordinate,
};

use commands::stats::{
    get_my_stats,
    get_user_stats,
};

use commands::drivers::get_drivers;

use commands::message::{
    get_cached_message_history,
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

    use tauri::Manager;

    let start_position =
        Coordinate::new(
            45.0703,
            7.6869,
        );

    let mut builder =
        tauri::Builder::default();


    #[cfg(desktop)]
    {
        builder =
            builder.plugin(
                tauri_plugin_single_instance::init(
                    |app, _args, _cwd| {

                        // Se viene avviata una seconda copia
                        // dell'app sullo stesso dispositivo,
                        // viene mantenuta l'istanza già attiva.
                        if let Some(window) =
                            app.get_webview_window(
                                "main"
                            )
                        {
                            let _ =
                                window.show();

                            let _ =
                                window.set_focus();
                        }
                    }
                )
            );
    }


    builder

        .invoke_handler(
            tauri::generate_handler![
                register,
                login,
                logout,
                start_trip,
                recover_trip,
                end_trip,
                get_my_trip_history,
                get_my_trip_details,
                get_client_state,
                get_cached_current_trip,
                get_server_connection_state,
                get_session,
                get_my_stats,
                get_user_stats,
                get_drivers,
                get_cached_message_history,
                get_message_history,
                send_message_to_server,
                send_direct_message,
                send_broadcast_message
            ]
        )

        .setup(
            move |app| {

                let app_data_dir =
                    app.path()
                        .app_data_dir()?;

                let database =
                    LocalDatabase::open(
                        &app_data_dir
                    )
                    .map_err(|error| {
                        std::io::Error::other(
                            error
                        )
                    })?;

                let client_instance_id =
                    database
                        .load_or_create_client_instance_id()
                        .map_err(|error| {
                            std::io::Error::other(
                                error
                            )
                        })?;

                app.manage(
                    AppState::new(
                        start_position,
                        client_instance_id,
                        database,
                    )
                );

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
            }
        )

        .run(
            tauri::generate_context!()
        )

        .expect(
            "error while building tauri application"
        );
}
