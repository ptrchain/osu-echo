use crate::types::beatmap::Beatmap;
use crate::types::config::Config;
use crate::types::medal::UserMedalRecord;
pub use crate::types::profile::default_section_order;
use crate::types::score::Score;
pub use crate::types::ProfileDetails;
use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};

pub fn init_db(conn: &Connection) -> SqlResult<()> {
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA busy_timeout = 5000;
        PRAGMA synchronous = NORMAL;

        CREATE TABLE IF NOT EXISTS config (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS profiles (
            name TEXT PRIMARY KEY,
            pp REAL NOT NULL DEFAULT 0,
            acc REAL NOT NULL DEFAULT 0,
            playcount INTEGER NOT NULL DEFAULT 0,
            country INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS scores (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            player_name TEXT NOT NULL,
            mode INTEGER NOT NULL DEFAULT 0,
            md5 TEXT NOT NULL,
            n300 INTEGER NOT NULL DEFAULT 0,
            n100 INTEGER NOT NULL DEFAULT 0,
            n50 INTEGER NOT NULL DEFAULT 0,
            ngeki INTEGER NOT NULL DEFAULT 0,
            nkatu INTEGER NOT NULL DEFAULT 0,
            nmiss INTEGER NOT NULL DEFAULT 0,
            score INTEGER NOT NULL DEFAULT 0,
            max_combo INTEGER NOT NULL DEFAULT 0,
            perfect INTEGER NOT NULL DEFAULT 0,
            mods INTEGER NOT NULL DEFAULT 0,
            time INTEGER NOT NULL DEFAULT 0,
            acc REAL,
            pp REAL,
            replay_md5 TEXT,
            replay_frames TEXT,
            mods_str TEXT,
            bmap_status TEXT NOT NULL DEFAULT 'ranked',
            submission_checksum TEXT,
            submission_identity TEXT,
            FOREIGN KEY (player_name) REFERENCES profiles(name)
        );

        CREATE INDEX IF NOT EXISTS idx_scores_player ON scores(player_name);
        CREATE INDEX IF NOT EXISTS idx_scores_player_mode ON scores(player_name, mode);
        CREATE INDEX IF NOT EXISTS idx_scores_md5 ON scores(md5);
        CREATE INDEX IF NOT EXISTS idx_scores_status ON scores(bmap_status);
        CREATE INDEX IF NOT EXISTS idx_scores_replay_md5 ON scores(replay_md5);

        CREATE TABLE IF NOT EXISTS beatmaps (
            file_md5 TEXT PRIMARY KEY,
            beatmap_id INTEGER NOT NULL,
            beatmapset_id INTEGER NOT NULL,
            approved INTEGER NOT NULL DEFAULT 0,
            total_length INTEGER NOT NULL DEFAULT 0,
            hit_length INTEGER NOT NULL DEFAULT 0,
            version TEXT NOT NULL DEFAULT '',
            diff_size REAL NOT NULL DEFAULT 0,
            diff_overall REAL NOT NULL DEFAULT 0,
            diff_approach REAL NOT NULL DEFAULT 0,
            diff_drain REAL NOT NULL DEFAULT 0,
            mode INTEGER NOT NULL DEFAULT 0,
            count_normal INTEGER NOT NULL DEFAULT 0,
            count_slider INTEGER NOT NULL DEFAULT 0,
            count_spinner INTEGER NOT NULL DEFAULT 0,
            submit_date TEXT NOT NULL DEFAULT '',
            approved_date TEXT,
            last_update TEXT NOT NULL DEFAULT '',
            artist TEXT NOT NULL DEFAULT '',
            artist_unicode TEXT,
            title TEXT NOT NULL DEFAULT '',
            title_unicode TEXT,
            creator TEXT NOT NULL DEFAULT '',
            creator_id INTEGER NOT NULL DEFAULT 0,
            bpm REAL NOT NULL DEFAULT 0,
            source TEXT NOT NULL DEFAULT '',
            tags TEXT NOT NULL DEFAULT '',
            genre_id INTEGER NOT NULL DEFAULT 0,
            language_id INTEGER NOT NULL DEFAULT 0,
            favourite_count INTEGER NOT NULL DEFAULT 0,
            rating REAL NOT NULL DEFAULT 0,
            storyboard INTEGER NOT NULL DEFAULT 0,
            video INTEGER NOT NULL DEFAULT 0,
            download_unavailable INTEGER NOT NULL DEFAULT 0,
            audio_unavailable INTEGER NOT NULL DEFAULT 0,
            playcount INTEGER NOT NULL DEFAULT 0,
            passcount INTEGER NOT NULL DEFAULT 0,
            max_combo INTEGER NOT NULL DEFAULT 0,
            diff_aim REAL NOT NULL DEFAULT 0,
            diff_speed REAL NOT NULL DEFAULT 0,
            difficultyrating REAL NOT NULL DEFAULT 0,
            file_content TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_beatmaps_id ON beatmaps(beatmap_id);

        CREATE TABLE IF NOT EXISTS avatars (
            player_name TEXT PRIMARY KEY,
            avatar_url TEXT
        );

        CREATE TABLE IF NOT EXISTS friends (
            player_name TEXT NOT NULL,
            friend_id INTEGER NOT NULL,
            friend_name TEXT NOT NULL DEFAULT '',
            rank INTEGER NOT NULL DEFAULT 1,
            pp INTEGER NOT NULL DEFAULT 0,
            acc REAL NOT NULL DEFAULT 0.0,
            country INTEGER NOT NULL DEFAULT 0,
            ranked_score INTEGER NOT NULL DEFAULT 0,
            total_score INTEGER NOT NULL DEFAULT 0,
            playcount INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (player_name, friend_id)
        );

        CREATE INDEX IF NOT EXISTS idx_friends_player ON friends(player_name);

        CREATE TABLE IF NOT EXISTS profile_details (
            player_name TEXT PRIMARY KEY,
            about TEXT NOT NULL DEFAULT '',
            location TEXT NOT NULL DEFAULT '',
            interests TEXT NOT NULL DEFAULT '',
            occupation TEXT NOT NULL DEFAULT '',
            twitter TEXT NOT NULL DEFAULT '',
            discord TEXT NOT NULL DEFAULT '',
            website TEXT NOT NULL DEFAULT '',
            devices TEXT NOT NULL DEFAULT '[]',
            section_order TEXT NOT NULL DEFAULT '[\"me\",\"top-ranks\",\"historical\",\"beatmaps\",\"medals\",\"recent-activity\"]',
            country TEXT NOT NULL DEFAULT '',
            playmode TEXT NOT NULL DEFAULT 'osu',
            pinned_scores TEXT NOT NULL DEFAULT '[]',
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        );

        CREATE TABLE IF NOT EXISTS rank_history (
            player_name TEXT NOT NULL,
            mode INTEGER NOT NULL DEFAULT 0,
            date TEXT NOT NULL,
            rank INTEGER NOT NULL,
            PRIMARY KEY (player_name, mode, date),
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_rank_history_player ON rank_history(player_name, mode);

        CREATE TABLE IF NOT EXISTS user_medals (
            player_name TEXT NOT NULL,
            medal_id INTEGER NOT NULL,
            achieved_at INTEGER NOT NULL,
            PRIMARY KEY (player_name, medal_id),
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_user_medals_player ON user_medals(player_name);

        CREATE TABLE IF NOT EXISTS mp_bot_presets (
            name TEXT PRIMARY KEY,
            source_type TEXT NOT NULL DEFAULT 'procedural',
            target_sr REAL NOT NULL DEFAULT 5.3,
            acc_mean REAL NOT NULL DEFAULT 97.5,
            consistency REAL NOT NULL DEFAULT 0.72,
            choke REAL NOT NULL DEFAULT 0.25,
            preferred_mods INTEGER NOT NULL DEFAULT 0,
            can_fail INTEGER NOT NULL DEFAULT 1,
            mimic_userid INTEGER,
            country INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS mp_match_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            played_at INTEGER NOT NULL,
            beatmap_md5 TEXT NOT NULL,
            beatmap_name TEXT NOT NULL,
            win_condition INTEGER NOT NULL,
            player_score INTEGER NOT NULL,
            winner_name TEXT NOT NULL,
            results_json TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_mp_match_history_played_at ON mp_match_history(played_at DESC);
    ",
    )?;

    // Migrations for existing DB files
    let _ = conn.execute("ALTER TABLE scores ADD COLUMN submission_checksum TEXT", []);
    let _ = conn.execute("ALTER TABLE scores ADD COLUMN submission_identity TEXT", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_scores_checksum ON scores(submission_checksum)", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_scores_identity ON scores(submission_identity)", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_scores_player_mode ON scores(player_name, mode)", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN rank INTEGER NOT NULL DEFAULT 1", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN pp INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN acc REAL NOT NULL DEFAULT 0.0", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN country INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN ranked_score INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN total_score INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE friends ADD COLUMN playcount INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE profiles ADD COLUMN country INTEGER NOT NULL DEFAULT 0", []);

    let _ = conn.execute(
        "CREATE TABLE IF NOT EXISTS profile_details (
            player_name TEXT PRIMARY KEY,
            about TEXT NOT NULL DEFAULT '',
            location TEXT NOT NULL DEFAULT '',
            interests TEXT NOT NULL DEFAULT '',
            occupation TEXT NOT NULL DEFAULT '',
            twitter TEXT NOT NULL DEFAULT '',
            discord TEXT NOT NULL DEFAULT '',
            website TEXT NOT NULL DEFAULT '',
            devices TEXT NOT NULL DEFAULT '[]',
            section_order TEXT NOT NULL DEFAULT '[\"me\",\"top-ranks\",\"historical\",\"beatmaps\",\"medals\",\"recent-activity\"]',
            country TEXT NOT NULL DEFAULT '',
            playmode TEXT NOT NULL DEFAULT 'osu',
            pinned_scores TEXT NOT NULL DEFAULT '[]',
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        )",
        [],
    );
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN country TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN playmode TEXT NOT NULL DEFAULT 'osu'", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN pinned_scores TEXT NOT NULL DEFAULT '[]'", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN interests TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN occupation TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN twitter TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN discord TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE profile_details ADD COLUMN website TEXT NOT NULL DEFAULT ''", []);

    let _ = conn.execute(
        "CREATE TABLE IF NOT EXISTS rank_history (
            player_name TEXT NOT NULL,
            mode INTEGER NOT NULL DEFAULT 0,
            date TEXT NOT NULL,
            rank INTEGER NOT NULL,
            PRIMARY KEY (player_name, mode, date),
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        )",
        [],
    );
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_rank_history_player ON rank_history(player_name, mode)", []);

    let _ = conn.execute(
        "CREATE TABLE IF NOT EXISTS user_medals (
            player_name TEXT NOT NULL,
            medal_id INTEGER NOT NULL,
            achieved_at INTEGER NOT NULL,
            PRIMARY KEY (player_name, medal_id),
            FOREIGN KEY (player_name) REFERENCES profiles(name) ON DELETE CASCADE ON UPDATE CASCADE
        )",
        [],
    );
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_user_medals_player ON user_medals(player_name)", []);

    let _ = conn.execute("DELETE FROM friends WHERE friend_id <= 2 OR friend_id = 2070907", []);
    let _ = conn.execute("DELETE FROM profiles WHERE name = 'Friend 2'", []);
    let _ = conn.execute("DELETE FROM avatars WHERE player_name = 'Friend 2'", []);

    // Clean up legacy corrupted practice/custom/lower diff records that inherited top diff IDs in pre-1.0.5 DBs
    let _ = conn.execute(
        "UPDATE beatmaps SET beatmap_id = 0, approved = 0 WHERE beatmap_id > 0 AND (
            LOWER(version) LIKE '%practice%' OR
            LOWER(version) LIKE '%prac%' OR
            LOWER(version) LIKE '%edit%' OR
            LOWER(version) LIKE '%nerf%' OR
            LOWER(version) LIKE '%buff%' OR
            LOWER(version) LIKE '%rate%' OR
            LOWER(version) LIKE '%cut%'
        )",
        [],
    );

    // Structural self-healing: if multiple diffs have the same beatmap_id > 0, demote all but the highest ranked/primary entry
    let _ = conn.execute(
        "UPDATE beatmaps SET beatmap_id = 0, approved = 0
         WHERE beatmap_id > 0
           AND file_md5 NOT IN (
               SELECT file_md5 FROM (
                   SELECT file_md5, ROW_NUMBER() OVER (
                       PARTITION BY beatmap_id
                       ORDER BY approved DESC, difficultyrating DESC, rowid ASC
                   ) as rn
                   FROM beatmaps
                   WHERE beatmap_id > 0
               ) WHERE rn = 1
           )",
        [],
    );

    Ok(())
}

pub fn save_config(conn: &Connection, config: &Config) -> SqlResult<()> {
    let json = serde_json::to_string(config).unwrap_or_default();
    conn.execute("INSERT OR REPLACE INTO config (key, value) VALUES ('main', ?1)", params![json])?;
    Ok(())
}

pub fn load_config(conn: &Connection) -> SqlResult<Option<Config>> {
    let mut stmt = conn.prepare("SELECT value FROM config WHERE key = 'main'")?;
    let result = stmt.query_row([], |row| {
        let json: String = row.get(0)?;
        Ok(json)
    });

    match result {
        Ok(json) => Ok(serde_json::from_str(&json).ok()),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn ensure_profile(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("INSERT OR IGNORE INTO profiles (name, pp, acc, playcount, country) VALUES (?1, 0, 0, 0, 0)", params![name])?;
    Ok(())
}

pub fn get_profile_country(conn: &Connection, name: &str) -> SqlResult<u8> {
    let mut stmt = conn.prepare("SELECT country FROM profiles WHERE name = ?1")?;
    let country: i32 = stmt.query_row(params![name], |row| row.get(0)).unwrap_or(0);
    Ok(country as u8)
}

pub fn save_profile_country(conn: &Connection, name: &str, country: u8) -> SqlResult<()> {
    conn.execute("UPDATE profiles SET country = ?1 WHERE name = ?2", params![country as i32, name])?;
    Ok(())
}

pub fn get_playcount(conn: &Connection, name: &str) -> SqlResult<i32> {
    let mut stmt = conn.prepare("SELECT playcount FROM profiles WHERE name = ?1")?;
    stmt.query_row(params![name], |row| row.get(0)).or(Ok(0))
}

pub fn increment_playcount(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("UPDATE profiles SET playcount = playcount + 1 WHERE name = ?1", params![name])?;
    Ok(())
}

pub fn decrement_playcount(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("UPDATE profiles SET playcount = CASE WHEN playcount > 0 THEN playcount - 1 ELSE 0 END WHERE name = ?1", params![name])?;
    Ok(())
}

pub fn update_profile_stats(conn: &Connection, name: &str, pp: f64, acc: f64) -> SqlResult<()> {
    conn.execute("UPDATE profiles SET pp = ?1, acc = ?2 WHERE name = ?3", params![pp, acc, name])?;
    Ok(())
}

pub fn update_score_pp_and_acc(conn: &Connection, score_id: i64, pp: f64, acc: f64) -> SqlResult<()> {
    conn.execute("UPDATE scores SET pp = ?1, acc = ?2 WHERE id = ?3", params![pp, acc, score_id])?;
    Ok(())
}

pub fn profile_exists(conn: &Connection, name: &str) -> SqlResult<bool> {
    let mut stmt = conn.prepare("SELECT COUNT(*) FROM profiles WHERE name = ?1")?;
    let count: i32 = stmt.query_row(params![name], |row| row.get(0))?;
    Ok(count > 0)
}

pub fn list_profiles(conn: &Connection) -> SqlResult<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM profiles ORDER BY name ASC")?;
    let rows = stmt.query_map([], |row| row.get(0))?;
    let mut names = Vec::new();
    for r in rows {
        names.push(r?);
    }
    Ok(names)
}

pub fn get_default_profile(conn: &Connection) -> SqlResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT name FROM profiles ORDER BY playcount DESC, rowid ASC LIMIT 1")?;
    let result = stmt.query_row([], |row| row.get(0));
    match result {
        Ok(name) => Ok(Some(name)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn wipe_profile(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("DELETE FROM scores WHERE player_name = ?1", params![name])?;
    conn.execute("DELETE FROM rank_history WHERE player_name = ?1", params![name])?;
    conn.execute("UPDATE profiles SET pp = 0, acc = 0, playcount = 0 WHERE name = ?1", params![name])?;
    Ok(())
}

pub fn get_profile_details(conn: &Connection, player_name: &str) -> SqlResult<ProfileDetails> {
    let stmt_res = conn.prepare(
        "SELECT about, location, devices, section_order, country, playmode, pinned_scores, interests, occupation, twitter, discord, website FROM profile_details WHERE player_name = ?1",
    );
    let result = match stmt_res {
        Ok(mut stmt) => stmt.query_row(params![player_name], |row| {
            let about: String = row.get(0)?;
            let location: String = row.get(1)?;
            let devices_json: String = row.get(2)?;
            let section_order_json: String = row.get(3)?;
            let country: String = row.get(4)?;
            let playmode: String = row.get(5).unwrap_or_else(|_| "osu".to_string());
            let pinned_scores_json: String = row.get(6).unwrap_or_else(|_| "[]".to_string());
            let interests: String = row.get(7).unwrap_or_default();
            let occupation: String = row.get(8).unwrap_or_default();
            let twitter: String = row.get(9).unwrap_or_default();
            let discord: String = row.get(10).unwrap_or_default();
            let website: String = row.get(11).unwrap_or_default();
            Ok((about, location, devices_json, section_order_json, country, playmode, pinned_scores_json, interests, occupation, twitter, discord, website))
        }),
        Err(_) => {
            let mut fallback_stmt =
                conn.prepare("SELECT about, location, devices, section_order, country, playmode, pinned_scores FROM profile_details WHERE player_name = ?1")?;
            fallback_stmt.query_row(params![player_name], |row| {
                let about: String = row.get(0)?;
                let location: String = row.get(1)?;
                let devices_json: String = row.get(2)?;
                let section_order_json: String = row.get(3)?;
                let country: String = row.get(4)?;
                let playmode: String = row.get(5).unwrap_or_else(|_| "osu".to_string());
                let pinned_scores_json: String = row.get(6).unwrap_or_else(|_| "[]".to_string());
                Ok((
                    about,
                    location,
                    devices_json,
                    section_order_json,
                    country,
                    playmode,
                    pinned_scores_json,
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ))
            })
        }
    };

    match result {
        Ok((about, location, devices_json, section_order_json, country, playmode, pinned_scores_json, interests, occupation, twitter, discord, website)) => {
            let devices: Vec<String> = serde_json::from_str(&devices_json).unwrap_or_default();
            let section_order: Vec<String> = serde_json::from_str(&section_order_json).unwrap_or_else(|_| default_section_order());
            let pinned_scores: Vec<String> = serde_json::from_str(&pinned_scores_json).unwrap_or_default();

            let country = if country.is_empty() {
                if let Ok(c_byte) = get_profile_country(conn, player_name) {
                    if c_byte > 0 {
                        crate::utils::country_byte_to_code(c_byte).to_string()
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            } else {
                country
            };

            let playmode = if playmode.is_empty() { "osu".to_string() } else { playmode };

            Ok(ProfileDetails { about, location, interests, occupation, twitter, discord, website, devices, section_order, country, playmode, pinned_scores })
        }
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            let country = if let Ok(c_byte) = get_profile_country(conn, player_name) {
                if c_byte > 0 {
                    crate::utils::country_byte_to_code(c_byte).to_string()
                } else {
                    String::new()
                }
            } else {
                String::new()
            };

            let details = ProfileDetails { country, ..Default::default() };
            Ok(details)
        }
        Err(e) => Err(e),
    }
}

pub fn save_profile_details(conn: &Connection, player_name: &str, details: &ProfileDetails) -> SqlResult<()> {
    ensure_profile(conn, player_name)?;

    let devices_json = serde_json::to_string(&details.devices).unwrap_or_else(|_| "[]".to_string());
    let section_order_json = serde_json::to_string(&details.section_order).unwrap_or_else(|_| serde_json::to_string(&default_section_order()).unwrap());
    let pinned_scores_json = serde_json::to_string(&details.pinned_scores).unwrap_or_else(|_| "[]".to_string());

    conn.execute(
        "INSERT INTO profile_details (player_name, about, location, devices, section_order, country, playmode, pinned_scores, interests, occupation, twitter, discord, website)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(player_name) DO UPDATE SET
            about = excluded.about,
            location = excluded.location,
            devices = excluded.devices,
            section_order = excluded.section_order,
            country = excluded.country,
            playmode = excluded.playmode,
            pinned_scores = excluded.pinned_scores,
            interests = excluded.interests,
            occupation = excluded.occupation,
            twitter = excluded.twitter,
            discord = excluded.discord,
            website = excluded.website",
        params![
            player_name,
            details.about,
            details.location,
            devices_json,
            section_order_json,
            details.country,
            details.playmode,
            pinned_scores_json,
            details.interests,
            details.occupation,
            details.twitter,
            details.discord,
            details.website,
        ],
    )?;

    if !details.country.is_empty() {
        let country_byte = crate::utils::country_code_to_byte(&details.country);
        let _ = save_profile_country(conn, player_name, country_byte);
    }

    Ok(())
}

pub fn record_rank_snapshot(conn: &Connection, player_name: &str, mode: i32, rank: i32) -> SqlResult<()> {
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    record_rank_snapshot_with_date(conn, player_name, mode, &today, rank)
}

pub fn record_rank_snapshot_with_date(conn: &Connection, player_name: &str, mode: i32, date: &str, rank: i32) -> SqlResult<()> {
    ensure_profile(conn, player_name)?;
    conn.execute(
        "INSERT INTO rank_history (player_name, mode, date, rank)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(player_name, mode, date) DO UPDATE SET
            rank = excluded.rank",
        params![player_name, mode, date, rank],
    )?;
    Ok(())
}

pub fn get_rank_history(conn: &Connection, player_name: &str, mode: i32, limit: usize) -> SqlResult<Vec<(String, i32)>> {
    let mut stmt = conn.prepare(
        "SELECT date, rank FROM rank_history
         WHERE player_name = ?1 AND mode = ?2
         ORDER BY date DESC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![player_name, mode, limit as i64], |row| {
        let date: String = row.get(0)?;
        let rank: i32 = row.get(1)?;
        Ok((date, rank))
    })?;

    let mut history = Vec::new();
    for r in rows {
        history.push(r?);
    }
    history.reverse();
    Ok(history)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct RankHighest {
    pub rank: i32,
    pub updated_at: String,
}

pub fn get_highest_rank(conn: &Connection, player_name: &str, mode: i32) -> SqlResult<Option<RankHighest>> {
    let mut stmt = conn.prepare(
        "SELECT date, rank FROM rank_history
         WHERE player_name = ?1 AND mode = ?2
         ORDER BY rank ASC, date ASC
         LIMIT 1",
    )?;
    let mut rows = stmt.query_map(params![player_name, mode], |row| {
        let date: String = row.get(0)?;
        let rank: i32 = row.get(1)?;
        Ok(RankHighest { rank, updated_at: date })
    })?;

    if let Some(first) = rows.next() {
        Ok(Some(first?))
    } else {
        Ok(None)
    }
}

pub fn rename_profile(conn: &Connection, old_name: &str, new_name: &str) -> SqlResult<()> {
    if old_name == new_name {
        return Ok(());
    }

    if !profile_exists(conn, old_name)? {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }

    if profile_exists(conn, new_name)? {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
            Some(format!("Profile '{}' already exists", new_name)),
        ));
    }

    conn.execute_batch("BEGIN IMMEDIATE; PRAGMA defer_foreign_keys = ON;")?;
    let res: SqlResult<()> = (|| {
        conn.execute("UPDATE profiles SET name = ?1 WHERE name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE scores SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE avatars SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE friends SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE friends SET friend_name = ?1 WHERE friend_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE profile_details SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE rank_history SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        conn.execute("UPDATE user_medals SET player_name = ?1 WHERE player_name = ?2", params![new_name, old_name])?;
        Ok(())
    })();

    match res {
        Ok(()) => {
            conn.execute_batch("COMMIT;")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(e)
        }
    }
}

pub fn delete_score_by_id(conn: &Connection, player_name: &str, score_id: i64) -> SqlResult<bool> {
    let now = chrono::Utc::now().timestamp();
    let _ = conn.execute(
        "CREATE TABLE IF NOT EXISTS deleted_scores (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            original_id INTEGER,
            player_name TEXT,
            mode INTEGER,
            md5 TEXT,
            score INTEGER,
            pp REAL,
            acc REAL,
            deleted_at INTEGER
        )",
        [],
    );
    let _ = conn.execute(
        "INSERT INTO deleted_scores (original_id, player_name, mode, md5, score, pp, acc, deleted_at)
         SELECT id, player_name, mode, md5, score, pp, acc, ?1
         FROM scores WHERE id = ?2 AND player_name = ?3",
        params![now, score_id, player_name],
    );

    let rows = conn.execute("DELETE FROM scores WHERE id = ?1 AND player_name = ?2", params![score_id, player_name])?;
    Ok(rows > 0)
}

pub fn delete_scores_on_map(conn: &Connection, player_name: &str, md5: &str) -> SqlResult<usize> {
    conn.execute("DELETE FROM scores WHERE player_name = ?1 AND md5 = ?2", params![player_name, md5])
}

pub fn delete_all_scores_on_map(conn: &Connection, md5: &str) -> SqlResult<usize> {
    conn.execute("DELETE FROM scores WHERE md5 = ?1", params![md5])
}

pub fn delete_scores_on_set(conn: &Connection, player_name: &str, set_id: i64) -> SqlResult<usize> {
    conn.execute("DELETE FROM scores WHERE player_name = ?1 AND md5 IN (SELECT file_md5 FROM beatmaps WHERE beatmapset_id = ?2)", params![player_name, set_id])
}

pub fn delete_all_scores_on_set(conn: &Connection, set_id: i64) -> SqlResult<usize> {
    conn.execute("DELETE FROM scores WHERE md5 IN (SELECT file_md5 FROM beatmaps WHERE beatmapset_id = ?1)", params![set_id])
}

pub fn insert_score(conn: &Connection, score: &Score, bmap_status: &str) -> SqlResult<i64> {
    conn.execute(
        "INSERT INTO scores (
            player_name, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
            score, max_combo, perfect, mods, time, acc, pp,
            replay_md5, replay_frames, mods_str, bmap_status,
            submission_checksum, submission_identity
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
        params![
            score.name,
            score.mode,
            score.md5,
            score.n300,
            score.n100,
            score.n50,
            score.ngeki,
            score.nkatu,
            score.nmiss,
            score.score,
            score.max_combo,
            score.perfect as i32,
            score.mods,
            score.time,
            score.acc,
            score.pp,
            score.replay_md5,
            score.replay_frames,
            score.mods_str,
            bmap_status,
            score.submission_checksum,
            score.submission_identity,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn replay_md5_exists(conn: &Connection, replay_md5: &str) -> SqlResult<bool> {
    let mut stmt = conn.prepare("SELECT COUNT(*) FROM scores WHERE replay_md5 = ?1")?;
    let count: i32 = stmt.query_row(params![replay_md5], |row| row.get(0))?;
    Ok(count > 0)
}

pub fn check_duplicate_score(conn: &Connection, checksum: Option<&str>, replay_md5: Option<&str>, identity: Option<&str>) -> SqlResult<Option<i64>> {
    if let Some(c) = checksum {
        if !c.is_empty() {
            let mut stmt = conn.prepare("SELECT id FROM scores WHERE submission_checksum = ?1 LIMIT 1")?;
            if let Ok(id) = stmt.query_row(params![c], |r| r.get(0)) {
                return Ok(Some(id));
            }
        }
    }
    if let Some(r) = replay_md5 {
        if !r.is_empty() {
            let mut stmt = conn.prepare("SELECT id FROM scores WHERE replay_md5 = ?1 LIMIT 1")?;
            if let Ok(id) = stmt.query_row(params![r], |r| r.get(0)) {
                return Ok(Some(id));
            }
        }
    }
    if let Some(i) = identity {
        if !i.is_empty() {
            let mut stmt = conn.prepare("SELECT id FROM scores WHERE submission_identity = ?1 LIMIT 1")?;
            if let Ok(id) = stmt.query_row(params![i], |r| r.get(0)) {
                return Ok(Some(id));
            }
        }
    }
    Ok(None)
}

pub fn update_beatmap_file_content(conn: &Connection, md5: &str, content: &str) -> SqlResult<()> {
    conn.execute("UPDATE beatmaps SET file_content = ?1 WHERE file_md5 = ?2", params![content, md5])?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    Skip,
    ReplaceIfBetter,
    OverwriteAll,
}

pub struct ImportScoreRecord<'a> {
    pub score: &'a Score,
    pub bmap_status: &'a str,
    pub beatmap: Option<&'a Beatmap>,
}

pub fn ensure_beatmap_registered(conn: &Connection, bmap: &Beatmap) -> SqlResult<()> {
    let existing = get_beatmap_by_md5(conn, &bmap.file_md5)?;
    match existing {
        None => {
            insert_beatmap(conn, bmap)?;
        }
        Some(curr) => {
            let needs_metadata_update = curr.title.is_empty() && !bmap.title.is_empty();
            let needs_content_update =
                curr.file_content.as_deref().unwrap_or("").is_empty() && bmap.file_content.as_ref().map(|c| !c.is_empty()).unwrap_or(false);

            if needs_metadata_update {
                insert_beatmap(conn, bmap)?;
            } else if needs_content_update {
                if let Some(ref content) = bmap.file_content {
                    update_beatmap_file_content(conn, &bmap.file_md5, content)?;
                }
            }
        }
    }
    Ok(())
}

pub fn score_exists_by_identity(conn: &Connection, player_name: &str, identity: &str) -> SqlResult<bool> {
    let mut stmt = conn.prepare("SELECT COUNT(*) FROM scores WHERE player_name = ?1 AND submission_identity = ?2")?;
    let count: i32 = stmt.query_row(params![player_name, identity], |row| row.get(0))?;
    Ok(count > 0)
}

pub fn import_scores_batch(conn: &Connection, records: &[ImportScoreRecord], policy: ConflictPolicy) -> SqlResult<(usize, usize)> {
    if records.is_empty() {
        return Ok((0, 0));
    }

    conn.execute_batch("BEGIN IMMEDIATE;")?;

    let res: SqlResult<(usize, usize)> = (|| {
        let mut inserted = 0;
        let mut skipped = 0;

        for record in records {
            let sc = record.score;
            ensure_profile(conn, &sc.name)?;

            if let Some(bmap) = record.beatmap {
                ensure_beatmap_registered(conn, bmap)?;
            }

            let mut should_insert = true;

            match policy {
                ConflictPolicy::Skip => {
                    if let Some(ref identity) = sc.submission_identity {
                        if !identity.is_empty() && score_exists_by_identity(conn, &sc.name, identity)? {
                            should_insert = false;
                        }
                    } else if let Some(ref r_md5) = sc.replay_md5 {
                        if !r_md5.is_empty() && replay_md5_exists(conn, r_md5)? {
                            should_insert = false;
                        }
                    }
                }
                ConflictPolicy::ReplaceIfBetter => {
                    // Check if identical submission identity exists
                    if let Some(ref identity) = sc.submission_identity {
                        if !identity.is_empty() && score_exists_by_identity(conn, &sc.name, identity)? {
                            should_insert = false;
                        }
                    }

                    if should_insert {
                        let mut stmt = conn.prepare("SELECT id, pp FROM scores WHERE player_name = ?1 AND md5 = ?2 AND mode = ?3 ORDER BY pp DESC LIMIT 1")?;
                        let existing_best: Option<(i64, Option<f64>)> = stmt.query_row(params![sc.name, sc.md5, sc.mode], |r| Ok((r.get(0)?, r.get(1)?))).ok();

                        if let Some((existing_id, existing_pp)) = existing_best {
                            let new_pp = sc.pp.unwrap_or(0.0);
                            let old_pp = existing_pp.unwrap_or(0.0);
                            if new_pp > old_pp {
                                conn.execute("DELETE FROM scores WHERE id = ?1", params![existing_id])?;
                            } else {
                                should_insert = false;
                            }
                        }
                    }
                }
                ConflictPolicy::OverwriteAll => {
                    if let Some(ref identity) = sc.submission_identity {
                        if !identity.is_empty() {
                            conn.execute("DELETE FROM scores WHERE player_name = ?1 AND submission_identity = ?2", params![sc.name, identity])?;
                        }
                    }
                }
            }

            if should_insert {
                insert_score(conn, sc, record.bmap_status)?;
                inserted += 1;
            } else {
                skipped += 1;
            }
        }

        Ok((inserted, skipped))
    })();

    match res {
        Ok(counts) => {
            conn.execute_batch("COMMIT;")?;
            Ok(counts)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(e)
        }
    }
}

pub fn get_ranked_scores(conn: &Connection, name: &str) -> SqlResult<Vec<Score>> {
    let mut stmt = conn.prepare(
        "SELECT id, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
                score, max_combo, perfect, mods, time, acc, pp,
                replay_md5, replay_frames, mods_str, submission_checksum, submission_identity
         FROM scores
         WHERE player_name = ?1
           AND (bmap_status IN ('ranked', 'approved')
                OR md5 IN (SELECT file_md5 FROM beatmaps WHERE approved IN (1, 2)))
         ORDER BY pp DESC",
    )?;

    let scores = stmt
        .query_map(params![name], |row| {
            Ok(Score {
                mode: row.get(1)?,
                md5: row.get(2)?,
                name: name.to_string(),
                n300: row.get(3)?,
                n100: row.get(4)?,
                n50: row.get(5)?,
                ngeki: row.get(6)?,
                nkatu: row.get(7)?,
                nmiss: row.get(8)?,
                score: row.get(9)?,
                max_combo: row.get(10)?,
                perfect: row.get::<_, i32>(11)? != 0,
                mods: row.get::<_, i64>(12)? as u32,
                time: row.get(13)?,
                acc: row.get(14)?,
                pp: row.get(15)?,
                replay_md5: row.get(16)?,
                replay_frames: row.get(17)?,
                mods_str: row.get(18)?,
                scoreid: Some(row.get::<_, i64>(0)?),
                additional_mods: None,
                submission_checksum: row.get(19).ok(),
                submission_identity: row.get(20).ok(),
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(scores)
}

pub fn get_all_scores(conn: &Connection, name: &str) -> SqlResult<Vec<Score>> {
    let mut stmt = conn.prepare(
        "SELECT id, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
                score, max_combo, perfect, mods, time, acc, pp,
                replay_md5, replay_frames, mods_str, submission_checksum, submission_identity
         FROM scores
         WHERE player_name = ?1
         ORDER BY time DESC",
    )?;

    let scores = stmt
        .query_map(params![name], |row| {
            Ok(Score {
                mode: row.get(1)?,
                md5: row.get(2)?,
                name: name.to_string(),
                n300: row.get(3)?,
                n100: row.get(4)?,
                n50: row.get(5)?,
                ngeki: row.get(6)?,
                nkatu: row.get(7)?,
                nmiss: row.get(8)?,
                score: row.get(9)?,
                max_combo: row.get(10)?,
                perfect: row.get::<_, i32>(11)? != 0,
                mods: row.get::<_, i64>(12)? as u32,
                time: row.get(13)?,
                acc: row.get(14)?,
                pp: row.get(15)?,
                replay_md5: row.get(16)?,
                replay_frames: row.get(17)?,
                mods_str: row.get(18)?,
                scoreid: Some(row.get::<_, i64>(0)?),
                additional_mods: None,
                submission_checksum: row.get(19).ok(),
                submission_identity: row.get(20).ok(),
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(scores)
}

pub fn get_scores_on_map(conn: &Connection, name: &str, md5: &str, mode: i32) -> SqlResult<Vec<Score>> {
    let mut stmt = conn.prepare(
        "SELECT id, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
                score, max_combo, perfect, mods, time, acc, pp,
                replay_md5, replay_frames, mods_str, submission_checksum, submission_identity
         FROM scores
         WHERE player_name = ?1 AND md5 = ?2 AND mode = ?3
         ORDER BY pp DESC",
    )?;

    let scores = stmt
        .query_map(params![name, md5, mode], |row| {
            Ok(Score {
                mode: row.get(1)?,
                md5: row.get(2)?,
                name: name.to_string(),
                n300: row.get(3)?,
                n100: row.get(4)?,
                n50: row.get(5)?,
                ngeki: row.get(6)?,
                nkatu: row.get(7)?,
                nmiss: row.get(8)?,
                score: row.get(9)?,
                max_combo: row.get(10)?,
                perfect: row.get::<_, i32>(11)? != 0,
                mods: row.get::<_, i64>(12)? as u32,
                time: row.get(13)?,
                acc: row.get(14)?,
                pp: row.get(15)?,
                replay_md5: row.get(16)?,
                replay_frames: row.get(17)?,
                mods_str: row.get(18)?,
                scoreid: Some(row.get::<_, i64>(0)?),
                additional_mods: None,
                submission_checksum: row.get(19).ok(),
                submission_identity: row.get(20).ok(),
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(scores)
}

pub fn get_max_combo_for_player(conn: &Connection, name: &str, mode: i32) -> SqlResult<i32> {
    let mut stmt = conn.prepare("SELECT COALESCE(MAX(max_combo), 0) FROM scores WHERE player_name = ?1 AND mode = ?2")?;
    let max_combo: i32 = stmt.query_row(params![name, mode], |row| row.get(0))?;
    Ok(max_combo)
}

pub fn get_all_scores_on_map(conn: &Connection, md5: &str, mode: i32) -> SqlResult<Vec<Score>> {
    let mut stmt = conn.prepare(
        "SELECT id, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
                score, max_combo, perfect, mods, time, acc, pp,
                replay_md5, replay_frames, mods_str, player_name
         FROM scores
         WHERE md5 = ?1 AND mode = ?2
         ORDER BY pp DESC",
    )?;

    let scores = stmt
        .query_map(params![md5, mode], |row| {
            Ok(Score {
                mode: row.get(1)?,
                md5: row.get(2)?,
                name: row.get(19)?,
                n300: row.get(3)?,
                n100: row.get(4)?,
                n50: row.get(5)?,
                ngeki: row.get(6)?,
                nkatu: row.get(7)?,
                nmiss: row.get(8)?,
                score: row.get(9)?,
                max_combo: row.get(10)?,
                perfect: row.get::<_, i32>(11)? != 0,
                mods: row.get::<_, i64>(12)? as u32,
                time: row.get(13)?,
                acc: row.get(14)?,
                pp: row.get(15)?,
                replay_md5: row.get(16)?,
                replay_frames: row.get(17)?,
                mods_str: row.get(18)?,
                scoreid: Some(row.get::<_, i64>(0)?),
                additional_mods: None,
                submission_checksum: None,
                submission_identity: None,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(scores)
}

pub fn get_score_by_id(conn: &Connection, id: i64) -> SqlResult<Option<Score>> {
    let mut stmt = conn.prepare(
        "SELECT id, player_name, mode, md5, n300, n100, n50, ngeki, nkatu, nmiss,
                score, max_combo, perfect, mods, time, acc, pp,
                replay_md5, replay_frames, mods_str, submission_checksum, submission_identity
         FROM scores WHERE id = ?1",
    )?;

    let result = stmt.query_row(params![id], |row| {
        Ok(Score {
            mode: row.get(2)?,
            md5: row.get(3)?,
            name: row.get::<_, String>(1)?,
            n300: row.get(4)?,
            n100: row.get(5)?,
            n50: row.get(6)?,
            ngeki: row.get(7)?,
            nkatu: row.get(8)?,
            nmiss: row.get(9)?,
            score: row.get(10)?,
            max_combo: row.get(11)?,
            perfect: row.get::<_, i32>(12)? != 0,
            mods: row.get::<_, i64>(13)? as u32,
            time: row.get(14)?,
            acc: row.get(15)?,
            pp: row.get(16)?,
            replay_md5: row.get(17)?,
            replay_frames: row.get(18)?,
            mods_str: row.get(19)?,
            scoreid: Some(row.get::<_, i64>(0)?),
            additional_mods: None,
            submission_checksum: row.get(20).ok(),
            submission_identity: row.get(21).ok(),
        })
    });

    match result {
        Ok(s) => Ok(Some(s)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_beatmap_by_md5(conn: &Connection, md5: &str) -> SqlResult<Option<Beatmap>> {
    let mut stmt = conn.prepare("SELECT * FROM beatmaps WHERE file_md5 = ?1")?;

    let result = stmt.query_row(params![md5], |row| Ok(row_to_beatmap(row)));

    match result {
        Ok(b) => Ok(Some(b)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_beatmap_by_id(conn: &Connection, id: i64) -> SqlResult<Option<Beatmap>> {
    let mut stmt = conn.prepare("SELECT * FROM beatmaps WHERE beatmap_id = ?1")?;

    let result = stmt.query_row(params![id], |row| Ok(row_to_beatmap(row)));

    match result {
        Ok(b) => Ok(Some(b)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn get_candidate_beatmaps(conn: &Connection, mode: i32) -> SqlResult<Vec<Beatmap>> {
    let mut stmt = conn.prepare("SELECT * FROM beatmaps WHERE mode = ?1 ORDER BY playcount DESC, difficultyrating ASC")?;
    let mut maps: Vec<Beatmap> = stmt.query_map(params![mode], |row| Ok(row_to_beatmap(row)))?.filter_map(|r| r.ok()).collect();

    // Fallback: if no maps match the specific mode, retrieve any available beatmaps
    if maps.is_empty() {
        let mut fallback_stmt = conn.prepare("SELECT * FROM beatmaps ORDER BY playcount DESC, difficultyrating ASC")?;
        maps = fallback_stmt.query_map([], |row| Ok(row_to_beatmap(row)))?.filter_map(|r| r.ok()).collect();
    }

    Ok(maps)
}

/// Picks a random Ranked (1), Approved (2), or Loved (4) beatmap in `mode` within `[min_sr, max_sr]`.
/// Falls back to widening the SR window by ±1.0★, then any Ranked/Approved/Loved map in `mode` if needed.
pub fn get_random_ranked_or_loved_beatmap(
    conn: &Connection,
    mode: u8,
    min_sr: f64,
    max_sr: f64,
    exclude_md5: Option<&str>,
) -> SqlResult<Option<Beatmap>> {
    let lo = min_sr.min(max_sr);
    let hi = min_sr.max(max_sr);
    let excl = exclude_md5.unwrap_or("");

    let query_range = |c: &Connection, r_lo: f64, r_hi: f64, skip_md5: &str| -> SqlResult<Option<Beatmap>> {
        let mut stmt = c.prepare(
            "SELECT * FROM beatmaps
             WHERE approved IN (1, 2, 4)
               AND mode = ?1
               AND difficultyrating >= ?2
               AND difficultyrating <= ?3
               AND (?4 = '' OR file_md5 != ?4)
             ORDER BY RANDOM()
             LIMIT 1",
        )?;
        match stmt.query_row(params![mode as i32, r_lo, r_hi, skip_md5], |row| Ok(row_to_beatmap(row))) {
            Ok(b) => Ok(Some(b)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    };

    if let Some(b) = query_range(conn, lo, hi, excl)? {
        return Ok(Some(b));
    }
    if let Some(b) = query_range(conn, (lo - 1.0).max(0.0), hi + 1.0, excl)? {
        return Ok(Some(b));
    }
    if let Some(b) = query_range(conn, 0.0, 100.0, excl)? {
        return Ok(Some(b));
    }
    if !excl.is_empty() {
        return query_range(conn, 0.0, 100.0, "");
    }
    Ok(None)
}

pub fn insert_beatmap(conn: &Connection, bmap: &Beatmap) -> SqlResult<()> {
    conn.execute(
        "INSERT OR REPLACE INTO beatmaps (
            file_md5, beatmap_id, beatmapset_id, approved, total_length, hit_length,
            version, diff_size, diff_overall, diff_approach, diff_drain, mode,
            count_normal, count_slider, count_spinner, submit_date, approved_date,
            last_update, artist, artist_unicode, title, title_unicode, creator,
            creator_id, bpm, source, tags, genre_id, language_id, favourite_count,
            rating, storyboard, video, download_unavailable, audio_unavailable,
            playcount, passcount, max_combo, diff_aim, diff_speed, difficultyrating,
            file_content
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23,
            ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34,
            ?35, ?36, ?37, ?38, ?39, ?40, ?41, ?42
        )",
        params![
            bmap.file_md5,
            bmap.beatmap_id,
            bmap.beatmapset_id,
            bmap.approved,
            bmap.total_length,
            bmap.hit_length,
            bmap.version,
            bmap.diff_size,
            bmap.diff_overall,
            bmap.diff_approach,
            bmap.diff_drain,
            bmap.mode,
            bmap.count_normal,
            bmap.count_slider,
            bmap.count_spinner,
            bmap.submit_date,
            bmap.approved_date,
            bmap.last_update,
            bmap.artist,
            bmap.artist_unicode,
            bmap.title,
            bmap.title_unicode,
            bmap.creator,
            bmap.creator_id,
            bmap.bpm,
            bmap.source,
            bmap.tags,
            bmap.genre_id,
            bmap.language_id,
            bmap.favourite_count,
            bmap.rating,
            bmap.storyboard,
            bmap.video,
            bmap.download_unavailable,
            bmap.audio_unavailable,
            bmap.playcount,
            bmap.passcount,
            bmap.max_combo,
            bmap.diff_aim,
            bmap.diff_speed,
            bmap.difficultyrating,
            bmap.file_content,
        ],
    )?;
    Ok(())
}

fn row_to_beatmap(row: &rusqlite::Row) -> Beatmap {
    Beatmap {
        file_md5: row.get(0).unwrap_or_default(),
        beatmap_id: row.get(1).unwrap_or_default(),
        beatmapset_id: row.get(2).unwrap_or_default(),
        approved: row.get(3).unwrap_or_default(),
        total_length: row.get(4).unwrap_or_default(),
        hit_length: row.get(5).unwrap_or_default(),
        version: row.get(6).unwrap_or_default(),
        diff_size: row.get(7).unwrap_or_default(),
        diff_overall: row.get(8).unwrap_or_default(),
        diff_approach: row.get(9).unwrap_or_default(),
        diff_drain: row.get(10).unwrap_or_default(),
        mode: row.get(11).unwrap_or_default(),
        count_normal: row.get(12).unwrap_or_default(),
        count_slider: row.get(13).unwrap_or_default(),
        count_spinner: row.get(14).unwrap_or_default(),
        submit_date: row.get(15).unwrap_or_default(),
        approved_date: row.get(16).unwrap_or_default(),
        last_update: row.get(17).unwrap_or_default(),
        artist: row.get(18).unwrap_or_default(),
        artist_unicode: row.get(19).unwrap_or_default(),
        title: row.get(20).unwrap_or_default(),
        title_unicode: row.get(21).unwrap_or_default(),
        creator: row.get(22).unwrap_or_default(),
        creator_id: row.get(23).unwrap_or_default(),
        bpm: row.get(24).unwrap_or_default(),
        source: row.get(25).unwrap_or_default(),
        tags: row.get(26).unwrap_or_default(),
        genre_id: row.get(27).unwrap_or_default(),
        language_id: row.get(28).unwrap_or_default(),
        favourite_count: row.get(29).unwrap_or_default(),
        rating: row.get(30).unwrap_or_default(),
        storyboard: row.get(31).unwrap_or_default(),
        video: row.get(32).unwrap_or_default(),
        download_unavailable: row.get(33).unwrap_or_default(),
        audio_unavailable: row.get(34).unwrap_or_default(),
        playcount: row.get(35).unwrap_or_default(),
        passcount: row.get(36).unwrap_or_default(),
        max_combo: row.get(37).unwrap_or_default(),
        diff_aim: row.get(38).unwrap_or_default(),
        diff_speed: row.get(39).unwrap_or_default(),
        difficultyrating: row.get(40).unwrap_or_default(),
        file_content: row.get(41).unwrap_or_default(),
    }
}

pub fn get_avatar(conn: &Connection, name: &str) -> SqlResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT avatar_url FROM avatars WHERE player_name = ?1")?;
    let result = stmt.query_row(params![name], |row| row.get(0));
    match result {
        Ok(url) => Ok(url),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn set_avatar(conn: &Connection, name: &str, url: &str) -> SqlResult<()> {
    conn.execute("INSERT OR REPLACE INTO avatars (player_name, avatar_url) VALUES (?1, ?2)", params![name, url])?;
    Ok(())
}

pub fn ensure_avatar(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("INSERT OR IGNORE INTO avatars (player_name, avatar_url) VALUES (?1, NULL)", params![name])?;
    Ok(())
}

pub fn clear_avatar(conn: &Connection, name: &str) -> SqlResult<()> {
    conn.execute("UPDATE avatars SET avatar_url = NULL WHERE player_name = ?1", params![name])?;
    Ok(())
}

pub fn add_friend(conn: &Connection, player_name: &str, friend_id: i32, friend_name: &str) -> SqlResult<()> {
    conn.execute(
        "INSERT INTO friends (player_name, friend_id, friend_name)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(player_name, friend_id) DO UPDATE SET
            friend_name = CASE WHEN excluded.friend_name != '' THEN excluded.friend_name ELSE friends.friend_name END",
        params![player_name, friend_id, friend_name],
    )?;
    Ok(())
}

pub fn remove_friend(conn: &Connection, player_name: &str, friend_id: i32) -> SqlResult<()> {
    conn.execute("DELETE FROM friends WHERE player_name = ?1 AND friend_id = ?2", params![player_name, friend_id])?;
    Ok(())
}

pub fn get_friends(conn: &Connection, player_name: &str) -> SqlResult<Vec<(i32, String)>> {
    let mut stmt = conn.prepare("SELECT friend_id, friend_name FROM friends WHERE player_name = ?1 ORDER BY friend_id ASC")?;
    let rows = stmt.query_map(params![player_name], |row| Ok((row.get(0)?, row.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn get_friend_ids(conn: &Connection, player_name: &str) -> SqlResult<Vec<i32>> {
    let mut stmt = conn.prepare("SELECT friend_id FROM friends WHERE player_name = ?1 ORDER BY friend_id ASC")?;
    let rows = stmt.query_map(params![player_name], |row| row.get(0))?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

#[derive(Debug, Clone)]
pub struct FriendRecord {
    pub friend_id: i32,
    pub friend_name: String,
    pub rank: i32,
    pub pp: i32,
    pub acc: f64,
    pub country: u8,
    pub ranked_score: i64,
    pub total_score: i64,
    pub playcount: i32,
}

pub fn save_friend_stats(conn: &Connection, player_name: &str, f: &FriendRecord) -> SqlResult<()> {
    conn.execute(
        "INSERT INTO friends (player_name, friend_id, friend_name, rank, pp, acc, country, ranked_score, total_score, playcount)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(player_name, friend_id) DO UPDATE SET
            friend_name = excluded.friend_name,
            rank = excluded.rank,
            pp = excluded.pp,
            acc = excluded.acc,
            country = excluded.country,
            ranked_score = excluded.ranked_score,
            total_score = excluded.total_score,
            playcount = excluded.playcount",
        params![player_name, f.friend_id, f.friend_name, f.rank, f.pp, f.acc, f.country as i32, f.ranked_score, f.total_score, f.playcount],
    )?;
    Ok(())
}

pub fn get_friend_records(conn: &Connection, player_name: &str) -> SqlResult<Vec<FriendRecord>> {
    let mut stmt = conn.prepare(
        "SELECT friend_id, friend_name, rank, pp, acc, country, ranked_score, total_score, playcount
         FROM friends
         WHERE player_name = ?1
         ORDER BY friend_id ASC",
    )?;
    let rows = stmt.query_map(params![player_name], |row| {
        Ok(FriendRecord {
            friend_id: row.get(0)?,
            friend_name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            rank: row.get::<_, Option<i32>>(2)?.unwrap_or(1),
            pp: row.get::<_, Option<i32>>(3)?.unwrap_or(0),
            acc: row.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
            country: row.get::<_, Option<i32>>(5)?.unwrap_or(0) as u8,
            ranked_score: row.get::<_, Option<i64>>(6)?.unwrap_or(0),
            total_score: row.get::<_, Option<i64>>(7)?.unwrap_or(0),
            playcount: row.get::<_, Option<i32>>(8)?.unwrap_or(0),
        })
    })?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn set_beatmap_status(conn: &Connection, beatmap_id: i64, approved: i32) -> SqlResult<usize> {
    let status_str = match approved {
        1 | 2 => "ranked",
        4 => "loved",
        _ => "unranked",
    };
    let _ =
        conn.execute("UPDATE scores SET bmap_status = ?1 WHERE md5 IN (SELECT file_md5 FROM beatmaps WHERE beatmap_id = ?2)", params![status_str, beatmap_id]);
    conn.execute("UPDATE beatmaps SET approved = ?1 WHERE beatmap_id = ?2", params![approved, beatmap_id])
}

pub fn set_beatmap_status_by_md5(conn: &Connection, md5: &str, approved: i32) -> SqlResult<usize> {
    let status_str = match approved {
        1 | 2 => "ranked",
        4 => "loved",
        _ => "unranked",
    };
    let _ = conn.execute("UPDATE scores SET bmap_status = ?1 WHERE md5 = ?2", params![status_str, md5]);
    conn.execute("UPDATE beatmaps SET approved = ?1 WHERE file_md5 = ?2", params![approved, md5])
}

pub fn set_beatmapset_status(conn: &Connection, beatmapset_id: i64, approved: i32) -> SqlResult<usize> {
    let status_str = match approved {
        1 | 2 => "ranked",
        4 => "loved",
        _ => "unranked",
    };
    let _ = conn.execute(
        "UPDATE scores SET bmap_status = ?1 WHERE md5 IN (SELECT file_md5 FROM beatmaps WHERE beatmapset_id = ?2)",
        params![status_str, beatmapset_id],
    );
    conn.execute("UPDATE beatmaps SET approved = ?1 WHERE beatmapset_id = ?2", params![approved, beatmapset_id])
}

pub fn get_beatmaps_by_set_id(conn: &Connection, beatmapset_id: i64) -> SqlResult<Vec<Beatmap>> {
    let mut stmt = conn.prepare("SELECT * FROM beatmaps WHERE beatmapset_id = ?1")?;
    let maps = stmt.query_map(params![beatmapset_id], |row| Ok(row_to_beatmap(row)))?.filter_map(|r| r.ok()).collect();
    Ok(maps)
}

#[derive(Debug, Clone)]
pub struct ScoreWithBeatmap {
    pub id: i64,
    pub mode: i32,
    pub md5: String,
    pub n300: i32,
    pub n100: i32,
    pub n50: i32,
    pub ngeki: i32,
    pub nkatu: i32,
    pub nmiss: i32,
    pub score: i64,
    pub max_combo: i32,
    pub perfect: bool,
    pub mods: u32,
    pub time: i64,
    pub acc: f64,
    pub pp: f64,
    pub replay_md5: Option<String>,
    pub mods_str: Option<String>,
    pub bmap_status: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub version: Option<String>,
    pub creator: Option<String>,
    pub beatmap_id: Option<i64>,
    pub beatmapset_id: Option<i64>,
    pub has_replay: bool,
}

pub fn get_player_scores_with_beatmaps(conn: &Connection, player_name: &str) -> SqlResult<Vec<ScoreWithBeatmap>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.mode, s.md5, s.n300, s.n100, s.n50, s.ngeki, s.nkatu, s.nmiss,
                s.score, s.max_combo, s.perfect, s.mods, s.time, s.acc, s.pp,
                s.replay_md5, s.mods_str, s.bmap_status,
                b.title, b.artist, b.version, b.creator, b.beatmap_id, b.beatmapset_id,
                (s.replay_frames IS NOT NULL AND s.replay_frames != '') AS has_replay
         FROM scores s
         LEFT JOIN beatmaps b ON s.md5 = b.file_md5
         WHERE s.player_name = ?1
         ORDER BY s.time DESC",
    )?;

    let scores = stmt
        .query_map(params![player_name], |row| {
            Ok(ScoreWithBeatmap {
                id: row.get(0)?,
                mode: row.get(1)?,
                md5: row.get(2)?,
                n300: row.get(3)?,
                n100: row.get(4)?,
                n50: row.get(5)?,
                ngeki: row.get(6)?,
                nkatu: row.get(7)?,
                nmiss: row.get(8)?,
                score: row.get(9)?,
                max_combo: row.get(10)?,
                perfect: row.get::<_, i32>(11)? != 0,
                mods: row.get::<_, i64>(12)? as u32,
                time: row.get(13)?,
                acc: row.get::<_, Option<f64>>(14)?.unwrap_or(0.0),
                pp: row.get::<_, Option<f64>>(15)?.unwrap_or(0.0),
                replay_md5: row.get(16)?,
                mods_str: row.get(17)?,
                bmap_status: row.get::<_, Option<String>>(18)?.unwrap_or_else(|| "ranked".to_string()),
                title: row.get(19)?,
                artist: row.get(20)?,
                version: row.get(21)?,
                creator: row.get(22)?,
                beatmap_id: row.get(23)?,
                beatmapset_id: row.get(24)?,
                has_replay: row.get::<_, i32>(25).unwrap_or(0) != 0,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    Ok(scores)
}

pub fn add_user_medal(conn: &Connection, player_name: &str, medal_id: i32, achieved_at: i64) -> SqlResult<bool> {
    let rows = conn
        .execute("INSERT OR IGNORE INTO user_medals (player_name, medal_id, achieved_at) VALUES (?1, ?2, ?3)", params![player_name, medal_id, achieved_at])?;
    Ok(rows > 0)
}

pub fn add_user_medals_batch(conn: &Connection, player_name: &str, medals: &[(i32, i64)]) -> SqlResult<usize> {
    if medals.is_empty() {
        return Ok(0);
    }
    conn.execute_batch("BEGIN IMMEDIATE;")?;
    let res: SqlResult<usize> = (|| {
        let mut stmt = conn.prepare_cached("INSERT OR IGNORE INTO user_medals (player_name, medal_id, achieved_at) VALUES (?1, ?2, ?3)")?;
        let mut added = 0;
        for &(medal_id, achieved_at) in medals {
            let rows = stmt.execute(params![player_name, medal_id, achieved_at])?;
            if rows > 0 {
                added += 1;
            }
        }
        Ok(added)
    })();

    match res {
        Ok(added) => {
            conn.execute_batch("COMMIT;")?;
            Ok(added)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(e)
        }
    }
}

pub fn get_user_medals(conn: &Connection, player_name: &str) -> SqlResult<Vec<UserMedalRecord>> {
    let mut stmt = conn.prepare_cached("SELECT medal_id, achieved_at FROM user_medals WHERE player_name = ?1 ORDER BY achieved_at DESC, medal_id ASC")?;
    let rows = stmt.query_map(params![player_name], |row| Ok(UserMedalRecord { medal_id: row.get(0)?, achieved_at: row.get(1)? }))?;
    let mut medals = Vec::new();
    for m in rows {
        medals.push(m?);
    }
    Ok(medals)
}

pub fn get_user_medal_count(conn: &Connection, player_name: &str) -> SqlResult<usize> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM user_medals WHERE player_name = ?1", params![player_name], |row| row.get(0))?;
    Ok(count as usize)
}

pub fn has_user_medal(conn: &Connection, player_name: &str, medal_id: i32) -> SqlResult<bool> {
    let exists: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM user_medals WHERE player_name = ?1 AND medal_id = ?2)", params![player_name, medal_id], |row| row.get(0))?;
    Ok(exists)
}

pub fn get_mode_total_hits(conn: &Connection, player_name: &str, mode: i32) -> SqlResult<i64> {
    let hits: i64 = conn.query_row(
        "SELECT COALESCE(SUM(n300 + n100 + n50 + ngeki + nkatu), 0) FROM scores WHERE player_name = ?1 AND mode = ?2",
        params![player_name, mode],
        |row| row.get(0),
    )?;
    Ok(hits)
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MpBotPreset {
    pub name: String,
    pub source_type: String,
    pub target_sr: f64,
    pub acc_mean: f64,
    pub consistency: f64,
    pub choke: f64,
    pub preferred_mods: u32,
    pub can_fail: bool,
    pub mimic_userid: Option<i32>,
    pub country: u8,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MpMatchHistoryRecord {
    pub id: i64,
    pub played_at: i64,
    pub beatmap_md5: String,
    pub beatmap_name: String,
    pub win_condition: u8,
    pub player_score: i32,
    pub winner_name: String,
    pub results_json: String,
}

pub fn save_bot_preset(conn: &Connection, preset: &MpBotPreset) -> SqlResult<()> {
    conn.execute(
        "INSERT OR REPLACE INTO mp_bot_presets
            (name, source_type, target_sr, acc_mean, consistency, choke, preferred_mods, can_fail, mimic_userid, country)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            preset.name,
            preset.source_type,
            preset.target_sr,
            preset.acc_mean,
            preset.consistency,
            preset.choke,
            preset.preferred_mods as i64,
            if preset.can_fail { 1 } else { 0 },
            preset.mimic_userid,
            preset.country as i32,
        ],
    )?;
    Ok(())
}

pub fn get_bot_preset(conn: &Connection, name: &str) -> SqlResult<Option<MpBotPreset>> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        "SELECT name, source_type, target_sr, acc_mean, consistency, choke, preferred_mods, can_fail, mimic_userid, country
         FROM mp_bot_presets WHERE LOWER(name) = LOWER(?1)",
        params![name],
        |row| {
            Ok(MpBotPreset {
                name: row.get(0)?,
                source_type: row.get(1)?,
                target_sr: row.get(2)?,
                acc_mean: row.get(3)?,
                consistency: row.get(4)?,
                choke: row.get(5)?,
                preferred_mods: row.get::<_, i64>(6)? as u32,
                can_fail: row.get::<_, i32>(7)? != 0,
                mimic_userid: row.get(8)?,
                country: row.get::<_, i32>(9)? as u8,
            })
        },
    )
    .optional()
}

pub fn list_bot_presets(conn: &Connection) -> SqlResult<Vec<MpBotPreset>> {
    let mut stmt = conn.prepare(
        "SELECT name, source_type, target_sr, acc_mean, consistency, choke, preferred_mods, can_fail, mimic_userid, country
         FROM mp_bot_presets ORDER BY LOWER(name) ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(MpBotPreset {
            name: row.get(0)?,
            source_type: row.get(1)?,
            target_sr: row.get(2)?,
            acc_mean: row.get(3)?,
            consistency: row.get(4)?,
            choke: row.get(5)?,
            preferred_mods: row.get::<_, i64>(6)? as u32,
            can_fail: row.get::<_, i32>(7)? != 0,
            mimic_userid: row.get(8)?,
            country: row.get::<_, i32>(9)? as u8,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn delete_bot_preset(conn: &Connection, name: &str) -> SqlResult<bool> {
    let affected = conn.execute("DELETE FROM mp_bot_presets WHERE LOWER(name) = LOWER(?1)", params![name])?;
    Ok(affected > 0)
}

pub fn record_mp_match(conn: &Connection, rec: &MpMatchHistoryRecord) -> SqlResult<i64> {
    conn.execute(
        "INSERT INTO mp_match_history
            (played_at, beatmap_md5, beatmap_name, win_condition, player_score, winner_name, results_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            rec.played_at,
            rec.beatmap_md5,
            rec.beatmap_name,
            rec.win_condition as i32,
            rec.player_score,
            rec.winner_name,
            rec.results_json,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn get_mp_match_history(conn: &Connection, limit: usize) -> SqlResult<Vec<MpMatchHistoryRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, played_at, beatmap_md5, beatmap_name, win_condition, player_score, winner_name, results_json
         FROM mp_match_history ORDER BY played_at DESC, id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit as i64], |row| {
        Ok(MpMatchHistoryRecord {
            id: row.get(0)?,
            played_at: row.get(1)?,
            beatmap_md5: row.get(2)?,
            beatmap_name: row.get(3)?,
            win_condition: row.get::<_, i32>(4)? as u8,
            player_score: row.get(5)?,
            winner_name: row.get(6)?,
            results_json: row.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_init_and_profile_flow() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        assert!(!profile_exists(&conn, "TestUser").unwrap());
        ensure_profile(&conn, "TestUser").unwrap();
        assert!(profile_exists(&conn, "TestUser").unwrap());

        assert_eq!(get_avatar(&conn, "TestUser").unwrap(), None);
        set_avatar(&conn, "TestUser", "https://example.com/pfp.png").unwrap();
        assert_eq!(get_avatar(&conn, "TestUser").unwrap(), Some("https://example.com/pfp.png".to_string()));
        clear_avatar(&conn, "TestUser").unwrap();
        assert_eq!(get_avatar(&conn, "TestUser").unwrap(), None);

        let score = Score {
            mode: 0,
            md5: "abc123md5".to_string(),
            name: "TestUser".to_string(),
            n300: 300,
            n100: 10,
            ngeki: 50,
            nkatu: 5,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 12345678,
            acc: Some(99.5),
            pp: Some(250.0),
            replay_md5: Some("rep123".to_string()),
            mods_str: Some("NM".to_string()),
            ..Score::blank()
        };

        insert_score(&conn, &score, "ranked").unwrap();
        let ranked_scores = get_ranked_scores(&conn, "TestUser").unwrap();
        assert_eq!(ranked_scores.len(), 1);
        assert_eq!(ranked_scores[0].score, 1000000);
        assert_eq!(ranked_scores[0].pp, Some(250.0));

        increment_playcount(&conn, "TestUser").unwrap();
        let playcount = get_playcount(&conn, "TestUser").unwrap();
        assert_eq!(playcount, 1);
    }

    #[test]
    fn test_get_scores_on_map_mode_filter() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Player1").unwrap();

        let mut score = Score {
            mode: 0,
            md5: "map_hash_1".to_string(),
            name: "Player1".to_string(),
            n300: 300,
            score: 500000,
            max_combo: 300,
            perfect: true,
            time: 1000,
            acc: Some(100.0),
            pp: Some(150.0),
            replay_md5: Some("rep_mode0".to_string()),
            mods_str: Some("NM".to_string()),
            ..Score::blank()
        };

        insert_score(&conn, &score, "ranked").unwrap();

        score.mode = 1;
        score.replay_md5 = Some("rep_mode1".to_string());
        score.score = 600000;
        insert_score(&conn, &score, "ranked").unwrap();

        score.mode = 3;
        score.replay_md5 = Some("rep_mode3".to_string());
        score.score = 900000;
        insert_score(&conn, &score, "ranked").unwrap();

        let std_scores = get_scores_on_map(&conn, "Player1", "map_hash_1", 0).unwrap();
        assert_eq!(std_scores.len(), 1);
        assert_eq!(std_scores[0].mode, 0);
        assert_eq!(std_scores[0].score, 500000);

        let taiko_scores = get_scores_on_map(&conn, "Player1", "map_hash_1", 1).unwrap();
        assert_eq!(taiko_scores.len(), 1);
        assert_eq!(taiko_scores[0].mode, 1);
        assert_eq!(taiko_scores[0].score, 600000);

        let ctb_scores = get_scores_on_map(&conn, "Player1", "map_hash_1", 2).unwrap();
        assert_eq!(ctb_scores.len(), 0);

        let mania_scores = get_scores_on_map(&conn, "Player1", "map_hash_1", 3).unwrap();
        assert_eq!(mania_scores.len(), 1);
        assert_eq!(mania_scores[0].mode, 3);
        assert_eq!(mania_scores[0].score, 900000);
    }

    #[test]
    fn test_friends_crud() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        assert_eq!(get_friends(&conn, "Alice").unwrap().len(), 0);
        assert_eq!(get_friend_ids(&conn, "Alice").unwrap().len(), 0);

        add_friend(&conn, "Alice", 100, "Bob").unwrap();
        add_friend(&conn, "Alice", 101, "Charlie").unwrap();

        let friends = get_friends(&conn, "Alice").unwrap();
        assert_eq!(friends.len(), 2);
        assert_eq!(friends[0], (100, "Bob".to_string()));
        assert_eq!(friends[1], (101, "Charlie".to_string()));

        let friend_ids = get_friend_ids(&conn, "Alice").unwrap();
        assert_eq!(friend_ids, vec![100, 101]);

        remove_friend(&conn, "Alice", 100).unwrap();
        let friend_ids_after = get_friend_ids(&conn, "Alice").unwrap();
        assert_eq!(friend_ids_after, vec![101]);

        // Calling add_friend with an empty name must not overwrite existing name
        add_friend(&conn, "Alice", 101, "").unwrap();
        let friends_preserved = get_friends(&conn, "Alice").unwrap();
        assert_eq!(friends_preserved[0].1, "Charlie");
    }

    #[test]
    fn test_beatmap_status_updates() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let mut bmap = Beatmap::blank();
        bmap.file_md5 = "status_test_md5".to_string();
        bmap.beatmap_id = 9999;
        bmap.approved = 0;
        insert_beatmap(&conn, &bmap).unwrap();

        let loaded = get_beatmap_by_id(&conn, 9999).unwrap().unwrap();
        assert_eq!(loaded.approved, 0);

        let rows = set_beatmap_status(&conn, 9999, 1).unwrap();
        assert_eq!(rows, 1);
        let loaded_ranked = get_beatmap_by_id(&conn, 9999).unwrap().unwrap();
        assert_eq!(loaded_ranked.approved, 1);

        let rows_md5 = set_beatmap_status_by_md5(&conn, "status_test_md5", 4).unwrap();
        assert_eq!(rows_md5, 1);
        let loaded_loved = get_beatmap_by_md5(&conn, "status_test_md5").unwrap().unwrap();
        assert_eq!(loaded_loved.approved, 4);
    }

    #[test]
    fn test_get_max_combo_for_player() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();

        // When no scores exist, returns 0
        assert_eq!(get_max_combo_for_player(&conn, "Alice", 0).unwrap(), 0);

        let make_score = |name: &str, mode: i32, md5: &str, max_combo: i32| Score {
            mode,
            md5: md5.to_string(),
            name: name.to_string(),
            n300: 300,
            score: 100000,
            max_combo,
            acc: Some(100.0),
            pp: Some(100.0),
            ..Score::blank()
        };

        let sc1 = make_score("Alice", 0, "map1", 450);
        insert_score(&conn, &sc1, "ranked").unwrap();

        let sc2 = make_score("Alice", 0, "map2", 850);
        insert_score(&conn, &sc2, "ranked").unwrap();

        // Another mode
        let sc3 = make_score("Alice", 1, "map3", 1200);
        insert_score(&conn, &sc3, "ranked").unwrap();

        // Mode 0 max combo is 850
        assert_eq!(get_max_combo_for_player(&conn, "Alice", 0).unwrap(), 850);
        // Mode 1 max combo is 1200
        assert_eq!(get_max_combo_for_player(&conn, "Alice", 1).unwrap(), 1200);
        // Other player is 0
        assert_eq!(get_max_combo_for_player(&conn, "Bob", 0).unwrap(), 0);
    }

    #[test]
    fn test_update_score_pp_and_acc() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();

        let sc = Score {
            mode: 0,
            md5: "map_pp_test".to_string(),
            name: "Alice".to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 123456,
            acc: Some(95.0),
            pp: Some(999.0), // Old inflated PP
            ..Score::blank()
        };

        let id = insert_score(&conn, &sc, "ranked").unwrap();
        let loaded_before = get_score_by_id(&conn, id).unwrap().unwrap();
        assert_eq!(loaded_before.pp, Some(999.0));
        assert_eq!(loaded_before.acc, Some(95.0));

        // Update score with recalculated PP and acc
        update_score_pp_and_acc(&conn, id, 150.25, 98.75).unwrap();

        let loaded_after = get_score_by_id(&conn, id).unwrap().unwrap();
        assert_eq!(loaded_after.pp, Some(150.25));
        assert_eq!(loaded_after.acc, Some(98.75));
    }

    #[test]
    fn test_delete_scores_on_map_and_set() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();
        ensure_profile(&conn, "Bob").unwrap();

        let mut b1 = Beatmap::blank();
        b1.file_md5 = "map_hash_a".to_string();
        b1.beatmap_id = 1001;
        b1.beatmapset_id = 500;
        insert_beatmap(&conn, &b1).unwrap();

        let mut b2 = Beatmap::blank();
        b2.file_md5 = "map_hash_b".to_string();
        b2.beatmap_id = 1002;
        b2.beatmapset_id = 500;
        insert_beatmap(&conn, &b2).unwrap();

        let make_score = |name: &str, md5: &str| Score {
            mode: 0,
            md5: md5.to_string(),
            name: name.to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 123456,
            acc: Some(100.0),
            pp: Some(200.0),
            ..Score::blank()
        };

        insert_score(&conn, &make_score("Alice", "map_hash_a"), "ranked").unwrap();
        insert_score(&conn, &make_score("Alice", "map_hash_a"), "ranked").unwrap();
        insert_score(&conn, &make_score("Bob", "map_hash_a"), "ranked").unwrap();
        insert_score(&conn, &make_score("Alice", "map_hash_b"), "ranked").unwrap();

        // Alice has 2 scores on map A, 1 on map B. Bob has 1 on map A.
        assert_eq!(get_scores_on_map(&conn, "Alice", "map_hash_a", 0).unwrap().len(), 2);
        assert_eq!(get_scores_on_map(&conn, "Bob", "map_hash_a", 0).unwrap().len(), 1);

        // Delete Alice's scores on map A
        let deleted = delete_scores_on_map(&conn, "Alice", "map_hash_a").unwrap();
        assert_eq!(deleted, 2);
        assert_eq!(get_scores_on_map(&conn, "Alice", "map_hash_a", 0).unwrap().len(), 0);
        // Bob's score is untouched
        assert_eq!(get_scores_on_map(&conn, "Bob", "map_hash_a", 0).unwrap().len(), 1);
        // Alice's score on map B is untouched
        assert_eq!(get_scores_on_map(&conn, "Alice", "map_hash_b", 0).unwrap().len(), 1);

        // Delete on set 500
        let set_deleted = delete_scores_on_set(&conn, "Alice", 500).unwrap();
        assert_eq!(set_deleted, 1); // map B score deleted
        assert_eq!(get_scores_on_map(&conn, "Alice", "map_hash_b", 0).unwrap().len(), 0);

        // Bob's score deleted with delete_all_scores_on_set
        let all_set_deleted = delete_all_scores_on_set(&conn, 500).unwrap();
        assert_eq!(all_set_deleted, 1);
        assert_eq!(get_scores_on_map(&conn, "Bob", "map_hash_a", 0).unwrap().len(), 0);
    }

    #[test]
    fn test_profile_details_crud_and_defaults() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        // Reading details for a non-existent row yields default
        let default_details = get_profile_details(&conn, "Newbie").unwrap();
        assert_eq!(default_details.about, "");
        assert_eq!(default_details.location, "");
        assert!(default_details.devices.is_empty());
        assert_eq!(default_details.section_order, default_section_order());
        assert_eq!(default_details.country, "");

        // Set country on profiles first and verify fallback
        ensure_profile(&conn, "GermanUser").unwrap();
        save_profile_country(&conn, "GermanUser", 56).unwrap(); // DE
        let details_with_country = get_profile_details(&conn, "GermanUser").unwrap();
        assert_eq!(details_with_country.country, "DE");

        // Save customized details
        let custom = ProfileDetails {
            about: "Hello world from osu! userpage".to_string(),
            location: "Berlin, Germany".to_string(),
            interests: "Mapping & modding".to_string(),
            occupation: "Developer".to_string(),
            twitter: "peppy".to_string(),
            discord: "peppy#0001".to_string(),
            website: "https://osu.ppy.sh".to_string(),
            devices: vec!["Keyboard".to_string(), "Tablet".to_string()],
            section_order: vec![
                "top-ranks".to_string(),
                "me".to_string(),
                "historical".to_string(),
                "beatmaps".to_string(),
                "medals".to_string(),
                "recent-activity".to_string(),
            ],
            country: "DE".to_string(),
            playmode: "taiko".to_string(),
            pinned_scores: Vec::new(),
        };

        save_profile_details(&conn, "GermanUser", &custom).unwrap();
        let loaded = get_profile_details(&conn, "GermanUser").unwrap();
        assert_eq!(loaded, custom);
        assert_eq!(get_profile_country(&conn, "GermanUser").unwrap(), 56);

        // Update again with new info
        let mut updated = custom;
        updated.about = "Updated bio".to_string();
        updated.country = "US".to_string();
        save_profile_details(&conn, "GermanUser", &updated).unwrap();

        let loaded2 = get_profile_details(&conn, "GermanUser").unwrap();
        assert_eq!(loaded2.about, "Updated bio");
        assert_eq!(loaded2.country, "US");
        assert_eq!(get_profile_country(&conn, "GermanUser").unwrap(), 225); // US
    }

    #[test]
    fn test_rank_history_and_snapshots() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();

        // Insert rank snapshots across multiple days
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-01", 1000).unwrap();
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-02", 950).unwrap();
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-03", 900).unwrap();
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-04", 850).unwrap();

        // Updating same date should overwrite rank, not duplicate
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-04", 820).unwrap();

        // Different mode isolation
        record_rank_snapshot_with_date(&conn, "Alice", 1, "2026-01-04", 300).unwrap();

        let hist_mode0 = get_rank_history(&conn, "Alice", 0, 10).unwrap();
        assert_eq!(hist_mode0.len(), 4);
        assert_eq!(hist_mode0[0], ("2026-01-01".to_string(), 1000));
        assert_eq!(hist_mode0[1], ("2026-01-02".to_string(), 950));
        assert_eq!(hist_mode0[2], ("2026-01-03".to_string(), 900));
        assert_eq!(hist_mode0[3], ("2026-01-04".to_string(), 820));

        // Limit works and returns most recent records in chronological order
        let hist_limited = get_rank_history(&conn, "Alice", 0, 2).unwrap();
        assert_eq!(hist_limited.len(), 2);
        assert_eq!(hist_limited[0], ("2026-01-03".to_string(), 900));
        assert_eq!(hist_limited[1], ("2026-01-04".to_string(), 820));

        let hist_mode1 = get_rank_history(&conn, "Alice", 1, 10).unwrap();
        assert_eq!(hist_mode1.len(), 1);
        assert_eq!(hist_mode1[0], ("2026-01-04".to_string(), 300));
    }

    #[test]
    fn test_rename_profile_atomic_cascade() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();
        ensure_profile(&conn, "Bob").unwrap();

        // Set avatar
        set_avatar(&conn, "Alice", "/data/avatars/alice.png").unwrap();

        // Add a score
        let score = Score {
            mode: 0,
            md5: "map_hash".to_string(),
            name: "Alice".to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 123456,
            acc: Some(100.0),
            pp: Some(250.0),
            ..Score::blank()
        };
        let score_id = insert_score(&conn, &score, "ranked").unwrap();

        // Add friend relationships
        add_friend(&conn, "Alice", 10, "Charlie").unwrap();
        add_friend(&conn, "Bob", 20, "Alice").unwrap();

        // Add details and rank history
        let details = ProfileDetails {
            about: "Alice's Bio".to_string(),
            location: "Wonderland".to_string(),
            interests: String::new(),
            occupation: String::new(),
            twitter: String::new(),
            discord: String::new(),
            website: String::new(),
            devices: vec!["Mouse".to_string()],
            section_order: default_section_order(),
            country: "GB".to_string(),
            playmode: "osu".to_string(),
            pinned_scores: Vec::new(),
        };
        save_profile_details(&conn, "Alice", &details).unwrap();
        record_rank_snapshot_with_date(&conn, "Alice", 0, "2026-01-01", 500).unwrap();

        // Attempting to rename to an existing profile fails
        assert!(rename_profile(&conn, "Alice", "Bob").is_err());
        assert!(profile_exists(&conn, "Alice").unwrap());

        // Attempting to rename a non-existent profile fails
        assert!(rename_profile(&conn, "NonExistent", "NewName").is_err());

        // Successful rename
        rename_profile(&conn, "Alice", "AliceRenamed").unwrap();

        assert!(!profile_exists(&conn, "Alice").unwrap());
        assert!(profile_exists(&conn, "AliceRenamed").unwrap());

        // Verify score player_name updated
        let loaded_score = get_score_by_id(&conn, score_id).unwrap().unwrap();
        assert_eq!(loaded_score.name, "AliceRenamed");

        // Verify avatar updated
        assert_eq!(get_avatar(&conn, "Alice").unwrap(), None);
        assert_eq!(get_avatar(&conn, "AliceRenamed").unwrap(), Some("/data/avatars/alice.png".to_string()));

        // Verify friends updated
        let alice_friends = get_friends(&conn, "AliceRenamed").unwrap();
        assert_eq!(alice_friends.len(), 1);
        assert_eq!(alice_friends[0], (10, "Charlie".to_string()));

        let bob_friends = get_friends(&conn, "Bob").unwrap();
        assert_eq!(bob_friends.len(), 1);
        assert_eq!(bob_friends[0], (20, "AliceRenamed".to_string()));

        // Verify profile details updated
        let loaded_details = get_profile_details(&conn, "AliceRenamed").unwrap();
        assert_eq!(loaded_details.about, "Alice's Bio");
        assert_eq!(loaded_details.location, "Wonderland");

        // Verify rank history updated
        let hist = get_rank_history(&conn, "AliceRenamed", 0, 10).unwrap();
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].1, 500);

        // Same-name rename is no-op
        rename_profile(&conn, "AliceRenamed", "AliceRenamed").unwrap();
    }

    #[test]
    fn test_user_medals_crud_batch_and_duplicates() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();

        assert_eq!(get_user_medal_count(&conn, "Alice").unwrap(), 0);
        assert!(!has_user_medal(&conn, "Alice", 55).unwrap());

        // Single add
        let added = add_user_medal(&conn, "Alice", 55, 1000).unwrap();
        assert!(added);
        assert_eq!(get_user_medal_count(&conn, "Alice").unwrap(), 1);
        assert!(has_user_medal(&conn, "Alice", 55).unwrap());

        // Duplicate add ignored
        let added_dup = add_user_medal(&conn, "Alice", 55, 2000).unwrap();
        assert!(!added_dup);
        assert_eq!(get_user_medal_count(&conn, "Alice").unwrap(), 1);

        // Batch add with duplicates and new items
        let batch = vec![
            (55, 3000), // already present
            (56, 1100),
            (63, 1200),
        ];
        let count_added = add_user_medals_batch(&conn, "Alice", &batch).unwrap();
        assert_eq!(count_added, 2);
        assert_eq!(get_user_medal_count(&conn, "Alice").unwrap(), 3);

        let medals = get_user_medals(&conn, "Alice").unwrap();
        assert_eq!(medals.len(), 3);
        // Ordered by achieved_at DESC, medal_id ASC
        assert_eq!(medals[0].medal_id, 63); // 1200
        assert_eq!(medals[1].medal_id, 56); // 1100
        assert_eq!(medals[2].medal_id, 55); // 1000 (kept original timestamp)

        // Test rename cascade on user medals
        ensure_profile(&conn, "Bob").unwrap();
        rename_profile(&conn, "Alice", "AliceRenamed").unwrap();
        assert_eq!(get_user_medal_count(&conn, "Alice").unwrap(), 0);
        assert_eq!(get_user_medal_count(&conn, "AliceRenamed").unwrap(), 3);
        assert!(has_user_medal(&conn, "AliceRenamed", 55).unwrap());
    }

    #[test]
    fn test_delete_score_by_id() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "Alice").unwrap();
        ensure_profile(&conn, "Bob").unwrap();

        let make_score = |name: &str| Score {
            mode: 0,
            md5: "map_md5".to_string(),
            name: name.to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 1000,
            acc: Some(100.0),
            pp: Some(150.0),
            ..Score::blank()
        };

        let score_id = insert_score(&conn, &make_score("Alice"), "ranked").unwrap();

        // Non-owner cannot delete Alice's score
        let deleted_by_bob = delete_score_by_id(&conn, "Bob", score_id).unwrap();
        assert!(!deleted_by_bob);
        assert!(get_score_by_id(&conn, score_id).unwrap().is_some());

        // Nonexistent score id returns false
        let deleted_nonexistent = delete_score_by_id(&conn, "Alice", 99999).unwrap();
        assert!(!deleted_nonexistent);

        // Owner can delete score
        let deleted_by_alice = delete_score_by_id(&conn, "Alice", score_id).unwrap();
        assert!(deleted_by_alice);
        assert!(get_score_by_id(&conn, score_id).unwrap().is_none());
    }

    #[test]
    fn test_playcount_decrement_and_profile_discovery() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        assert_eq!(list_profiles(&conn).unwrap(), Vec::<String>::new());
        assert_eq!(get_default_profile(&conn).unwrap(), None);

        ensure_profile(&conn, "Charlie").unwrap();
        ensure_profile(&conn, "Alice").unwrap();
        ensure_profile(&conn, "Bob").unwrap();

        let profiles = list_profiles(&conn).unwrap();
        assert_eq!(profiles, vec!["Alice", "Bob", "Charlie"]);

        increment_playcount(&conn, "Bob").unwrap();
        increment_playcount(&conn, "Bob").unwrap();
        increment_playcount(&conn, "Bob").unwrap();
        increment_playcount(&conn, "Alice").unwrap();

        assert_eq!(get_playcount(&conn, "Bob").unwrap(), 3);
        assert_eq!(get_default_profile(&conn).unwrap(), Some("Bob".to_string()));

        decrement_playcount(&conn, "Bob").unwrap();
        assert_eq!(get_playcount(&conn, "Bob").unwrap(), 2);

        // Decrement on 0 should stay at 0
        decrement_playcount(&conn, "Charlie").unwrap();
        assert_eq!(get_playcount(&conn, "Charlie").unwrap(), 0);
    }

    #[test]
    fn test_get_player_scores_with_beatmaps() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        ensure_profile(&conn, "Alice").unwrap();

        let mut bmap = Beatmap::blank();
        bmap.file_md5 = "map_hash_1".to_string();
        bmap.title = "Test Song".to_string();
        bmap.artist = "Test Artist".to_string();
        bmap.version = "Insane".to_string();
        bmap.creator = "Mapper".to_string();
        bmap.beatmap_id = 12345;
        bmap.beatmapset_id = 6789;
        insert_beatmap(&conn, &bmap).unwrap();

        let score = Score {
            mode: 0,
            md5: "map_hash_1".to_string(),
            name: "Alice".to_string(),
            n300: 300,
            n100: 5,
            score: 1500000,
            max_combo: 600,
            perfect: true,
            mods: 24, // HDHR
            time: 1700000000,
            acc: Some(99.45),
            pp: Some(250.5),
            mods_str: Some("HDHR".to_string()),
            ..Score::blank()
        };
        insert_score(&conn, &score, "ranked").unwrap();

        let scores = get_player_scores_with_beatmaps(&conn, "Alice").unwrap();
        assert_eq!(scores.len(), 1);
        assert_eq!(scores[0].title.as_deref(), Some("Test Song"));
        assert_eq!(scores[0].artist.as_deref(), Some("Test Artist"));
        assert_eq!(scores[0].beatmap_id, Some(12345));
        assert_eq!(scores[0].pp, 250.5);
        assert_eq!(scores[0].mods_str.as_deref(), Some("HDHR"));

        let empty = get_player_scores_with_beatmaps(&conn, "Bob").unwrap();
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn test_import_scores_batch_skip_policy() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let mut bmap = Beatmap::blank();
        bmap.file_md5 = "import_map_1".to_string();
        bmap.title = "Import Map 1".to_string();

        let sc1 = Score {
            mode: 0,
            md5: "import_map_1".to_string(),
            name: "Importer".to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 1700000000,
            acc: Some(100.0),
            pp: Some(200.0),
            submission_identity: Some("bancho:1001".to_string()),
            ..Score::blank()
        };

        let mut sc2 = sc1.clone();
        sc2.submission_identity = Some("bancho:1002".to_string());
        sc2.pp = Some(210.0);

        let recs = vec![
            ImportScoreRecord { score: &sc1, bmap_status: "ranked", beatmap: Some(&bmap) },
            ImportScoreRecord { score: &sc2, bmap_status: "ranked", beatmap: Some(&bmap) },
        ];

        let (inserted, skipped) = import_scores_batch(&conn, &recs, ConflictPolicy::Skip).unwrap();
        assert_eq!(inserted, 2);
        assert_eq!(skipped, 0);

        assert!(score_exists_by_identity(&conn, "Importer", "bancho:1001").unwrap());
        assert!(score_exists_by_identity(&conn, "Importer", "bancho:1002").unwrap());
        assert!(!score_exists_by_identity(&conn, "Importer", "bancho:9999").unwrap());

        // Re-importing same identities with Skip policy should skip both
        let (inserted2, skipped2) = import_scores_batch(&conn, &recs, ConflictPolicy::Skip).unwrap();
        assert_eq!(inserted2, 0);
        assert_eq!(skipped2, 2);

        let stored = get_all_scores(&conn, "Importer").unwrap();
        assert_eq!(stored.len(), 2);
    }

    #[test]
    fn test_import_scores_batch_replace_better_policy() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        ensure_profile(&conn, "PlayerReplace").unwrap();

        let mut bmap = Beatmap::blank();
        bmap.file_md5 = "replace_map_1".to_string();

        let sc_initial = Score {
            mode: 0,
            md5: "replace_map_1".to_string(),
            name: "PlayerReplace".to_string(),
            n300: 250,
            n100: 50,
            score: 500000,
            max_combo: 300,
            time: 1700000000,
            acc: Some(95.0),
            pp: Some(100.0),
            submission_identity: Some("local:1".to_string()),
            ..Score::blank()
        };
        insert_score(&conn, &sc_initial, "ranked").unwrap();

        // Higher PP score should replace
        let mut sc_better = sc_initial.clone();
        sc_better.submission_identity = Some("bancho:2001".to_string());
        sc_better.pp = Some(280.0);
        sc_better.score = 1200000;

        let rec_better = vec![ImportScoreRecord { score: &sc_better, bmap_status: "ranked", beatmap: Some(&bmap) }];
        let (ins1, skip1) = import_scores_batch(&conn, &rec_better, ConflictPolicy::ReplaceIfBetter).unwrap();
        assert_eq!(ins1, 1);
        assert_eq!(skip1, 0);

        let scores = get_all_scores(&conn, "PlayerReplace").unwrap();
        assert_eq!(scores.len(), 1);
        assert_eq!(scores[0].pp, Some(280.0));

        // Lower PP score should be skipped
        let mut sc_worse = sc_initial.clone();
        sc_worse.submission_identity = Some("bancho:2002".to_string());
        sc_worse.pp = Some(50.0);

        let rec_worse = vec![ImportScoreRecord { score: &sc_worse, bmap_status: "ranked", beatmap: Some(&bmap) }];
        let (ins2, skip2) = import_scores_batch(&conn, &rec_worse, ConflictPolicy::ReplaceIfBetter).unwrap();
        assert_eq!(ins2, 0);
        assert_eq!(skip2, 1);

        let scores_after = get_all_scores(&conn, "PlayerReplace").unwrap();
        assert_eq!(scores_after.len(), 1);
        assert_eq!(scores_after[0].pp, Some(280.0));
    }

    #[test]
    fn test_import_scores_batch_overwrite_policy() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let mut bmap = Beatmap::blank();
        bmap.file_md5 = "overwrite_map".to_string();

        let sc1 = Score {
            mode: 0,
            md5: "overwrite_map".to_string(),
            name: "OverwritePlayer".to_string(),
            n300: 300,
            score: 1000000,
            max_combo: 500,
            perfect: true,
            time: 1700000000,
            acc: Some(100.0),
            pp: Some(150.0),
            submission_identity: Some("bancho:3001".to_string()),
            ..Score::blank()
        };

        let rec1 = vec![ImportScoreRecord { score: &sc1, bmap_status: "ranked", beatmap: Some(&bmap) }];
        let (ins1, _) = import_scores_batch(&conn, &rec1, ConflictPolicy::Skip).unwrap();
        assert_eq!(ins1, 1);

        // OverwriteAll with updated score
        let mut sc_updated = sc1.clone();
        sc_updated.score = 2500000;
        sc_updated.pp = Some(300.0);

        let rec_updated = vec![ImportScoreRecord { score: &sc_updated, bmap_status: "ranked", beatmap: Some(&bmap) }];
        let (ins2, skip2) = import_scores_batch(&conn, &rec_updated, ConflictPolicy::OverwriteAll).unwrap();
        assert_eq!(ins2, 1);
        assert_eq!(skip2, 0);

        let scores = get_all_scores(&conn, "OverwritePlayer").unwrap();
        assert_eq!(scores.len(), 1);
        assert_eq!(scores[0].score, 2500000);
        assert_eq!(scores[0].pp, Some(300.0));
    }

    #[test]
    fn test_ensure_beatmap_registered_upgrades_content() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let mut bmap_blank = Beatmap::blank();
        bmap_blank.file_md5 = "upgrade_map".to_string();
        ensure_beatmap_registered(&conn, &bmap_blank).unwrap();

        let existing = get_beatmap_by_md5(&conn, "upgrade_map").unwrap().unwrap();
        assert_eq!(existing.title, "");
        assert_eq!(existing.file_content, None);

        let mut bmap_full = Beatmap::blank();
        bmap_full.file_md5 = "upgrade_map".to_string();
        bmap_full.title = "Complete Title".to_string();
        bmap_full.file_content = Some("osu file format v14".to_string());
        ensure_beatmap_registered(&conn, &bmap_full).unwrap();

        let upgraded = get_beatmap_by_md5(&conn, "upgrade_map").unwrap().unwrap();
        assert_eq!(upgraded.title, "Complete Title");
        assert_eq!(upgraded.file_content.as_deref(), Some("osu file format v14"));
    }

    #[test]
    fn test_mp_bot_presets_crud() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let preset = MpBotPreset {
            name: "StreamBot".to_string(),
            source_type: "procedural".to_string(),
            target_sr: 6.8,
            acc_mean: 98.7,
            consistency: 0.85,
            choke: 0.12,
            preferred_mods: 24,
            can_fail: false,
            mimic_userid: None,
            country: 16,
        };
        save_bot_preset(&conn, &preset).unwrap();

        let loaded = get_bot_preset(&conn, "streambot").unwrap().expect("preset found");
        assert_eq!(loaded, preset);

        let all = list_bot_presets(&conn).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].name, "StreamBot");

        assert!(delete_bot_preset(&conn, "STREAMBOT").unwrap());
        assert!(!delete_bot_preset(&conn, "StreamBot").unwrap());
        assert!(list_bot_presets(&conn).unwrap().is_empty());
    }

    #[test]
    fn test_mp_match_history_insert_and_query() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let r1 = MpMatchHistoryRecord {
            id: 0,
            played_at: 1000,
            beatmap_md5: "md5_a".to_string(),
            beatmap_name: "Artist - Song A [Hard]".to_string(),
            win_condition: 0,
            player_score: 1_200_000,
            winner_name: "Host".to_string(),
            results_json: r#"[{"name":"Host","score":1200000}]"#.to_string(),
        };
        let r2 = MpMatchHistoryRecord {
            id: 0,
            played_at: 2000,
            beatmap_md5: "md5_b".to_string(),
            beatmap_name: "Artist - Song B [Insane]".to_string(),
            win_condition: 3,
            player_score: 750_000,
            winner_name: "Bot [5-digit]".to_string(),
            results_json: r#"[{"name":"Bot [5-digit]","score":890000}]"#.to_string(),
        };
        let id1 = record_mp_match(&conn, &r1).unwrap();
        let id2 = record_mp_match(&conn, &r2).unwrap();
        assert!(id2 > id1);

        let hist = get_mp_match_history(&conn, 10).unwrap();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].beatmap_md5, "md5_b");
        assert_eq!(hist[1].beatmap_md5, "md5_a");
    }

    #[test]
    fn test_get_random_ranked_or_loved_beatmap() {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();

        let make_map = |md5: &str, id: i64, approved: i32, mode: i32, sr: f64| {
            let mut b = Beatmap::blank();
            b.file_md5 = md5.to_string();
            b.beatmap_id = id;
            b.approved = approved;
            b.mode = mode;
            b.difficultyrating = sr;
            b.artist = "Artist".to_string();
            b.title = format!("Title {}", md5);
            b.version = "Insane".to_string();
            b
        };

        insert_beatmap(&conn, &make_map("unranked", 1, 0, 0, 5.2)).unwrap();
        insert_beatmap(&conn, &make_map("ranked_5", 2, 1, 0, 5.3)).unwrap();
        insert_beatmap(&conn, &make_map("loved_5", 3, 4, 0, 5.4)).unwrap();
        insert_beatmap(&conn, &make_map("taiko_5", 4, 1, 1, 5.3)).unwrap();

        let picked = get_random_ranked_or_loved_beatmap(&conn, 0, 5.0, 5.6, Some("ranked_5")).unwrap().unwrap();
        assert_eq!(picked.file_md5, "loved_5");

        let taiko = get_random_ranked_or_loved_beatmap(&conn, 1, 5.0, 5.6, None).unwrap().unwrap();
        assert_eq!(taiko.file_md5, "taiko_5");

        assert!(get_random_ranked_or_loved_beatmap(&conn, 3, 4.0, 6.0, None).unwrap().is_none());
    }
}
