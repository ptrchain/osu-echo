use crate::db;
use crate::handlers::banchobot;
use crate::handlers::cho::safe_logout_bots;
use crate::multiplayer::bot::{sanitize_freemod_bits, BotProfile, BotSource, Playstyle, SkillProfile};
use crate::multiplayer::match_state::Team;
use crate::packets;
use crate::state::AppState;
use crate::types::mods::Mods;
use std::sync::Arc;
use tokio::sync::RwLock;

const MAX_BOT_NAME_LEN: usize = 32;

fn enqueue_room_refresh(
    player: &mut crate::types::player::Player,
    room: &crate::multiplayer::match_state::MatchRoom,
    bots_to_announce: &[crate::types::player::Player],
) {
    if !bots_to_announce.is_empty() {
        let ids: Vec<i32> = bots_to_announce.iter().map(|b| b.userid).collect();
        player.queue.extend_from_slice(&packets::user_presence_bundle(&ids));
        for bp in bots_to_announce {
            player.queue.extend_from_slice(&packets::user_presence(bp));
            player.queue.extend_from_slice(&packets::user_stats(bp));
        }
    }
    player.queue.extend_from_slice(&packets::update_match(&room.to_wire(), true));
}

pub fn sanitize_bot_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_BOT_NAME_LEN)
        .collect();
    if cleaned.is_empty() {
        "Bot".to_string()
    } else {
        cleaned
    }
}

pub fn clamp_sr(sr: f64) -> f64 {
    if !sr.is_finite() {
        return 5.0;
    }
    sr.clamp(0.5, 15.0)
}

pub fn clamp_acc(acc: f64) -> f64 {
    if !acc.is_finite() {
        return 97.0;
    }
    acc.clamp(50.0, 100.0)
}

pub fn clamp_unit(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.5;
    }
    v.clamp(0.0, 1.0)
}

fn parse_slot_1based(raw: &str) -> Result<usize, &'static str> {
    let n: usize = raw.parse().map_err(|_| "Slot must be a number between 1 and 16.")?;
    if !(1..=16).contains(&n) {
        return Err("Slot must be between 1 and 16.");
    }
    Ok(n - 1)
}

fn parse_freemod_arg(raw: &str) -> u32 {
    let trimmed = raw.trim().trim_start_matches('+');
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("NM") || trimmed.eq_ignore_ascii_case("NONE") {
        return 0;
    }
    sanitize_freemod_bits(Mods::from_short_str(trimmed).bits())
}

pub async fn handle_mp_command(state: Arc<RwLock<AppState>>, player_name: &str, target: &str, args: &[&str]) {
    if args.is_empty() || args[0].eq_ignore_ascii_case("help") {
        let lines = [
            "Bots: !mp addbot <5digit|rival|username> | !mp fill <preset|rival> [count] | !mp removebot <slot|name> | !mp clearbots",
            "Maps: !mp rotate <on|off> [min-max] | !mp reroll [min-max] | !mp skiphost (or Transfer Host to a bot)",
            "Tuning: !mp botskill <slot> <sr> [acc] | !mp botmods <slot> <+HDHR|NM> | !mp autobalance | !mp ghost <pb|score_id|file.osr>",
            "Room: !mp status | !mp start | !mp host | !mp team <slot> <red|blue> | !mp preset <save|load|list|delete> | !mp abort",
        ];
        for line in lines {
            banchobot::reply(&state, target, line).await;
        }
        return;
    }

    let sub = args[0].to_ascii_lowercase();
    let sub_args = &args[1..];

    let has_match = {
        let s = state.read().await;
        s.active_match.is_some()
    };
    if !has_match {
        banchobot::reply(&state, target, "You are not currently in a multiplayer room.").await;
        return;
    }

    match sub.as_str() {
        "addbot" => handle_addbot(state, player_name, target, sub_args).await,
        "fill" => handle_fill(state, target, sub_args).await,
        "ghost" => handle_ghost(state, player_name, target, sub_args).await,
        "preset" => handle_preset(state, target, sub_args).await,
        "autobalance" => handle_autobalance(state, target).await,
        "removebot" => handle_removebot(state, player_name, target, sub_args).await,
        "clearbots" => handle_clearbots(state, player_name, target).await,
        "botskill" => handle_botskill(state, target, sub_args).await,
        "botmods" => handle_botmods(state, target, sub_args).await,
        "team" => handle_team(state, target, sub_args).await,
        "seed" => handle_seed(state, target, sub_args).await,
        "abort" => handle_abort(state, target).await,
        "rotate" | "hostrotate" => handle_rotate(state, target, sub_args).await,
        "reroll" | "randommap" | "pickmap" => handle_reroll(state, target, sub_args).await,
        "skiphost" | "nextturn" => handle_skiphost(state, target).await,
        "host" | "takehost" => handle_takehost(state, target).await,
        "start" => handle_start(state, player_name, target).await,
        "status" | "info" => handle_status(state, target).await,
        _ => {
            banchobot::reply(&state, target, &format!("Unknown !mp subcommand '{}'. Type !mp help for usage.", sub)).await;
        }
    }
}

