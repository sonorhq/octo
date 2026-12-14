//! Octo's wire samples for Sonor's client tests. Not a test of Octo: when `OCTO_WIRE_OUT` names
//! a directory, it writes what the builders answer for fixed, made-up inputs, one file per sample,
//! plus an index. Without it the test returns at once.

use std::path::Path;
use std::sync::Arc;

use chrono::{DateTime, TimeZone, Utc};
use octo_core::common::Clock;
use octo_core::lyrics::lyrics_choices::LyricsChoiceCandidate;
use octo_core::lyrics::lyrics_models::LyricsResult;
use octo_core::models::domain::Song;
use octo_core::models::download::AcquisitionEvent;
use octo_core::models::radio::{LastFmRadioStation, LastFmRadioTrack};
use octo_core::settings::SubsonicSettings;
use octo_subsonic::subsonic_response_builder::{
    ChartChoiceRow, ChartsHeader, Fields, RankedRow, SubsonicReply, SubsonicResponseBuilder, TopSongRow,
    TopSongsHeader,
};
use serde_json::{Value, json};

use super::subsonic_response_builder::{SubsonicResponseBuilderExt, new_subsonic_response_builder};
use crate::controllers::subsonic::accounts::octo_base_extensions_reply;
use crate::services::common::acquisition_tracker::{
    AcquisitionSnapshot, AcquisitionState, acquisition_kinds,
};
use crate::services::soulseek::ExternalIdRegistry;
use crate::services::soulseek::stream_choices::StreamVersionKind;
use crate::services::you_tube::stream_versions::{
    Picked, PlayingVersion, PlaysFrom, VersionRow, VersionSource, VersionsAnswer,
};

/// Endpoints this module cannot answer: their replies come from controllers that need a signed-in
/// request or live services.
const MISSING: &[&str] = &[
    "ping",
    "getFamily",
    "getFamilyLogin",
    "findSongs",
    "getFoundSongs",
    "pickFoundSong",
    "getAnimatedArt",
    "getStreamVersionChanges",
];

struct Sample {
    endpoint: &'static str,
    variant: &'static str,
    builder: &'static str,
    reply: SubsonicReply,
}

fn sample(
    endpoint: &'static str,
    variant: &'static str,
    builder: &'static str,
    reply: SubsonicReply,
) -> Sample {
    Sample {
        endpoint,
        variant,
        builder,
        reply,
    }
}

fn builder() -> SubsonicResponseBuilder {
    new_subsonic_response_builder(
        Arc::new(ExternalIdRegistry::in_memory()),
        &SubsonicSettings::default(),
    )
}

/// The clock every sample reads, so the times in the files are fixed.
fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 4, 8, 7, 45).unwrap()
}

fn fixed() -> SubsonicResponseBuilder {
    builder().with_clock(Clock::fixed(at()))
}

fn row(id: &str) -> AcquisitionSnapshot {
    AcquisitionSnapshot {
        id: id.into(),
        key: id.into(),
        started_at: at(),
        updated_at: at(),
        ..Default::default()
    }
}

fn song(id: &str, title: &str) -> Song {
    Song {
        id: id.into(),
        title: title.into(),
        artist: "Aurora Vale".into(),
        album: "Northern Lights".into(),
        duration: Some(215),
        ..Default::default()
    }
}

