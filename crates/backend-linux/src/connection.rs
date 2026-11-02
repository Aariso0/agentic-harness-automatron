use atspi::connection::{read_session_accessibility, AccessibilityConnection};

pub async fn connect() -> Result<AccessibilityConnection, String> {
    match read_session_accessibility().await {
        Ok(true) => {}
        Ok(false) => {
            return Err("AT-SPI accessibility is disabled for this session.\n\
                 Enable it with, for example:\n\
                   gsettings set org.gnome.desktop.interface toolkit-accessibility true\n\
                 Then restart/relaunch applications whose accessibility support was disabled."
                .to_string());
        }
        Err(err) => {
            return Err(format!(
                "Could not read the desktop accessibility status from the session D-Bus.\n\
                 Make sure a user D-Bus session is running.\n\
                 Original error: {err}"
            ));
        }
    }

    AccessibilityConnection::new().await.map_err(|err| {
        format!(
            "AT-SPI is enabled, but the dedicated accessibility bus could not be reached.\n\
             Make sure at-spi2-core is installed and the AT-SPI bus is running.\n\
             Original error: {err}"
        )
    })
}
