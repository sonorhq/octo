//! Octo's wire samples for Sonor's client tests. Not a test of Octo: when `OCTO_WIRE_OUT` names
//! a directory, it writes what the builders answer for fixed, made-up inputs, one file per sample,
//! plus an index. Without it the test returns at once.
//!
//! A sample whose JSON this module writes by hand lists the fields in the index's `handBuilt`.

use std::path::Path;
use std::sync::Arc;

use chrono::{DateTime, TimeZone, Utc};
use octo_core::common::Clock;
use octo_core::library::for_you_lists::NEW_RELEASES_KIND;
use octo_core::lyrics::lyrics_choices::LyricsChoiceCandidate;
use octo_core::lyrics::lyrics_models::LyricsResult;
use octo_core::models::domain::Song;
use octo_core::models::download::AcquisitionEvent;
use octo_core::models::radio::{LastFmRadioStation, LastFmRadioTrack};
use octo_core::settings::subsonic::OutsideMusic;
use octo_core::settings::{GeneratedPlaylistSettings, SubsonicSettings};
use octo_core::soulseek::ServeShape;
use octo_subsonic::subsonic_response_builder::row_writer::{RowKind, json_row};
use octo_subsonic::subsonic_response_builder::{
    ChartChoiceRow, ChartsHeader, RADIO_DISCOVERY_EXTENSION, RankedRow, SubsonicReply,
    SubsonicResponseBuilder, TopSongRow, TopSongsHeader, WANTED_EXTENSION, with_library_extensions,
    with_outside_music_extension, with_playback_report_extension, with_playlist_extensions,
    with_stream_versions_extensions,
};
use serde_json::{Value, json};

use super::subsonic_response_builder::{SubsonicResponseBuilderExt, new_subsonic_response_builder};
use crate::controllers::subsonic::accounts::octo_base_extensions_reply;
use crate::controllers::subsonic::extensions::with_song_fix_extension;
use crate::services::common::acquisition_tracker::{
    AcquisitionSnapshot, AcquisitionState, acquisition_kinds,
};
use crate::services::common::song_finder::{FindSnapshot, FindSource, FindTarget, PickOutcome};
use crate::services::family::audio_gate::without_extension;
use crate::services::library::GeneratedPlaylist;
use crate::services::soulseek::ExternalIdRegistry;
use crate::services::soulseek::stream_choices::StreamVersionKind;
use crate::services::you_tube::stream_versions::{
    Picked, PlayingVersion, PlaysFrom, VersionRow, VersionSource, VersionsAnswer,
};

/// The endpoints with no builder of their own, and where their replies are built instead.
const MISSING: &[(&str, &str)] = &[
    (
        "ping",
        "the controller checks the sign-in, then answers with a private envelope in controllers/subsonic/accounts.rs",
    ),
    (
        "getFamily",
        "the reply is built in controllers/subsonic/family.rs from the family store",
    ),
    (
        "getFamilyLogin",
        "the reply is built by octo_reply in controllers/subsonic/family.rs from the family store",
    ),
    (
        "requestCopy",
        "the reply is built by octo_reply in controllers/subsonic/family.rs after the request is made",
    ),
    (
        "getAnimatedArt",
        "the reply is built in controllers/subsonic/animated_art.rs from the animated art service",
    ),
    (
        "getImports",
        "the reply is built by octo_answer in controllers/subsonic/imports.rs from the import service",
    ),
    (
        "cancelFamilyRequest",
        "the reply is built by octo_reply in controllers/subsonic/family.rs after the request is cancelled",
    ),
    (
        "getFamilyRequests",
        "the reply is built by octo_reply in controllers/subsonic/family.rs from the family request store",
    ),
    (
        "getPlaylist",
        "the only chart playlist reply is the family playlist, whose fields are private to controllers/subsonic/playlists.rs and read app state and Navidrome",
    ),
];

/// The song fields getTopChart's test writes as a JSON literal (the Navidrome row), not Octo's builder.
const CHART_LIBRARY_ROW: &[&str] = &[
    "topSongs.entry[].song.id",
    "topSongs.entry[].song.title",
    "topSongs.entry[].song.artist",
];

/// The song fields getTopSongs's test writes as a JSON literal (the Navidrome row).
const TOP_SONGS_LIBRARY_ROW: &[&str] = &[
    "topSongs.song[].id",
    "topSongs.song[].title",
    "topSongs.song[].artist",
];

/// The envelope of a getPlaylists answer, which this module writes around Octo's rows.
/// The envelope keys this module types by hand, and the row fields the controller overwrites after
/// Octo's builder (mix_row), set here to made-up values. The builder's own coverArt is kept.
const PLAYLISTS_ENVELOPE: &[&str] = &[
    "status",
    "version",
    "type",
    "openSubsonic",
    "playlists.playlist[].songCount",
    "playlists.playlist[].duration",
    "playlists.playlist[].changed",
];

