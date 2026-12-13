use super::{MUSIC_MAX_VOLUME, MusicInfo, PlaybackState};
use anyhow::{Context, Result};
use gtk::{gio, glib, prelude::*};

const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

fn call(
    name: &str,
    interface: &str,
    method: &str,
    args: Option<&glib::Variant>,
) -> Result<glib::Variant> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    let path = if name == "org.freedesktop.DBus" {
        "/org/freedesktop/DBus"
    } else {
        "/org/mpris/MediaPlayer2"
    };
    Ok(bus.call_sync(
        Some(name),
        path,
        interface,
        method,
        args,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1000,
        gio::Cancellable::NONE,
    )?)
}

fn parse(name: &str, properties: &glib::Variant) -> Option<MusicInfo> {
    let props = glib::VariantDict::new(Some(properties));
    let metadata = props.lookup_value("Metadata", Some(glib::VariantTy::VARDICT))?;
    let tags = glib::VariantDict::new(Some(&metadata));
    let title = tags.lookup::<String>("xesam:title").ok()??;
    if title.trim().is_empty() {
        return None;
    }
    let artist = tags
        .lookup::<Vec<String>>("xesam:artist")
        .ok()
        .flatten()
        .unwrap_or_default()
        .join(", ");
    let state = match props
        .lookup::<String>("PlaybackStatus")
        .ok()
        .flatten()
        .as_deref()
    {
        Some("Playing") => PlaybackState::Playing,
        Some("Paused") => PlaybackState::Paused,
        Some("Stopped") => PlaybackState::Stopped,
        _ => PlaybackState::Unknown,
    };
    let volume = props
        .lookup::<f64>("Volume")
        .ok()
        .flatten()
        .filter(|v| v.is_finite())
        .unwrap_or(0.5);
    Some(MusicInfo {
        player: Some(name.to_owned()),
        artist: artist.chars().take(48).collect(),
        title: title.chars().take(80).collect(),
        volume: (volume.clamp(0., 1.) * f64::from(MUSIC_MAX_VOLUME)).round() as u8,
        state,
    })
}

pub(super) fn read(name: &str) -> Result<MusicInfo> {
    let reply = call(name, PROPERTIES, "GetAll", Some(&(PLAYER,).to_variant()))?;
    parse(name, &reply.child_value(0)).context(tr!(
        "No track information from the player.",
        "Oynatıcı parça bilgisi vermedi."
    ))
}

pub(super) fn active() -> Result<MusicInfo> {
    let dbus = "org.freedesktop.DBus";
    let names = call(dbus, dbus, "ListNames", None)?.child_get::<Vec<String>>(0);
    names
        .iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .filter_map(|name| read(name).ok())
        .max_by_key(|track| track.state as u8)
        .context(tr!(
            "Start playback in an MPRIS-compatible player.",
            "MPRIS destekli bir oynatıcıda müziği başlat."
        ))
}

pub(super) fn control(
    current: &mut MusicInfo,
    button: Option<u8>,
    volume: Option<u8>,
) -> Result<()> {
    let Some(name) = current.player.as_deref() else {
        return Ok(());
    };
    let method = match button {
        Some(1) => Some("Play"),
        Some(2) => Some("Pause"),
        Some(3) => Some("Previous"),
        Some(4) => Some("Next"),
        _ => None,
    };
    if let Some(method) = method {
        call(name, PLAYER, method, None)?;
    }
    let level = volume.or_else(|| match button {
        Some(5) => Some(current.volume.saturating_add(1).min(MUSIC_MAX_VOLUME)),
        Some(6) => Some(current.volume.saturating_sub(1)),
        _ => None,
    });
    if let Some(level) = level {
        let value = f64::from(level) / f64::from(MUSIC_MAX_VOLUME);
        call(
            name,
            PROPERTIES,
            "Set",
            Some(&(PLAYER, "Volume", value.to_variant()).to_variant()),
        )?;
        current.volume = level;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_mpris_tags_and_caps_volume() {
        let tags = glib::VariantDict::new(None);
        tags.insert("xesam:title", "Deneme");
        tags.insert("xesam:artist", vec!["A", "B"]);
        let props = glib::VariantDict::new(None);
        props.insert_value("Metadata", &tags.end());
        props.insert("Volume", 1.5);
        props.insert("PlaybackStatus", "Playing");
        let info = parse("test", &props.end()).unwrap();
        assert_eq!(info.artist, "A, B");
        assert_eq!(info.title, "Deneme");
        assert_eq!(info.volume, MUSIC_MAX_VOLUME);
        assert!(info.state == PlaybackState::Playing);
        assert!(parse("test", &glib::VariantDict::new(None).end()).is_none());
    }
}