fn samples() -> Vec<Sample> {
    let b = fixed();
    let mut out = Vec::new();

    // getAcquisitions: a download with nulls, a held album, a finished row with a library id.
    let download = AcquisitionSnapshot {
        artist: Some("Aurora Vale".into()),
        state: AcquisitionState::Downloading,
        progress: Some(0.25),
        bytes_done: Some(10),
        ahead: Some(2),
        ..row("deezer:1")
    };
    out.push(sample(
        "getAcquisitions",
        "download-nulls",
        "create_acquisitions_response",
        b.create_acquisitions_response(&[download]),
    ));
    let album = AcquisitionSnapshot {
        kind: acquisition_kinds::ALBUM.into(),
        artist: Some("Aurora Vale".into()),
        title: Some("Northern Lights".into()),
        album: Some("Northern Lights".into()),
        state: AcquisitionState::Searching,
        requested_by: vec!["ede".into()],
        held_tracks: Some(3),
        keep_anyway: true,
        waits_aside: true,
        removable: true,
        ..row("deezer:album:9")
    };
    out.push(sample(
        "getAcquisitions",
        "album-held",
        "create_acquisitions_response",
        b.create_acquisitions_response(std::slice::from_ref(&album)),
    ));
    let finished = AcquisitionSnapshot {
        kind: acquisition_kinds::DOWNLOAD.into(),
        artist: Some("Aurora Vale".into()),
        title: Some("Polar Night".into()),
        state: AcquisitionState::Done,
        progress: Some(1.0),
        bytes_done: Some(5_000),
        bytes_total: Some(5_000),
        library_id: Some("nd-song-1".into()),
        quality: Some("FLAC".into()),
        peer: Some("peer-a".into()),
        log_lines: 4,
        ..row("deezer:2")
    };
    out.push(sample(
        "getAcquisitions",
        "done-library-id",
        "create_acquisitions_response",
        b.create_acquisitions_response(std::slice::from_ref(&finished)),
    ));
    out.push(sample(
        "getAcquisitions",
        "empty",
        "create_acquisitions_response",
        b.create_acquisitions_response(&[]),
    ));

    // getAcquisition: one row with its log.
    let logged = AcquisitionSnapshot {
        log_lines: 1,
        events: Some(vec![AcquisitionEvent {
            at: at(),
            kind: "queued".into(),
            text: "Queued".into(),
            detail: None,
            candidates: None,
            heard: None,
        }]),
        ..finished
    };
    out.push(sample(
        "getAcquisition",
        "with-log",
        "create_acquisition_response",
        b.create_acquisition_response(&logged),
    ));
    out.push(sample(
        "clearAcquisitions",
        "cleared-3",
        "create_cleared_response",
        b.create_cleared_response(3),
    ));

    // getOpenSubsonicExtensions: Octo's own list, and a Navidrome list merged with Octo's.
    let base_json = octo_base_extensions_reply("json");
    out.push(sample(
        "getOpenSubsonicExtensions",
        "octo-json",
        "merge_open_subsonic_extensions_with",
        b.merge_open_subsonic_extensions_with(
            "json",
            Some(base_json.body.as_slice()),
            Some(base_json.content_type.as_str()),
            true,
            true,
            true,
            true,
            true,
            true,
            false,
            true,
        ),
    ));
    let navidrome = json!({
        "subsonic-response": {
            "status": "ok",
            "version": "1.16.1",
            "type": "navidrome",
            "serverVersion": "0.53.3",
            "openSubsonic": true,
            "openSubsonicExtensions": [
                { "name": "transcodeOffset", "versions": [1] },
                { "name": "formPost", "versions": [1] }
            ]
        }
    })
    .to_string();
    out.push(sample(
        "getOpenSubsonicExtensions",
        "proxy-json",
        "merge_open_subsonic_extensions_with",
        b.merge_open_subsonic_extensions_with(
            "json",
            Some(navidrome.as_bytes()),
            Some("application/json; charset=utf-8"),
            true,
            true,
            true,
            true,
            true,
            true,
            false,
            true,
        ),
    ));

    // Charts and top songs.
    let pinned = vec!["jp".to_string()];
    let countries = vec!["jp".to_string(), "us".to_string()];
    let chart_rows = [
        ChartChoiceRow {
            id: "34".into(),
            name: "Popular right now".into(),
            label: "Top songs".into(),
            kind: "overall",
            playlist: Some("og123".into()),
            on: true,
        },
        ChartChoiceRow {
            id: "20".into(),
            name: "Top Alternative".into(),
            label: "Alternative".into(),
            kind: "genre",
            playlist: None,
            on: false,
        },
    ];
    let charts_header = ChartsHeader {
        country: Some("us"),
        setting: "auto",
        pinned: &pinned,
        server: Some("us"),
        countries: &countries,
        max_pinned: 3,
    };
    out.push(sample(
        "getCharts",
        "two-charts",
        "create_charts_response",
        b.create_charts_response(&charts_header, &chart_rows),
    ));

    let solar = song("ext-solar", "Solar Eclipse");
    let quebec = song("ext-quebec", "Quebec");
    let library = json!({"id": "nd-1", "title": "Solar Eclipse", "artist": "Aurora Vale"});
    let ranked = [
        RankedRow {
            rank: 1,
            song: &solar,
            plays: None,
            listeners: None,
            library: Some(&library),
        },
        RankedRow {
            rank: 2,
            song: &quebec,
            plays: None,
            listeners: None,
            library: None,
        },
    ];
    let chart_header = TopSongsHeader {
        source: "apple",
        chart: Some("new"),
        name: Some("Best New Songs"),
        country: Some("us"),
        ..Default::default()
    };
    out.push(sample(
        "getTopChart",
        "apple-new",
        "create_top_songs_response",
        b.create_top_songs_response(&chart_header, &ranked),
    ));

    let top_rows = [
        TopSongRow::Library(json!({"id": "nd-1", "title": "Quebec", "artist": "Aurora Vale"})),
        TopSongRow::Outside(quebec.clone()),
    ];
    out.push(sample(
        "getTopSongs",
        "standard-json",
        "create_standard_top_songs_response",
        b.create_standard_top_songs_response("json", &top_rows),
    ));

    // A chart playlist and a station, as their entries are written.
    let mut fields = Fields::new();
    fields.insert("id".into(), "og123".into());
    fields.insert("name".into(), "Popular right now".into());
    let chart_entries: Vec<Value> = vec![Value::Object(b.convert_song_to_json(&solar))];
    out.push(sample(
        "getPlaylist",
        "chart",
        "create_chart_playlist_response",
        b.create_chart_playlist_response("json", fields, &chart_entries),
    ));

    let station = LastFmRadioStation {
        id: "or12345678901234567890".into(),
        name: "Your Radio".into(),
        created_utc: at(),
        changed_utc: at(),
        valid_until_utc: at(),
        tracks: vec![LastFmRadioTrack::default()],
        ..Default::default()
    };
    out.push(sample(
        "getStationSongs",
        "json",
        "create_station_songs_response",
        b.create_station_songs_response("json", &station, std::slice::from_ref(&solar)),
    ));

    // Lyrics: the list by song id, the live lookup, the candidates and the choice.
    let lrclib = LyricsResult::new(
        "lrclib",
        Some("[00:00.50]Long dark sky\n[00:01.80]Stars above".into()),
        Some("Long dark sky\nStars above".into()),
        false,
    );
    out.push(sample(
        "getLyricsBySongId",
        "lrclib",
        "create_lyrics_list_response",
        b.create_lyrics_list_response("json", Some(&lrclib), "Aurora Vale", "Polar Night", false),
    ));
    out.push(sample(
        "getLyricsBySongId",
        "none",
        "create_lyrics_list_response",
        b.create_lyrics_list_response("json", None, "Zephyr Echo", "Neon Tide", false),
    ));
    let plain = LyricsResult::new(
        "lyrics.ovh",
        None,
        Some("Glass harbor, glass harbor\nWaves of light".into()),
        false,
    );
    out.push(sample(
        "getLyrics",
        "plain",
        "create_lyrics_response",
        b.create_lyrics_response("json", Some(&plain), "Zephyr Echo", "Glass Harbor"),
    ));
    let candidate = LyricsChoiceCandidate {
        id: "lrclib:9001".into(),
        source: "lrclib".into(),
        title: "Polar Night".into(),
        artist: "Aurora Vale".into(),
        album: Some("Northern Lights".into()),
        duration_seconds: Some(3),
        kind: "line".into(),
        same_song: true,
        preview: vec!["Long dark sky".into(), "Stars above".into()],
    };
    out.push(sample(
        "getLyricsCandidates",
        "one",
        "create_lyrics_candidates_response",
        b.create_lyrics_candidates_response("6TOMTUtoEzhnB8tjXmNY5V", "auto", &[candidate]),
    ));
    out.push(sample(
        "setLyricsChoice",
        "unknown-song",
        "create_lyrics_choice_response",
        b.create_lyrics_choice_response("doesnotexist000000000x", "auto"),
    ));

    // Stream versions: a person's pick with every fact.
    let picked = VersionsAnswer {
        id: "X".into(),
        plays_from: PlaysFrom::Stream,
        playing: Some(PlayingVersion {
            video_id: "v1".into(),
            title: Some("Song".into()),
            channel: Some("Artist - Topic".into()),
            seconds: Some(215),
            kind: Some(StreamVersionKind::Release),
            picked: Picked::Person,
            picked_by: Some("ede".into()),
            mine: false,
            picked_at: Some(Utc.with_ymd_and_hms(2026, 11, 14, 10, 0, 0).unwrap()),
        }),
        heard_video_id: Some("v0".into()),
        busy: false,
        versions: vec![VersionRow {
            video_id: "v2".into(),
            title: "Song (Live)".into(),
            channel: Some("Artist".into()),
            seconds: Some(240),
            kind: StreamVersionKind::Video,
            same: false,
        }],
        missed: vec![VersionSource::YouTubeMusic],
        ids: vec!["X".into(), "Y".into()],
    };
    out.push(sample(
        "getStreamVersions",
        "picked",
        "create_stream_versions_response",
        b.create_stream_versions_response(&picked),
    ));

    // Empty lists of the upgrade and trash answers.
    out.push(sample(
        "getUpgrades",
        "empty",
        "create_upgrades_response",
        b.create_upgrades_response(&[]),
    ));
    out.push(sample(
        "getLibraryTrash",
        "empty",
        "create_library_trash_response",
        b.create_library_trash_response(&[], 30),
    ));

    out
}

