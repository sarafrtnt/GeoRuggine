mod commands;
mod network;
mod randomwalker;
mod state;

use commands::auth::{
    login,
    register,
};

use commands::trip::{
    end_trip,
    start_trip,
};

use state::{
    AppState,
    Coordinate,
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
                start_trip,
                end_trip,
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