struct Sample {
    endpoint: &'static str,
    variant: &'static str,
    builder: &'static str,
    hand_built: &'static [&'static str],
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
        hand_built: &[],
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

/// getOpenSubsonicExtensions as the controller answers it: the merge, then the same wrappers in
/// the same order. The flags are fixed to the default outside-music mode, a caller who may pick,
/// no transcoding cap, no family and no library manager.
fn open_extensions(upstream: &SubsonicReply, octo: bool) -> SubsonicReply {
    let format = "json";
    let mode = OutsideMusic::StreamAndSave;
    let mut reply = fixed().merge_open_subsonic_extensions_with(
        format,
        Some(upstream.body.as_slice()),
        Some(upstream.content_type.as_str()),
        true,
        true,
        true,
        true,
        true,
        true,
        false,
        true,
    );
    if !mode.shows_outside()
        && let Some(body) = without_extension(&reply.body, true, RADIO_DISCOVERY_EXTENSION)
    {
        reply.body = body;
    }
    reply = with_playlist_extensions(reply, format);
    if mode.shows_outside() {
        reply = with_stream_versions_extensions(reply, format, true);
    }
    reply = with_song_fix_extension(reply, format);
    reply = with_library_extensions(reply, format, octo, false);
    if !mode.saves_outside()
        && let Some(body) = without_extension(&reply.body, true, WANTED_EXTENSION)
    {
        reply.body = body;
    }
    reply = with_playback_report_extension(reply, format);
    with_outside_music_extension(reply, format, mode.extension_version())
}