async fn handle_addbot(state: Arc<RwLock<AppState>>, player_name: &str, target: &str, args: &[&str]) {
    if args.is_empty() {
        banchobot::reply(
            &state,
            target,
            "Usage: !mp addbot <6digit..1digit|aim|stream|acc|hr|dt|rival|username> [sr=5.5] [acc=98] [mods=+HD]",
        )
        .await;
        return;
    }

    let kind = args[0].to_ascii_lowercase();
    let is_builtin = matches!(
        kind.as_str(),
        "6digit" | "5digit" | "4digit" | "3digit" | "2digit" | "1digit" | "aim" | "stream" | "acc" | "hr" | "dt" | "speed" | "rival" | "custom"
    );

    // Resolve real osu! player outside AppState locks when not a built-in preset
    let resolved_mimic = if !is_builtin {
        match crate::multiplayer::mimic::resolve_player(&state, player_name, args[0]).await {
            Ok(profile) => Some(profile),
            Err(err) => {
                banchobot::reply(&state, target, &err).await;
                return;
            }
        }
    } else {
        None
    };

    let mut s = state.write().await;

    let Some(ref player_snapshot) = s.player else {
        return;
    };
    let player_uid = player_snapshot.userid;
    let rival_template = BotProfile::rival_for(player_snapshot, 0);

    let Some(ref mut room) = s.active_match else {
        return;
    };

    let mut profile = if let Some(mut mimic_profile) = resolved_mimic {
        room.ensure_unique_bot_userid(
            &mut mimic_profile,
            &[player_uid, crate::handlers::cho::BANCHOBOT_ID, crate::handlers::cho::TILLERINO_ID],
        );
        mimic_profile
    } else {
        let synth_id = room.alloc_synthetic_bot_id();
        match kind.as_str() {
            "6digit" | "5digit" | "4digit" | "3digit" | "2digit" | "1digit" | "aim" | "stream" | "acc" | "hr" | "dt" | "speed" => {
                BotProfile::from_preset(&kind, synth_id).unwrap()
            }
            "rival" => {
                let mut r = rival_template;
                r.userid = synth_id;
                r
            }
            _ => BotProfile {
                userid: synth_id,
                name: "Custom Bot".to_string(),
                country: 0,
                rank: 50_000,
                pp: 4_000,
                acc: 97.0,
                source: BotSource::Procedural(SkillProfile::default()),
            },
        }
    };

    let is_mimic = matches!(profile.source, BotSource::MimicPlayer { .. });
    let mut custom_name_set = is_mimic;
    for &tok in &args[1..] {
        if let Some((k, v)) = tok.split_once('=') {
            match k.to_ascii_lowercase().as_str() {
                "sr" => {
                    if let Ok(sr) = v.parse::<f64>() {
                        if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                            sk.target_sr = clamp_sr(sr);
                        }
                    }
                }
                "acc" => {
                    if let Ok(acc) = v.parse::<f64>() {
                        let clamped = clamp_acc(acc);
                        profile.acc = clamped;
                        if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                            sk.accuracy_mean = clamped;
                        }
                    }
                }
                "consistency" | "cons" => {
                    if let Ok(c) = v.parse::<f64>() {
                        if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                            sk.consistency = clamp_unit(c);
                        }
                    }
                }
                "choke" => {
                    if let Ok(ch) = v.parse::<f64>() {
                        if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                            sk.choke_tendency = clamp_unit(ch);
                        }
                    }
                }
                "mods" => {
                    let m = parse_freemod_arg(v);
                    if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                        sk.preferred_mods = m;
                    }
                }
                "style" => {
                    if let Some(style) = Playstyle::from_str_opt(v) {
                        if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                            sk.playstyle = style;
                        }
                    }
                }
                _ => {}
            }
        } else if tok.eq_ignore_ascii_case("nofail") || tok.eq_ignore_ascii_case("nf") {
            if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                sk.can_fail = false;
            }
        } else if tok.eq_ignore_ascii_case("adaptive") {
            if let BotSource::Procedural(ref mut sk) | BotSource::MimicPlayer { fallback_skill: ref mut sk, .. } = profile.source {
                sk.adaptive = true;
            }
        } else if !custom_name_set {
            profile.name = sanitize_bot_name(tok);
            custom_name_set = true;
        }
    }

    let bp = profile.to_bancho_player(room.mode);
    let summary_name = profile.name.clone();
    let (sr_str, acc_str) = match &profile.source {
        BotSource::Procedural(sk) | BotSource::MimicPlayer { fallback_skill: sk, .. } => {
            (format!("{:.1}*", sk.target_sr), format!("{:.1}%", sk.accuracy_mean))
        }
        _ => ("?".to_string(), format!("{:.1}%", profile.acc)),
    };
    let beatmap_id = room.beatmap_id as i64;
    let mode = room.mode;

    match room.add_bot(profile) {
        Ok(slot_idx) => {
            let room_snapshot = room.clone();
            if let Some(ref mut p) = s.player {
                enqueue_room_refresh(p, &room_snapshot, &[bp]);
            }
            drop(s);
            if is_mimic && beatmap_id > 0 {
                crate::multiplayer::mimic::spawn_prefetch_mimic_scores(state.clone(), beatmap_id, mode);
            }
            let tag = if is_mimic { " [Mimic]" } else { "" };
            banchobot::reply(
                &state,
                target,
                &format!("Added {}{} to slot {} ({}, {} acc).", summary_name, tag, slot_idx + 1, sr_str, acc_str),
            )
            .await;
        }
        Err(msg) => {
            drop(s);
            banchobot::reply(&state, target, msg).await;
        }
    }
}