#[test]
fn sonor_wire_samples() {
    let Some(out) = std::env::var_os("OCTO_WIRE_OUT") else {
        return;
    };
    let out = Path::new(&out);
    std::fs::create_dir_all(out.join("csharp")).expect("the output directory");

    let mut index = Vec::new();
    for sample in samples() {
        let file = format!("{}--{}.json", sample.endpoint, sample.variant);
        std::fs::write(out.join(&file), sample.reply.text().as_bytes()).expect("a sample");
        index.push(json!({
            "file": file,
            "endpoint": sample.endpoint,
            "variant": sample.variant,
            "builder": sample.builder,
        }));
    }

    let recordings =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/rust-migration/fixtures/wire/csharp");
    for entry in std::fs::read_dir(&recordings).expect("the C# recordings") {
        let path = entry.expect("a recording").path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let name = path.file_name().expect("a file name");
            std::fs::copy(&path, out.join("csharp").join(name)).expect("a recording copy");
        }
    }

    let sha = std::env::var("OCTO_SHA").unwrap_or_else(|_| "unknown".into());
    let index = json!({"octo": sha, "samples": index, "missing": MISSING});
    let text = serde_json::to_string_pretty(&index).expect("the index as JSON");
    std::fs::write(out.join("index.json"), text + "\n").expect("the index");
}
