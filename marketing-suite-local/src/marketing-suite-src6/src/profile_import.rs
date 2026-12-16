use super::{base_profiles, read_dyn_profiles, save_dyn_profiles, Profile, PROFILE_WRITE_LOCK};
use axum::{http::StatusCode, response::IntoResponse, Json};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ProfileRole {
    Crawl,
    Comment,
    Share,
    Review,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ImportRequest {
    rows: Vec<ImportRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImportRow {
    ten_hien_thi: String,
    ma_ho_so: String,
    vai_tro: ProfileRole,
}

fn validate_row(row: ImportRow) -> Option<Profile> {
    let id = row.ma_ho_so.trim().to_ascii_lowercase();
    if id != "main" {
        let digits = id.strip_prefix("acc")?;
        if !(2..=6).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let number: u32 = digits.parse().ok()?;
        if number < 2 || format!("acc{number:02}") != id {
            return None;
        }
    }
    let name = row.ten_hien_thi.trim();
    if name.is_empty()
        || name.chars().count() > 100
        || !name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '.' | '_' | '(' | ')' | ',' | '\u{2019}' | '\''))
    {
        return None;
    }
    Some(Profile {
        dir: format!("/home/ethan/fb-crawler/data/fb-profile-{id}"),
        id,
        name: name.to_string(),
        intended_role: Some(row.vai_tro),
    })
}

pub(super) async fn import_profiles(
    Json(request): Json<ImportRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if request.rows.len() > 100 || request.rows.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Nhập từ 1 đến 100 hồ sơ mỗi lần.".into()));
    }
    let candidates = request.rows.into_iter().enumerate()
        .map(|(index, row)| {
            validate_row(row).ok_or((StatusCode::BAD_REQUEST, format!("Dòng dữ liệu {} có tên hoặc mã hồ sơ không hợp lệ.", index + 1)))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let _guard = PROFILE_WRITE_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let mut saved = read_dyn_profiles()?;
    let mut known: HashSet<String> = base_profiles().into_iter().map(|p| p.id).collect();
    known.extend(saved.iter().map(|p| p.id.clone()));
    let mut added = Vec::new();
    let mut duplicates = Vec::new();
    let mut unavailable = Vec::new();
    for profile in candidates {
        if known.contains(&profile.id) {
            duplicates.push(profile.id);
            continue;
        }
        match Path::new(&profile.dir).symlink_metadata() {
            Ok(_) => {
                // A removed account can have data on disk. Import cannot adopt its session.
                unavailable.push(profile.id);
                continue;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err((StatusCode::INTERNAL_SERVER_ERROR, "Không kiểm tra được thư mục hồ sơ.".into())),
        }
        known.insert(profile.id.clone());
        added.push(profile.id.clone());
        saved.push(profile);
    }
    if !added.is_empty() {
        save_dyn_profiles(&saved)?;
    }
    Ok(Json(serde_json::json!({"added": added, "duplicates": duplicates, "unavailable": unavailable})))
}

pub(super) async fn client_script() -> impl IntoResponse {
    (
        [("content-type", "text/javascript; charset=utf-8")],
        include_str!("../static/profile-import.js"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str) -> ImportRow {
        ImportRow { ten_hien_thi: name.into(), ma_ho_so: id.into(), vai_tro: ProfileRole::Review }
    }

    #[test]
    fn validates_profile_metadata_and_reserved_aliases() {
        assert_eq!(validate_row(row(" ACC42 ", "Hồ sơ (Việt Nam)")).unwrap().id, "acc42");
        for id in ["acc01", "acc0042", "acc٥٥", "acc02/../acc03"] {
            assert!(validate_row(row(id, "Hồ sơ")).is_none());
        }
        assert!(validate_row(row("acc42", "name@example.com | sample")).is_none());
    }

    #[test]
    fn json_with_extra_fields_is_rejected() {
        let body = serde_json::json!({"rows": [{"ten_hien_thi": "Hồ sơ", "ma_ho_so": "acc42",
            "vai_tro": "review", "password": "test-only"}]});
        assert!(serde_json::from_value::<ImportRequest>(body).is_err());
    }
}