async fn handle_fill(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    let kind = args.first().copied().unwrap_or("rival").to_ascii_lowercase();
    let count: usize = args
        .get(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(3)
        .clamp(1, 15);

    let styles = [
        Playstyle::Balanced,
        Playstyle::Aim,
        Playstyle::Stream,
        Playstyle::Acc,
        Playstyle::HardRock,
        Playstyle::Speed,
    ];
    let mixed_presets = ["aim", "stream", "acc", "hr", "dt"];

    let mut s = state.write().await;
    let Some(player_snapshot) = s.player.as_ref() else {
        return;
    };
    let rival_template = BotProfile::rival_for(player_snapshot, 0);
    let Some(ref mut room) = s.active_match else {
        return;
    };

    let mut added_players = Vec::new();
    for i in 0..count {
        if room.find_open_slot().is_none() {
            break;
        }
        let synth_id = room.alloc_synthetic_bot_id();
        let mut profile = if kind == "rival" {
            let mut r = rival_template.clone();
            r.userid = synth_id;
            let st = styles[i % styles.len()];
            r.name = sanitize_bot_name(&format!("Rival {} #{}", st.label(), i + 1));
            if let BotSource::Procedural(ref mut sk) = r.source {
                sk.playstyle = st;
            }
            r
        } else if kind == "mixed" {
            let p_name = mixed_presets[i % mixed_presets.len()];
            let mut p = BotProfile::from_preset(p_name, synth_id).unwrap();
            p.name = sanitize_bot_name(&format!("{} #{}", p.name, i + 1));
            p
        } else if let Some(mut p) = BotProfile::from_preset(&kind, synth_id) {
            let st = styles[i % styles.len()];
            p.name = sanitize_bot_name(&format!("{} #{}", p.name, i + 1));
            if let BotSource::Procedural(ref mut sk) = p.source {
                if sk.playstyle == Playstyle::Balanced {
                    sk.playstyle = st;
                }
            }
            p
        } else {
            drop(s);
            banchobot::reply(
                &state,
                target,
                "Usage: !mp fill <6digit..1digit|aim|stream|acc|hr|dt|rival|mixed> [count]",
            )
            .await;
            return;
        };

        // Slight natural SR/acc spread across filled bots
        if count > 1 {
            let offset = -0.25 + 0.50 * (i as f64 / (count - 1) as f64);
            if let BotSource::Procedural(ref mut sk) = profile.source {
                sk.target_sr = clamp_sr(sk.target_sr + offset);
                sk.accuracy_mean = clamp_acc(sk.accuracy_mean + offset * 1.2);
                profile.acc = sk.accuracy_mean;
            }
        }

        let bp = profile.to_bancho_player(room.mode);
        if room.add_bot(profile).is_ok() {
            added_players.push(bp);
        }
    }

    let added_count = added_players.len();
    if added_count == 0 {
        drop(s);
        banchobot::reply(&state, target, "Room is full (no open slots).").await;
        return;
    }

    let room_snapshot = room.clone();
    if let Some(ref mut p) = s.player {
        enqueue_room_refresh(p, &room_snapshot, &added_players);
    }
    drop(s);
    banchobot::reply(&state, target, &format!("Filled {} slot(s) with '{}' bots.", added_count, kind)).await;
}

async fn handle_ghost(state: Arc<RwLock<AppState>>, player_name: &str, target: &str, args: &[&str]) {
    if args.is_empty() {
        banchobot::reply(&state, target, "Usage: !mp ghost <pb|score_id|file.osr>").await;
        return;
    }

    let arg = args.join(" ");
    let trimmed = arg.trim();

    let (ghost_name, source, label) = if trimmed.eq_ignore_ascii_case("pb") {
        let name = sanitize_bot_name(&format!("{} (PB)", player_name));
        (name, BotSource::PersonalBest, "Personal Best ghost".to_string())
    } else if let Ok(score_id) = trimmed.parse::<i64>() {
        let score_opt = {
            let s = state.read().await;
            let db_conn = s.db.lock().await;
            db::get_score_by_id(&db_conn, score_id).ok().flatten()
        };
        let Some(sc) = score_opt else {
            banchobot::reply(&state, target, &format!("Local score #{} not found.", score_id)).await;
            return;
        };
        let name = sanitize_bot_name(&format!("{} (#{})", sc.name, score_id));
        let constrained = crate::multiplayer::mimic::constrained_from_score(&sc);
        (name, BotSource::ScoreGhost(constrained), format!("score #{} ghost ({})", score_id, sc.score))
    } else {
        let replay_folder = {
            let s = state.read().await;
            s.config.replay_folder()
        };
        let Some(folder) = replay_folder else {
            banchobot::reply(&state, target, "Replay folder is not configured in settings.").await;
            return;
        };
        let rel_path = std::path::PathBuf::from(trimmed);
        if let Err(err) = crate::multiplayer::mimic::load_replay_ghost_confined(&folder, &rel_path) {
            banchobot::reply(&state, target, &err).await;
            return;
        }
        let stem = rel_path.file_stem().and_then(|s| s.to_str()).unwrap_or("Replay");
        let name = sanitize_bot_name(&format!("{} (OSR)", stem));
        (name, BotSource::ReplayGhost { replay_path: rel_path }, "replay ghost".to_string())
    };

    let mut s = state.write().await;
    let Some((country, rank, pp, acc)) = s.player.as_ref().map(|p| (p.country, p.rank, p.pp, p.acc)) else {
        return;
    };
    let Some(ref mut room) = s.active_match else {
        return;
    };

    let synth_id = room.alloc_synthetic_bot_id();
    let profile = BotProfile {
        userid: synth_id,
        name: ghost_name.clone(),
        country,
        rank,
        pp,
        acc,
        source,
    };
    let bp = profile.to_bancho_player(room.mode);

    match room.add_bot(profile) {
        Ok(slot_idx) => {
            let room_snapshot = room.clone();
            if let Some(ref mut p) = s.player {
                enqueue_room_refresh(p, &room_snapshot, &[bp]);
            }
            drop(s);
            banchobot::reply(&state, target, &format!("Added {} ({}) to slot {}.", ghost_name, label, slot_idx + 1)).await;
        }
        Err(msg) => {
            drop(s);
            banchobot::reply(&state, target, msg).await;
        }
    }
}

async fn handle_autobalance(state: Arc<RwLock<AppState>>, target: &str) {
    let mut s = state.write().await;
    let Some((player_pp, player_acc)) = s.player.as_ref().map(|p| (p.pp, p.acc)) else {
        return;
    };
    let base_sr = crate::multiplayer::bot::infer_target_sr_from_pp(if player_pp > 0 { player_pp } else { 1_500 });
    let base_acc = if player_acc > 0.0 { player_acc.clamp(75.0, 99.6) } else { 96.5 };

    let Some(ref mut room) = s.active_match else {
        return;
    };
    let mode = room.mode;

    let bot_indices: Vec<usize> = room
        .slots
        .iter()
        .enumerate()
        .filter_map(|(i, sl)| {
            let b = sl.bot.as_ref()?;
            if matches!(b.profile.source, BotSource::Procedural(_) | BotSource::MimicPlayer { .. }) {
                Some(i)
            } else {
                None
            }
        })
        .collect();

    if bot_indices.is_empty() {
        drop(s);
        banchobot::reply(&state, target, "No procedural bots in the room to auto-balance.").await;
        return;
    }

    let n = bot_indices.len();
    let mut updated_players = Vec::with_capacity(n);
    let mut min_sr = f64::MAX;
    let mut max_sr = f64::MIN;

    for (pos, &slot_idx) in bot_indices.iter().enumerate() {
        let offset = if n == 1 {
            0.0
        } else {
            -0.25 + 0.50 * (pos as f64 / (n - 1) as f64)
        };
        let target_sr = clamp_sr(base_sr + offset);
        let target_acc = clamp_acc(base_acc + offset * 1.5);
        min_sr = min_sr.min(target_sr);
        max_sr = max_sr.max(target_sr);

        if let Some(ref mut bot) = room.slots[slot_idx].bot {
            match &mut bot.profile.source {
                BotSource::Procedural(sk) | BotSource::MimicPlayer { fallback_skill: sk, .. } => {
                    sk.target_sr = target_sr;
                    sk.accuracy_mean = target_acc;
                    sk.adaptive = true;
                }
                _ => {}
            }
            bot.profile.acc = target_acc;
            updated_players.push(bot.profile.to_bancho_player(mode));
        }
    }

    let room_snapshot = room.clone();
    if let Some(ref mut p) = s.player {
        enqueue_room_refresh(p, &room_snapshot, &updated_players);
    }
    drop(s);

    banchobot::reply(
        &state,
        target,
        &format!("Auto-balanced {} bot(s) around your skill ({:.2}* - {:.2}*, ~{:.1}% acc).", n, min_sr, max_sr, base_acc),
    )
    .await;
}

async fn handle_preset(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    if args.is_empty() {
        banchobot::reply(&state, target, "Usage: !mp preset <save <slot> <name> | load <name> | list | delete <name>>").await;
        return;
    }

    match args[0].to_ascii_lowercase().as_str() {
        "list" => {
            let presets = {
                let s = state.read().await;
                let db_conn = s.db.lock().await;
                db::list_bot_presets(&db_conn).unwrap_or_default()
            };
            if presets.is_empty() {
                banchobot::reply(&state, target, "No saved bot presets. Use !mp preset save <slot> <name>.").await;
            } else {
                let list: Vec<String> = presets
                    .iter()
                    .take(15)
                    .map(|p| {
                        let m = Mods::from_bits_truncate(p.preferred_mods).short_name();
                        format!("{} ({:.1}*, {:.1}%, +{})", p.name, p.target_sr, p.acc_mean, m)
                    })
                    .collect();
                banchobot::reply(&state, target, &format!("Saved presets: {}", list.join(" | "))).await;
            }
        }
        "save" => {
            if args.len() < 3 {
                banchobot::reply(&state, target, "Usage: !mp preset save <slot> <name>").await;
                return;
            }
            let idx = match parse_slot_1based(args[1]) {
                Ok(i) => i,
                Err(e) => {
                    banchobot::reply(&state, target, e).await;
                    return;
                }
            };
            let preset_name = sanitize_bot_name(&args[2..].join(" "));

            let preset_res = {
                let s = state.read().await;
                let Some(ref room) = s.active_match else {
                    return;
                };
                if room.slots[idx].is_human() {
                    Err("Cannot save the human player slot as a bot preset.".to_string())
                } else if let Some(ref bot) = room.slots[idx].bot {
                    let (source_type, sk, mimic_userid) = match &bot.profile.source {
                        BotSource::Procedural(sk) => ("procedural".to_string(), sk.clone(), None),
                        BotSource::MimicPlayer { osu_user_id, fallback_skill, .. } => {
                            ("mimic".to_string(), fallback_skill.clone(), *osu_user_id)
                        }
                        _ => return banchobot::reply(&state, target, "Only procedural or mimic bots can be saved as presets.").await,
                    };
                    Ok(db::MpBotPreset {
                        name: preset_name.clone(),
                        source_type,
                        target_sr: sk.target_sr,
                        acc_mean: sk.accuracy_mean,
                        consistency: sk.consistency,
                        choke: sk.choke_tendency,
                        preferred_mods: sk.preferred_mods,
                        can_fail: sk.can_fail,
                        mimic_userid,
                        country: bot.profile.country,
                    })
                } else {
                    Err(format!("Slot {} does not contain a bot.", idx + 1))
                }
            };

            match preset_res {
                Ok(preset) => {
                    let save_ok = {
                        let s = state.read().await;
                        let db_conn = s.db.lock().await;
                        db::save_bot_preset(&db_conn, &preset).is_ok()
                    };
                    if save_ok {
                        banchobot::reply(&state, target, &format!("Saved bot preset '{}' ({:.1}*, {:.1}% acc).", preset.name, preset.target_sr, preset.acc_mean)).await;
                    } else {
                        banchobot::reply(&state, target, "Failed to save bot preset to database.").await;
                    }
                }
                Err(e) => banchobot::reply(&state, target, &e).await,
            }
        }
        "load" => {
            if args.len() < 2 {
                banchobot::reply(&state, target, "Usage: !mp preset load <name>").await;
                return;
            }
            let query = args[1..].join(" ");
            let preset_opt = {
                let s = state.read().await;
                let db_conn = s.db.lock().await;
                db::get_bot_preset(&db_conn, query.trim()).ok().flatten()
            };
            let Some(preset) = preset_opt else {
                banchobot::reply(&state, target, &format!("Bot preset '{}' not found.", query.trim())).await;
                return;
            };

            let mut s = state.write().await;
            let Some(player_uid) = s.player.as_ref().map(|p| p.userid) else {
                return;
            };
            let Some(ref mut room) = s.active_match else {
                return;
            };

            let skill = SkillProfile {
                target_sr: clamp_sr(preset.target_sr),
                accuracy_mean: clamp_acc(preset.acc_mean),
                consistency: clamp_unit(preset.consistency),
                choke_tendency: clamp_unit(preset.choke),
                preferred_mods: sanitize_freemod_bits(preset.preferred_mods),
                can_fail: preset.can_fail,
                adaptive: false,
                playstyle: Playstyle::Balanced,
            };
            let synth_id = room.alloc_synthetic_bot_id();
            let (uid, source) = if preset.source_type == "mimic" {
                let real_uid = preset.mimic_userid;
                (
                    real_uid.unwrap_or(synth_id),
                    BotSource::MimicPlayer {
                        username: preset.name.clone(),
                        osu_user_id: real_uid,
                        fallback_skill: skill.clone(),
                    },
                )
            } else {
                (synth_id, BotSource::Procedural(skill.clone()))
            };

            let mut profile = BotProfile {
                userid: uid,
                name: preset.name.clone(),
                country: preset.country,
                rank: 25_000,
                pp: ((skill.target_sr - 2.0).max(0.0) / 0.052).powf(2.02).round() as i32,
                acc: skill.accuracy_mean,
                source,
            };
            room.ensure_unique_bot_userid(
                &mut profile,
                &[player_uid, crate::handlers::cho::BANCHOBOT_ID, crate::handlers::cho::TILLERINO_ID],
            );
            let bp = profile.to_bancho_player(room.mode);

            match room.add_bot(profile) {
                Ok(slot_idx) => {
                    let room_snapshot = room.clone();
                    if let Some(ref mut p) = s.player {
                        enqueue_room_refresh(p, &room_snapshot, &[bp]);
                    }
                    drop(s);
                    banchobot::reply(
                        &state,
                        target,
                        &format!("Loaded preset '{}' into slot {} ({:.1}*, {:.1}% acc).", preset.name, slot_idx + 1, skill.target_sr, skill.accuracy_mean),
                    )
                    .await;
                }
                Err(msg) => {
                    drop(s);
                    banchobot::reply(&state, target, msg).await;
                }
            }
        }
        "delete" => {
            if args.len() < 2 {
                banchobot::reply(&state, target, "Usage: !mp preset delete <name>").await;
                return;
            }
            let query = args[1..].join(" ");
            let deleted = {
                let s = state.read().await;
                let db_conn = s.db.lock().await;
                db::delete_bot_preset(&db_conn, query.trim()).unwrap_or(false)
            };
            if deleted {
                banchobot::reply(&state, target, &format!("Deleted bot preset '{}'.", query.trim())).await;
            } else {
                banchobot::reply(&state, target, &format!("Bot preset '{}' not found.", query.trim())).await;
            }
        }
        _ => {
            banchobot::reply(&state, target, "Usage: !mp preset <save <slot> <name> | load <name> | list | delete <name>>").await;
        }
    }
}

async fn handle_removebot(state: Arc<RwLock<AppState>>, player_name: &str, target: &str, args: &[&str]) {
    if args.is_empty() {
        banchobot::reply(&state, target, "Usage: !mp removebot <slot|name>").await;
        return;
    }

    let friend_ids = {
        let s = state.read().await;
        let db_conn = s.db.lock().await;
        db::get_friend_ids(&db_conn, player_name).unwrap_or_default()
    };

    let query = args.join(" ");
    let mut s = state.write().await;
    let player_id = s.player.as_ref().map(|p| p.userid).unwrap_or(2);
    let mut host_restored = false;

    let result: Result<(usize, BotProfile, packets::MatchWire), String> = if let Some(ref mut room) = s.active_match {
        if let Ok(idx) = parse_slot_1based(&query) {
            if room.slots[idx].is_human() {
                Err("Cannot remove the human player slot.".to_string())
            } else if let Some(removed) = room.remove_bot_at(idx) {
                if room.host_id == removed.userid {
                    room.host_id = player_id;
                    room.rotate_turn_slot = room.find_human_slot(player_id).unwrap_or(0);
                    host_restored = true;
                }
                Ok((idx, removed, room.to_wire()))
            } else {
                Err(format!("Slot {} does not contain a bot.", idx + 1))
            }
        } else if query.chars().all(|c| c.is_ascii_digit() || c == '-') && !query.is_empty() {
            Err("Slot must be between 1 and 16.".to_string())
        } else {
            let found = room.slots.iter().position(|sl| {
                sl.bot.as_ref().is_some_and(|b| b.profile.name.eq_ignore_ascii_case(&query))
            });
            if let Some(idx) = found {
                let removed = room.remove_bot_at(idx).unwrap();
                if room.host_id == removed.userid {
                    room.host_id = player_id;
                    room.rotate_turn_slot = room.find_human_slot(player_id).unwrap_or(0);
                    host_restored = true;
                }
                Ok((idx, removed, room.to_wire()))
            } else {
                Err(format!("No bot found matching '{}'.", query))
            }
        }
    } else {
        Err("You are not currently in a multiplayer room.".to_string())
    };

    match result {
        Ok((idx, removed, wire)) => {
            if let Some(ref mut p) = s.player {
                safe_logout_bots(p, &[removed.userid], &friend_ids);
                if host_restored {
                    p.queue.extend_from_slice(&packets::match_transfer_host());
                }
                p.queue.extend_from_slice(&packets::update_match(&wire, true));
            }
            drop(s);
            banchobot::reply(&state, target, &format!("Removed {} from slot {}.", removed.name, idx + 1)).await;
        }
        Err(err) => {
            drop(s);
            banchobot::reply(&state, target, &err).await;
        }
    }
}

async fn handle_clearbots(state: Arc<RwLock<AppState>>, player_name: &str, target: &str) {
    let friend_ids = {
        let s = state.read().await;
        let db_conn = s.db.lock().await;
        db::get_friend_ids(&db_conn, player_name).unwrap_or_default()
    };

    let mut s = state.write().await;
    let player_id = s.player.as_ref().map(|p| p.userid).unwrap_or(2);
    let outcome = s.active_match.as_mut().map(|room| {
        let removed = room.clear_bots();
        let ids: Vec<i32> = removed.iter().map(|b| b.userid).collect();
        let host_restored = if ids.contains(&room.host_id) {
            room.host_id = player_id;
            room.rotate_turn_slot = room.find_human_slot(player_id).unwrap_or(0);
            true
        } else {
            false
        };
        (ids, host_restored, room.to_wire())
    });

    if let Some((removed_ids, host_restored, wire)) = outcome {
        let count = removed_ids.len();
        if let Some(ref mut p) = s.player {
            safe_logout_bots(p, &removed_ids, &friend_ids);
            if host_restored {
                p.queue.extend_from_slice(&packets::match_transfer_host());
            }
            p.queue.extend_from_slice(&packets::update_match(&wire, true));
        }
        drop(s);
        banchobot::reply(&state, target, &format!("Cleared {} bot(s) from the room.", count)).await;
    }
}

async fn handle_botskill(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    if args.len() < 2 {
        banchobot::reply(&state, target, "Usage: !mp botskill <slot> <sr> [acc]").await;
        return;
    }
    let idx = match parse_slot_1based(args[0]) {
        Ok(i) => i,
        Err(e) => {
            banchobot::reply(&state, target, e).await;
            return;
        }
    };
    let Ok(sr_raw) = args[1].parse::<f64>() else {
        banchobot::reply(&state, target, "Invalid star rating value.").await;
        return;
    };
    let sr = clamp_sr(sr_raw);
    let acc_opt = match args.get(2) {
        Some(a) => match a.parse::<f64>() {
            Ok(v) => Some(clamp_acc(v)),
            Err(_) => {
                banchobot::reply(&state, target, "Invalid accuracy value.").await;
                return;
            }
        },
        None => None,
    };

    let mut s = state.write().await;
    let res = if let Some(ref mut room) = s.active_match {
        if room.slots[idx].is_human() {
            Err("Cannot modify the human player slot.".to_string())
        } else if let Some(ref mut bot) = room.slots[idx].bot {
            let mode = room.mode;
            let updated = match &mut bot.profile.source {
                BotSource::Procedural(sk) | BotSource::MimicPlayer { fallback_skill: sk, .. } => {
                    sk.target_sr = sr;
                    if let Some(acc) = acc_opt {
                        sk.accuracy_mean = acc;
                    }
                    Some((sk.target_sr, sk.accuracy_mean))
                }
                _ => None,
            };
            if let Some((new_sr, new_acc)) = updated {
                if let Some(acc) = acc_opt {
                    bot.profile.acc = acc;
                }
                let bp = bot.profile.to_bancho_player(mode);
                let name = bot.profile.name.clone();
                Ok((name, new_sr, new_acc, bp, room.clone()))
            } else {
                Err("That bot is a ghost and does not use a procedural skill profile.".to_string())
            }
        } else {
            Err(format!("Slot {} does not contain a bot.", idx + 1))
        }
    } else {
        Err("You are not currently in a multiplayer room.".to_string())
    };

    match res {
        Ok((name, new_sr, new_acc, bp, room_snapshot)) => {
            if let Some(ref mut p) = s.player {
                enqueue_room_refresh(p, &room_snapshot, &[bp]);
            }
            drop(s);
            banchobot::reply(&state, target, &format!("Updated {} (slot {}): {:.1}*, {:.1}% acc.", name, idx + 1, new_sr, new_acc)).await;
        }
        Err(e) => {
            drop(s);
            banchobot::reply(&state, target, &e).await;
        }
    }
}

async fn handle_botmods(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    if args.len() < 2 {
        banchobot::reply(&state, target, "Usage: !mp botmods <slot> <+HDHR|NM>").await;
        return;
    }
    let idx = match parse_slot_1based(args[0]) {
        Ok(i) => i,
        Err(e) => {
            banchobot::reply(&state, target, e).await;
            return;
        }
    };
    let mods_bits = parse_freemod_arg(args[1]);
    let mods_label = Mods::from_bits_truncate(mods_bits).short_name();

    let mut s = state.write().await;
    let res = if let Some(ref mut room) = s.active_match {
        if room.slots[idx].is_human() {
            Err("Cannot modify the human player slot.".to_string())
        } else if let Some(ref mut bot) = room.slots[idx].bot {
            match &mut bot.profile.source {
                BotSource::Procedural(sk) | BotSource::MimicPlayer { fallback_skill: sk, .. } => {
                    sk.preferred_mods = mods_bits;
                }
                _ => {}
            }
            let name = bot.profile.name.clone();
            if room.freemods {
                room.slots[idx].mods = mods_bits;
            }
            Ok((name, room.to_wire()))
        } else {
            Err(format!("Slot {} does not contain a bot.", idx + 1))
        }
    } else {
        Err("You are not currently in a multiplayer room.".to_string())
    };

    match res {
        Ok((name, wire)) => {
            if let Some(ref mut p) = s.player {
                p.queue.extend_from_slice(&packets::update_match(&wire, true));
            }
            drop(s);
            banchobot::reply(&state, target, &format!("Set {} (slot {}) mods to +{}.", name, idx + 1, mods_label)).await;
        }
        Err(e) => {
            drop(s);
            banchobot::reply(&state, target, &e).await;
        }
    }
}

async fn handle_team(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    if args.len() < 2 {
        banchobot::reply(&state, target, "Usage: !mp team <slot> <red|blue>").await;
        return;
    }
    let idx = match parse_slot_1based(args[0]) {
        Ok(i) => i,
        Err(e) => {
            banchobot::reply(&state, target, e).await;
            return;
        }
    };
    let team = match args[1].to_ascii_lowercase().as_str() {
        "red" | "r" => Team::Red,
        "blue" | "b" => Team::Blue,
        _ => {
            banchobot::reply(&state, target, "Team must be 'red' or 'blue'.").await;
            return;
        }
    };

    let mut s = state.write().await;
    let res = if let Some(ref mut room) = s.active_match {
        if room.slots[idx].is_human() {
            Err("Use the in-game team toggle to change your own team.".to_string())
        } else if let Some(ref bot) = room.slots[idx].bot {
            let name = bot.profile.name.clone();
            room.slots[idx].team = team;
            Ok((name, room.to_wire()))
        } else {
            Err(format!("Slot {} does not contain a bot.", idx + 1))
        }
    } else {
        Err("You are not currently in a multiplayer room.".to_string())
    };

    match res {
        Ok((name, wire)) => {
            if let Some(ref mut p) = s.player {
                p.queue.extend_from_slice(&packets::update_match(&wire, true));
            }
            drop(s);
            let label = if team == Team::Red { "Red" } else { "Blue" };
            banchobot::reply(&state, target, &format!("Assigned {} (slot {}) to {} team.", name, idx + 1, label)).await;
        }
        Err(e) => {
            drop(s);
            banchobot::reply(&state, target, &e).await;
        }
    }
}

async fn handle_seed(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    let Some(raw) = args.first() else {
        banchobot::reply(&state, target, "Usage: !mp seed <u64>").await;
        return;
    };
    let Ok(seed) = raw.parse::<u64>() else {
        banchobot::reply(&state, target, "Seed must be a positive integer (u64).").await;
        return;
    };

    let mut s = state.write().await;
    if let Some(ref mut room) = s.active_match {
        room.rng_seed_override = Some(seed);
        room.seed = (seed & 0x7FFF_FFFF) as i32;
    }
    drop(s);
    banchobot::reply(&state, target, &format!("Match RNG seed set to {}.", seed)).await;
}

async fn handle_abort(state: Arc<RwLock<AppState>>, target: &str) {
    let mut s = state.write().await;
    let wire_opt = if let Some(ref mut room) = s.active_match {
        if !room.in_progress {
            None
        } else {
            room.reset_after_match();
            Some(room.to_wire())
        }
    } else {
        None
    };

    if let Some(wire) = wire_opt {
        if let Some(ref mut p) = s.player {
            p.queue.extend_from_slice(&packets::match_abort());
            p.queue.extend_from_slice(&packets::update_match(&wire, true));
        }
        drop(s);
        banchobot::reply(&state, target, "Match aborted.").await;
    } else {
        drop(s);
        banchobot::reply(&state, target, "No match is currently in progress.").await;
    }
}

fn parse_sr_range_args(args: &[&str]) -> Option<(f64, f64)> {
    if args.is_empty() {
        return None;
    }
    let first = args[0].trim();
    if let Some((a, b)) = first.split_once('-') {
        if let (Ok(lo), Ok(hi)) = (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
            let c_lo = clamp_sr(lo);
            let c_hi = clamp_sr(hi);
            return Some((c_lo.min(c_hi), c_lo.max(c_hi)));
        }
    }
    if args.len() >= 2 {
        if let (Ok(lo), Ok(hi)) = (first.parse::<f64>(), args[1].trim().parse::<f64>()) {
            let c_lo = clamp_sr(lo);
            let c_hi = clamp_sr(hi);
            return Some((c_lo.min(c_hi), c_lo.max(c_hi)));
        }
    }
    if let Ok(center) = first.parse::<f64>() {
        let c = clamp_sr(center);
        return Some(((c - 0.5).max(0.5), (c + 0.5).min(15.0)));
    }
    None
}

fn approved_status_label(approved: i32) -> &'static str {
    match approved {
        1 => "Ranked",
        2 => "Approved",
        4 => "Loved",
        _ => "Unranked",
    }
}

