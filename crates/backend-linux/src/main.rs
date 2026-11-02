mod connection;
mod tree;

use std::{env, fs, path::PathBuf};

#[tokio::main]
async fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    let mut output: Option<PathBuf> = None;
    let mut application: Option<String> = None;

    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "--output" | "-o" => {
                i += 1;

                let Some(path) = args.get(i) else {
                    eprintln!("--output requires a file path");
                    std::process::exit(2);
                };

                output = Some(PathBuf::from(path));
            }

            "--app" | "-a" => {
                i += 1;

                let Some(name) = args.get(i) else {
                    eprintln!("--app requires an application name");
                    std::process::exit(2);
                };

                application = Some(name.clone());
            }

            "--help" | "-h" => {
                println!(
                    "Usage:\n\
                     \n\
                     atspi-tree [OPTIONS]\n\
                     \n\
                     Options:\n\
                       -a, --app NAME       Dump only matching application(s)\n\
                       -o, --output FILE    Write JSON to FILE instead of stdout\n\
                       -h, --help           Show this help"
                );
                return;
            }

            unknown => {
                eprintln!("Unknown argument: {unknown}");
                eprintln!("Use --help for usage.");
                std::process::exit(2);
            }
        }

        i += 1;
    }

    let connection = match connection::connect().await {
        Ok(connection) => connection,
        Err(message) => {
            eprintln!("ERROR: {message}");
            std::process::exit(1);
        }
    };

    let applications = tree::dump_applications_matching(&connection, application.as_deref()).await;

    match serde_json::to_string_pretty(&applications) {
        Ok(json) => {
            if let Some(path) = output {
                if let Err(err) = fs::write(&path, json) {
                    eprintln!("ERROR: failed to write {}: {err}", path.display());
                    std::process::exit(1);
                }

                eprintln!("Wrote AT-SPI tree to {}", path.display());
            } else {
                println!("{json}");
            }
        }

        Err(err) => {
            eprintln!("ERROR: failed to serialize AT-SPI tree: {err}");
            std::process::exit(1);
        }
    }
}
