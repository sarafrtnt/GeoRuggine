use argon2::{
    password_hash::{
        phc::PasswordHash,
        PasswordHasher,
        PasswordVerifier,
    },
    Argon2,
};

pub fn hash_password(
    password: &str,
) -> Result<String, argon2::password_hash::Error> {
    let argon2 = Argon2::default();

    let hash = argon2
        .hash_password(password.as_bytes())?
        .to_string();

    Ok(hash)
}

pub fn verify_password(
    password: &str,
    stored_hash: &str,
) -> Result<bool, argon2::password_hash::Error> {
    let parsed_hash = PasswordHash::new(stored_hash)?;

    let argon2 = Argon2::default();

    Ok(
        argon2
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok()
    )
}