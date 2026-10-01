fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc_path = protoc_bin_vendored::protoc_bin_path()?;

    let mut config = tonic_prost_build::Config::new();

    config.protoc_executable(protoc_path);

    tonic_prost_build::configure()
        .compile_with_config(
            config,
            &["proto/georuggine.proto"],
            &["proto"],
        )?;

    Ok(())
}