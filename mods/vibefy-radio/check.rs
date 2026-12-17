// Read-only smoke test. Never log the user's metadata or change playback.
#[path = "../src/player.rs"]
mod player;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;

fn main() -> windows::core::Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let sessions = manager.GetSessions()?;
    for index in 0..sessions.Size()? {
        let session = sessions.GetAt(index)?;
        if !player::is_vibefy(&session.SourceAppUserModelId()?.to_string()) {
            continue;
        }
        let props = session.TryGetMediaPropertiesAsync()?.join()?;
        let controls = session.GetPlaybackInfo()?.Controls()?;
        println!("Vibefy session found. Title present = {}, artist present = {}, artwork present = {}, transport = {}",
            !props.Title()?.is_empty(), !props.Artist()?.is_empty(), props.Thumbnail().is_ok(),
            controls.IsPlayEnabled()? || controls.IsPauseEnabled()?);
        return Ok(());
    }
    eprintln!("Start a track in the Vibefy desktop app and try again.");
    std::process::exit(2)
}