/// A find look with no copies yet, as findSongs and getFoundSongs answer it.
fn look(state: &str, sources: Vec<FindSource>) -> FindSnapshot {
    FindSnapshot {
        id: "look-1".into(),
        state: state.into(),
        target: FindTarget::new(
            "Aurora Vale",
            "Polar Night",
            Some("Northern Lights"),
            Some(215),
            "ext-polar",
        ),
        sources,
        copies: Vec::new(),
        started_at: at(),
        updated_at: at(),
        error: None,
        take: None,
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
        b.create_acquisitions_response(std::slice::from_ref(&download)),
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
    let octo_base = octo_base_extensions_reply("json");
    out.push(sample(
        "getOpenSubsonicExtensions",
        "octo-json",
        "merge_open_subsonic_extensions_with + the extensions.rs wrappers",
        open_extensions(&octo_base, true),
    ));
    let navidrome = SubsonicReply::json_text(
        json!({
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
        .to_string(),
    );
    out.push(sample(
        "getOpenSubsonicExtensions",
        "proxy-json",
        "merge_open_subsonic_extensions_with + the extensions.rs wrappers",
        open_extensions(&navidrome, false),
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
    out.push(Sample {
        hand_built: CHART_LIBRARY_ROW,
        ..sample(
            "getTopChart",
            "apple-new",
            "create_top_songs_response",
            b.create_top_songs_response(&chart_header, &ranked),
        )
    });

    let top_rows = [
        TopSongRow::Library(json!({"id": "nd-1", "title": "Quebec", "artist": "Aurora Vale"})),
        TopSongRow::Outside(quebec.clone()),
    ];
    out.push(Sample {
        hand_built: TOP_SONGS_LIBRARY_ROW,
        ..sample(
            "getTopSongs",
            "standard-json",
            "create_standard_top_songs_response",
            b.create_standard_top_songs_response("json", &top_rows),
        )
    });

    // A station, as its songs are written.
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
    out.push(sample(
        "getStreamVersionChanges",
        "complete",
        "create_stream_version_changes_response",
        b.create_stream_version_changes_response("e1", 3, true, &[(3, vec!["X".into()])]),
    ));

    // setChartCountry and pinChartCountry answer with the charts; the header is what charts_answer builds.
    let set_country = ChartsHeader {
        country: Some("us"),
        setting: "us",
        pinned: &pinned,
        server: Some("us"),
        countries: &countries,
        max_pinned: 3,
    };
    out.push(sample(
        "setChartCountry",
        "us",
        "create_charts_response",
        b.create_charts_response(&set_country, &chart_rows),
    ));
    let pin = ChartsHeader {
        country: Some("jp"),
        setting: "auto",
        pinned: &pinned,
        server: Some("us"),
        countries: &countries,
        max_pinned: 3,
    };
    out.push(sample(
        "pinChartCountry",
        "jp-pinned",
        "create_charts_response",
        b.create_charts_response(&pin, &chart_rows),
    ));

    // getArtistTopSongs shares getTopChart's builder, with the artist in the header.
    let artist_header = TopSongsHeader {
        artist: Some("Aurora Vale"),
        source: "lastfm",
        ..Default::default()
    };
    let artist_rows = [RankedRow {
        rank: 1,
        song: &solar,
        plays: Some(10),
        listeners: Some(2),
        library: None,
    }];
    out.push(sample(
        "getArtistTopSongs",
        "lastfm",
        "create_top_songs_response",
        b.create_top_songs_response(&artist_header, &artist_rows),
    ));

    // getSimilarSongs2 answers an empty radio without a notice when there is nothing to play.
    out.push(sample(
        "getSimilarSongs2",
        "empty-no-notice",
        "create_empty_radio_response",
        b.create_empty_radio_response("json", "similarSongs2", None),
    ));

    // Find songs: a look still searching, and a finished one with no copy found.
    let deezer = |state: &str, text: Option<&str>| FindSource {
        name: "Deezer".into(),
        state: state.into(),
        text: text.map(str::to_string),
        queries: vec!["Aurora Vale Polar Night".into()],
    };
    out.push(sample(
        "findSongs",
        "searching",
        "create_find_songs_response",
        b.create_find_songs_response(&look("searching", vec![deezer("searching", None)])),
    ));
    out.push(sample(
        "getFoundSongs",
        "done-no-copies",
        "create_find_songs_response",
        b.create_find_songs_response(&look("done", vec![deezer("done", Some("No copy found"))])),
    ));
    out.push(sample(
        "pickFoundSong",
        "queued",
        "create_pick_response",
        b.create_pick_response(&PickOutcome::new("queued", "Queued the copy from Deezer")),
    ));

    // The upgrade and trash answers, empty.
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

    // getPlaylists: Octo's own list rows, a Made for you list with octoList and a genre mix with
    // octoGroup. Only the rows are Octo's; the envelope is written here.
    let settings = GeneratedPlaylistSettings::default();
    let period = |day: u32| Utc.with_ymd_and_hms(2026, 10, day, 0, 0, 0).unwrap();
    let new_releases = GeneratedPlaylist {
        id: "fy-new-releases".into(),
        key: "fy-new-releases".into(),
        kind: NEW_RELEASES_KIND.into(),
        label: "New releases".into(),
        name: "New releases for you".into(),
        owner: "ede".into(),
        pool_size: 12,
        period_start_utc: period(1),
        period_end_utc: period(8),
    };
    let genre_mix = GeneratedPlaylist {
        id: "og-rock".into(),
        key: "og-rock".into(),
        kind: "genre".into(),
        label: "Rock".into(),
        name: "Rock mix".into(),
        owner: "ede".into(),
        pool_size: 10,
        period_start_utc: period(1),
        period_end_utc: period(8),
    };
    let rows: Vec<Value> = [&new_releases, &genre_mix]
        .into_iter()
        .map(|list| {
            // What mix_row adds, then the writer the controller runs every row through.
            let mut fields = b.generated_playlist_fields(list, &settings);
            fields.insert("songCount".into(), list.pool_size.into());
            fields.insert("duration".into(), (list.pool_size * 215).into());
            fields.insert("changed".into(), "2026-10-08T00:00:00.000Z".into());
            Value::Object(json_row(RowKind::Playlist, &fields, ServeShape::Full))
        })
        .collect();
    out.push(Sample {
        hand_built: PLAYLISTS_ENVELOPE,
        ..sample(
            "getPlaylists",
            "octo-lists",
            "generated_playlist_fields + create_json_response",
            b.create_json_response(json!({
                "status": "ok",
                "version": "1.16.1",
                "type": "octo",
                "openSubsonic": true,
                "playlists": {"playlist": rows},
            })),
        )
    });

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
            "handBuilt": sample.hand_built,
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

    let missing: Vec<_> = MISSING
        .iter()
        .map(|(endpoint, reason)| json!({"endpoint": endpoint, "reason": reason}))
        .collect();
    let sha = std::env::var("OCTO_SHA").unwrap_or_else(|_| "unknown".into());
    let git_ref = std::env::var("OCTO_REF").unwrap_or_else(|_| "unknown".into());
    let index = json!({
        "octo": sha,
        "ref": git_ref,
        "handBuiltNote": "paths are per key path, not per element: a mark covers every row at that path",
        "samples": index,
        "missing": missing,
    });
    let text = serde_json::to_string_pretty(&index).expect("the index as JSON");
    std::fs::write(out.join("index.json"), text + "\n").expect("the index");
}