/// Picks a random Ranked/Approved/Loved beatmap around `sr_override` (or the slot's skill range),
/// updates the active `MatchRoom`, enqueues `ChoUpdateMatch`, triggers prefetch, and returns an announcement.
pub async fn bot_pick_random_map(
    state: &Arc<RwLock<AppState>>,
    slot_idx: usize,
    sr_override: Option<(f64, f64)>,
) -> Result<String, String> {
    let snapshot = {
        let s = state.read().await;
        let player_pp = s.player.as_ref().map(|p| p.pp).unwrap_or(0);
        let room = s.active_match.as_ref().ok_or_else(|| "No active multiplayer room.".to_string())?;
        if room.in_progress {
            return Err("Cannot change beatmap while a match is in progress.".to_string());
        }
        let picker_name = room
            .slots
            .get(slot_idx)
            .and_then(|sl| sl.bot.as_ref())
            .map(|b| b.profile.name.clone())
            .unwrap_or_else(|| "BanchoBot".to_string());
        let (min_sr, max_sr) = sr_override.unwrap_or_else(|| room.effective_rotate_sr_range(slot_idx, player_pp));
        (room.mode, room.beatmap_md5.clone(), picker_name, min_sr, max_sr)
    };

    let (mode, current_md5, picker_name, min_sr, max_sr) = snapshot;
    let bmap_opt = {
        let s = state.read().await;
        let db_conn = s.db.lock().await;
        db::get_random_ranked_or_loved_beatmap(&db_conn, mode, min_sr, max_sr, Some(&current_md5))
            .map_err(|e| format!("Failed to query beatmaps: {}", e))?
    };

    let Some(bmap) = bmap_opt else {
        return Err(format!(
            "No Ranked/Loved beatmaps found in local DB for mode {} ({:.2}★–{:.2}★).",
            mode, min_sr, max_sr
        ));
    };

    let display_name = format!("{} - {} [{}]", bmap.artist, bmap.title, bmap.version);
    let status_lbl = approved_status_label(bmap.approved);
    let new_id = bmap.beatmap_id as i32;
    let new_md5 = bmap.file_md5.clone();

    let (wire_out, prefetch_mimic, prefetch_osu) = {
        let mut s = state.write().await;
        let wire = if let Some(ref mut room) = s.active_match {
            if let Some(bot) = room.slots.get(slot_idx).and_then(|sl| sl.bot.as_ref()) {
                room.host_id = bot.profile.userid;
                room.rotate_turn_slot = slot_idx;
            }
            room.beatmap_id = new_id;
            room.beatmap_md5 = new_md5.clone();
            room.beatmap_name = display_name.clone();
            for slot in &mut room.slots {
                if slot.is_human() && slot.status == crate::multiplayer::match_state::SlotStatus::Ready {
                    slot.status = crate::multiplayer::match_state::SlotStatus::NotReady;
                }
            }
            room.set_all_bots_ready();
            room.apply_freemod_constraints();
            Some((room.to_wire(), room.mode))
        } else {
            None
        };
        if let (Some(ref mut p), Some((ref w, _))) = (&mut s.player, &wire) {
            p.queue.extend_from_slice(&packets::update_match(w, true));
        }
        (
            wire.is_some(),
            (new_id > 0).then_some((new_id as i64, mode)),
            (!new_md5.is_empty()).then_some((new_md5, new_id, display_name.clone())),
        )
    };

    if !wire_out {
        return Err("No active multiplayer room.".to_string());
    }
    if let Some((bmap_id, m)) = prefetch_mimic {
        crate::multiplayer::mimic::spawn_prefetch_mimic_scores(state.clone(), bmap_id, m);
    }
    if let Some((md5, bmap_id, bmap_name)) = prefetch_osu {
        crate::handlers::cho::spawn_prefetch_beatmap_osu(state.clone(), md5, bmap_id, bmap_name);
    }

    Ok(format!(
        "{} picked: {} ({:.2}★ {})",
        picker_name, display_name, bmap.difficultyrating, status_lbl
    ))
}

