use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);

    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .file_descriptor_set_path(out_dir.join("proto_descriptor.bin"))
        .compile_protos(
            &[
                "proto/auth.proto",
            ],
            &["proto/"],
        )?;

    Ok(())
}
