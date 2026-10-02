mod state;
mod randomwalker;

use proto::georuggine::{
    geo_ruggine_service_client::GeoRuggineServiceClient,
    LoginRequest,
    RegisterRequest,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    let mut client =
        GeoRuggineServiceClient::connect("http://127.0.0.1:50051").await?;

    println!("Connesso al server");

    /*
     * REGISTRAZIONE - codice di prova 
     */
    let request = tonic::Request::new(RegisterRequest {
        username: "claudia".to_string(),
        password: "password".to_string(),
    });

    let response = client.register(request).await?;

    let data = response.into_inner();

    //println!("Risposta dal server:");
    println!("\n--- REGISTER ---");
    println!("  success: {}", data.success);
    println!("  message: {}", data.message);
    println!("  user_id: {}", data.user_id);

    /*
     * LOGIN - codice di prova 
     */

    let login_request = tonic::Request::new(LoginRequest {
        username: "claudia".to_string(),
        password: "password".to_string(),
    });

    let login_response = client.login(login_request).await?;

    let login_data = login_response.into_inner();

    println!("\n--- LOGIN ---");
    println!("  success: {}", login_data.success);
    println!("  message: {}", login_data.message);
    println!("  user_id: {}", login_data.user_id);
    println!("  session_token: {}", login_data.session_token);

    Ok(())
    
}