async fn handle_rotate(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    if args.is_empty() || args[0].eq_ignore_ascii_case("status") {
        let msg = {
            let s = state.read().await;
            let Some(room) = s.active_match.as_ref() else {
                return;
            };
            let turn_name = room
                .slots
                .get(room.rotate_turn_slot)
                .and_then(|sl| {
                    if let Some(b) = &sl.bot {
                        Some(b.profile.name.clone())
                    } else if sl.is_human() {
                        s.player.as_ref().map(|p| p.name.clone())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| "Host".to_string());
            let range_str = match room.rotate_sr_range {
                Some((lo, hi)) => format!("{:.2}–{:.2}★", lo, hi),
                None => "Auto (±0.5★)".to_string(),
            };
            format!(
                "Host Rotate: {} | Turn: Slot {} ({}) | SR: {}",
                if room.host_rotate { "ON" } else { "OFF" },
                room.rotate_turn_slot + 1,
                turn_name,
                range_str
            )
        };
        banchobot::reply(&state, target, &msg).await;
        return;
    }

    let first = args[0].to_ascii_lowercase();
    if first == "off" || first == "disable" {
        let mut s = state.write().await;
        if let Some(ref mut room) = s.active_match {
            room.host_rotate = false;
            room.rotate_sr_range = None;
        }
        drop(s);
        banchobot::reply(&state, target, "Host Rotate disabled.").await;
        return;
    }

    let sr_args = if first == "on" || first == "enable" { &args[1..] } else { args };
    let parsed_range = parse_sr_range_args(sr_args);
    if !sr_args.is_empty() && parsed_range.is_none() {
        banchobot::reply(&state, target, "Usage: !mp rotate <on|off|status> [min-max | min max | center]").await;
        return;
    }

    {
        let mut s = state.write().await;
        if let Some(ref mut room) = s.active_match {
            room.host_rotate = true;
            room.rotate_sr_range = parsed_range;
            if !room.slots.get(room.rotate_turn_slot).is_some_and(|sl| sl.is_occupied()) {
                room.rotate_turn_slot = 0;
            }
        }
    }

    let range_note = match parsed_range {
        Some((lo, hi)) => format!("{:.2}–{:.2}★", lo, hi),
        None => "auto SR (±0.5★)".to_string(),
    };
    banchobot::reply(
        &state,
        target,
        &format!(
            "Host Rotate ON ({}). Bots will pick Ranked/Loved maps on their turn (!mp reroll / !mp skiphost).",
            range_note
        ),
    )
    .await;
}

async fn handle_reroll(state: Arc<RwLock<AppState>>, target: &str, args: &[&str]) {
    let sr_override = parse_sr_range_args(args);
    if !args.is_empty() && sr_override.is_none() {
        banchobot::reply(&state, target, "Usage: !mp reroll [min-max | min max | center]").await;
        return;
    }

    let slot_idx = {
        let s = state.read().await;
        let Some(room) = s.active_match.as_ref() else {
            return;
        };
        if room.slots.get(room.rotate_turn_slot).is_some_and(|sl| sl.is_bot()) {
            room.rotate_turn_slot
        } else {
            room.slots.iter().position(|sl| sl.is_bot()).unwrap_or(0)
        }
    };

    match bot_pick_random_map(&state, slot_idx, sr_override).await {
        Ok(msg) => banchobot::reply(&state, target, &msg).await,
        Err(err) => banchobot::reply(&state, target, &err).await,
    }
}

async fn handle_skiphost(state: Arc<RwLock<AppState>>, target: &str) {
    let (next_slot, is_bot, player_name) = {
        let mut s = state.write().await;
        let pname = s.player.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Player".to_string());
        let pid = s.player.as_ref().map(|p| p.userid).unwrap_or(2);
        let (next, is_bot, wire_opt) = if let Some(ref mut room) = s.active_match {
            let next = room.advance_host_rotate();
            if let Some(bot) = room.slots.get(next).and_then(|sl| sl.bot.as_ref()) {
                room.host_id = bot.profile.userid;
                (next, true, None)
            } else {
                room.host_id = pid;
                (next, false, Some(room.to_wire()))
            }
        } else {
            return;
        };
        if let (Some(ref mut p), Some(wire)) = (&mut s.player, wire_opt) {
            p.queue.extend_from_slice(&packets::match_transfer_host());
            p.queue.extend_from_slice(&packets::update_match(&wire, true));
        }
        (next, is_bot, pname)
    };

    if is_bot {
        match bot_pick_random_map(&state, next_slot, None).await {
            Ok(msg) => banchobot::reply(&state, target, &format!("[Host Rotate] {}", msg)).await,
            Err(err) => banchobot::reply(&state, target, &format!("[Host Rotate] {}", err)).await,
        }
    } else {
        banchobot::reply(&state, target, &format!("[Host Rotate] It's your turn to pick a map, {}!", player_name)).await;
    }
}

async fn handle_takehost(state: Arc<RwLock<AppState>>, target: &str) {
    let player_name = {
        let mut s = state.write().await;
        let pid = s.player.as_ref().map(|p| p.userid).unwrap_or(2);
        let pname = s.player.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| "Player".to_string());
        let wire_opt = s.active_match.as_mut().map(|room| {
            room.host_id = pid;
            room.rotate_turn_slot = room.find_human_slot(pid).unwrap_or(0);
            room.to_wire()
        });
        if let (Some(ref mut p), Some(wire)) = (&mut s.player, wire_opt) {
            p.queue.extend_from_slice(&packets::match_transfer_host());
            p.queue.extend_from_slice(&packets::update_match(&wire, true));
        }
        pname
    };
    banchobot::reply(&state, target, &format!("Host returned to {}.", player_name)).await;
}

async fn handle_start(state: Arc<RwLock<AppState>>, player_name: &str, target: &str) {
    let already_running = {
        let s = state.read().await;
        s.active_match.as_ref().is_some_and(|r| r.in_progress)
    };
    if already_running {
        banchobot::reply(&state, target, "Match is already in progress.").await;
        return;
    }
    crate::handlers::cho::start_active_match(&state, player_name).await;
}

async fn handle_status(state: Arc<RwLock<AppState>>, target: &str) {
    let lines = {
        let s = state.read().await;
        let Some(room) = s.active_match.as_ref() else {
            return;
        };
        let mut out = Vec::new();
        let rot = if room.host_rotate {
            match room.rotate_sr_range {
                Some((lo, hi)) => format!("ON ({:.2}★–{:.2}★, turn slot {})", lo, hi, room.rotate_turn_slot + 1),
                None => format!("ON (auto SR, turn slot {})", room.rotate_turn_slot + 1),
            }
        } else {
            "OFF".to_string()
        };
        out.push(format!("Room: {} | Host Rotate: {}", room.name, rot));
        for (i, slot) in room.slots.iter().enumerate() {
            if let Some(bot) = &slot.bot {
                let desc = match &bot.profile.source {
                    BotSource::Procedural(sk) => {
                        let adapt = if sk.adaptive { ", adaptive" } else { "" };
                        format!("{:.1}★, {:.1}% acc, {}{}", sk.target_sr, sk.accuracy_mean, sk.playstyle.label(), adapt)
                    }
                    BotSource::MimicPlayer { fallback_skill, .. } => {
                        format!("Mimic (~{:.1}★, {:.1}% acc)", fallback_skill.target_sr, fallback_skill.accuracy_mean)
                    }
                    BotSource::PersonalBest => "PB Ghost".to_string(),
                    BotSource::ScoreGhost(_) => "Score Ghost".to_string(),
                    BotSource::ReplayGhost { .. } => "Replay Ghost".to_string(),
                };
                let mods = Mods::from_bits_truncate(room.effective_mods_for_slot(i)).short_name();
                let mod_tag = if mods.is_empty() { String::new() } else { format!(" +{}", mods) };
                out.push(format!("Slot {}: {} ({}{})", i + 1, bot.profile.name, desc, mod_tag));
            }
        }
        out
    };
    for line in lines {
        banchobot::reply(&state, target, &line).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multiplayer::match_state::{MatchRoom, SlotStatus};
    use crate::types::config::Config;
    use crate::types::player::Player;

    async fn setup_room_state(freemods: bool) -> Arc<RwLock<AppState>> {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        db::init_db(&conn).unwrap();
        db::ensure_profile(&conn, "Host").unwrap();
        let mut state = AppState::new(conn, Config::default());
        let mut p = Player::new("Host".to_string());
        p.pp = 4_500;
        p.acc = 98.0;
        state.player = Some(p);

        let mut wire = packets::MatchWire::default();
        wire.name = "Cmd Room".to_string();
        wire.freemods = u8::from(freemods);
        wire.slot_status = [SlotStatus::Open as u8; 16];
        state.active_match = Some(MatchRoom::from_create_wire(1, 2, &wire));
        Arc::new(RwLock::new(state))
    }

    #[tokio::test]
    async fn test_addbot_clamping_sanitization_and_packets() {
        let state = setup_room_state(true).await;

        handle_mp_command(
            state.clone(),
            "Host",
            "#multiplayer",
            &[
                "addbot",
                "custom",
                "SuperLongBotNameWithWayTooManyCharacters1234567890",
                "sr=99.0",
                "acc=12.0",
                "consistency=5.0",
                "choke=-2.0",
                "mods=+HDDTHR",
                "nofail",
            ],
        )
        .await;

        let s = state.read().await;
        let room = s.active_match.as_ref().unwrap();
        let bot = room.slots[1].bot.as_ref().expect("bot in slot 1");
        assert_eq!(bot.profile.name.len(), MAX_BOT_NAME_LEN);
        let BotSource::Procedural(ref sk) = bot.profile.source else { panic!() };
        assert!((sk.target_sr - 15.0).abs() < 1e-6);
        assert!((sk.accuracy_mean - 50.0).abs() < 1e-6);
        assert!((sk.consistency - 1.0).abs() < 1e-6);
        assert!((sk.choke_tendency - 0.0).abs() < 1e-6);
        assert!(!sk.can_fail);
        // DT stripped from FreeMod slot, HD+HR preserved
        assert_eq!(room.slots[1].mods, (Mods::HIDDEN | Mods::HARDROCK).bits());

        let pkts = packets::split_packets(&s.player.as_ref().unwrap().queue);
        assert!(pkts.iter().any(|p| p.id == packets::PacketId::ChoUserPresence as u16));
        assert!(pkts.iter().any(|p| p.id == packets::PacketId::ChoUserStats as u16));
        assert!(pkts.iter().any(|p| p.id == packets::PacketId::ChoUpdateMatch as u16));
    }

    #[tokio::test]
    async fn test_slot_validation_human_protection_and_commands() {
        let state = setup_room_state(true).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "5digit", "Alpha"]).await;

        // Human slot (1) is protected from removebot, botskill, botmods, team
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["removebot", "1"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["botskill", "1", "8.0"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["botmods", "1", "+HD"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["team", "1", "red"]).await;
        // Out of range slots are rejected cleanly
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["removebot", "0"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["removebot", "17"]).await;

        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            assert!(room.slots[0].is_human());
            assert!(room.slots[1].is_bot());
        }

        // Valid mutations on slot 2 (1-based)
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["botskill", "2", "7.5", "99.1"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["botmods", "2", "+HR"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["team", "2", "red"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["seed", "123456789"]).await;

        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            let BotSource::Procedural(ref sk) = room.slots[1].bot.as_ref().unwrap().profile.source else { panic!() };
            assert!((sk.target_sr - 7.5).abs() < 1e-6);
            assert!((sk.accuracy_mean - 99.1).abs() < 1e-6);
            assert_eq!(room.slots[1].mods, Mods::HARDROCK.bits());
            assert_eq!(room.slots[1].team, Team::Red);
            assert_eq!(room.rng_seed_override, Some(123456789));
        }

        // Remove by name
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["removebot", "alpha"]).await;
        assert!(state.read().await.active_match.as_ref().unwrap().slots[1].is_open());
    }

    #[tokio::test]
    async fn test_room_full_and_abort() {
        let state = setup_room_state(false).await;
        // Fill remaining 15 slots
        for _ in 0..15 {
            handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "5digit"]).await;
        }
        // 16th bot should fail gracefully without panicking
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "5digit"]).await;
        assert!(state.read().await.active_match.as_ref().unwrap().find_open_slot().is_none());

        // Abort in-progress match
        {
            let mut s = state.write().await;
            let room = s.active_match.as_mut().unwrap();
            room.in_progress = true;
            room.slots[0].status = SlotStatus::Playing;
            s.player.as_mut().unwrap().clear_queue();
        }
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["abort"]).await;
        let s = state.read().await;
        let room = s.active_match.as_ref().unwrap();
        assert!(!room.in_progress);
        assert_eq!(room.slots[0].status, SlotStatus::NotReady);
        let pkts = packets::split_packets(&s.player.as_ref().unwrap().queue);
        assert!(pkts.iter().any(|p| p.id == packets::PacketId::ChoMatchAbort as u16));
    }

    #[tokio::test]
    async fn test_preset_save_load_delete_and_autobalance() {
        let state = setup_room_state(true).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "custom", "Speedster", "sr=7.2", "acc=98.4", "mods=+HD"]).await;

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["preset", "save", "2", "MySpeed"]).await;
        {
            let s = state.read().await;
            let db_conn = s.db.lock().await;
            let saved = db::get_bot_preset(&db_conn, "MySpeed").unwrap().expect("preset saved");
            assert!((saved.target_sr - 7.2).abs() < 1e-6);
            assert!((saved.acc_mean - 98.4).abs() < 1e-6);
            assert_eq!(saved.preferred_mods, Mods::HIDDEN.bits());
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["preset", "load", "MySpeed"]).await;
        assert!(state.read().await.active_match.as_ref().unwrap().slots[2].is_bot());

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["autobalance"]).await;
        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            let BotSource::Procedural(ref sk1) = room.slots[1].bot.as_ref().unwrap().profile.source else { panic!() };
            let BotSource::Procedural(ref sk2) = room.slots[2].bot.as_ref().unwrap().profile.source else { panic!() };
            assert!(sk2.target_sr > sk1.target_sr, "autobalance should spread bot SRs");
            assert!((sk1.target_sr - 5.1).abs() < 0.5);
            assert!((sk2.target_sr - 5.6).abs() < 0.5);
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["preset", "delete", "MySpeed"]).await;
        {
            let s = state.read().await;
            let db_conn = s.db.lock().await;
            assert!(db::get_bot_preset(&db_conn, "MySpeed").unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn test_fill_command_and_archetype_presets() {
        let state = setup_room_state(true).await;

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["fill", "rival", "4"]).await;
        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            let bot_count = room.slots.iter().filter(|sl| sl.is_bot()).count();
            assert_eq!(bot_count, 4);
            let BotSource::Procedural(ref sk1) = room.slots[1].bot.as_ref().unwrap().profile.source else { panic!() };
            let BotSource::Procedural(ref sk2) = room.slots[2].bot.as_ref().unwrap().profile.source else { panic!() };
            assert!(sk1.adaptive && sk2.adaptive);
            assert_ne!(sk1.playstyle, sk2.playstyle);
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "stream"]).await;
        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            let BotSource::Procedural(ref sk) = room.slots[5].bot.as_ref().unwrap().profile.source else { panic!() };
            assert_eq!(sk.playstyle, Playstyle::Stream);
        }
    }

    #[tokio::test]
    async fn test_host_rotate_reroll_and_skiphost_commands() {
        use crate::types::beatmap::Beatmap;

        let state = setup_room_state(false).await;
        {
            let s = state.read().await;
            let db_conn = s.db.lock().await;
            for (md5, id, approved, sr) in [
                ("unranked_1", 101, 0, 5.2),
                ("ranked_1", 102, 1, 5.2),
                ("loved_1", 103, 4, 5.4),
            ] {
                let mut b = Beatmap::blank();
                b.file_md5 = md5.to_string();
                b.beatmap_id = id;
                b.approved = approved;
                b.mode = 0;
                b.difficultyrating = sr;
                b.artist = "Camellia".to_string();
                b.title = format!("Track {}", id);
                b.version = "Expert".to_string();
                db::insert_beatmap(&db_conn, &b).unwrap();
            }
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["addbot", "5digit"]).await;
        handle_mp_command(state.clone(), "Host", "#multiplayer", &["rotate", "on", "5.0-5.6"]).await;
        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            assert!(room.host_rotate);
            assert_eq!(room.rotate_sr_range, Some((5.0, 5.6)));
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["skiphost"]).await;
        let first_md5 = {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            assert_eq!(room.rotate_turn_slot, 1);
            assert!(room.beatmap_md5 == "ranked_1" || room.beatmap_md5 == "loved_1");
            room.beatmap_md5.clone()
        };

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["reroll"]).await;
        {
            let s = state.read().await;
            let room = s.active_match.as_ref().unwrap();
            assert_ne!(room.beatmap_md5, first_md5);
            assert!(room.beatmap_md5 == "ranked_1" || room.beatmap_md5 == "loved_1");
        }

        handle_mp_command(state.clone(), "Host", "#multiplayer", &["rotate", "off"]).await;
        assert!(!state.read().await.active_match.as_ref().unwrap().host_rotate);
    }
}
