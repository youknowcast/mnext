use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Gendai,
    Kyu,
    Maruya,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Gendai => "gendai",
            Profile::Kyu => "kyu",
            Profile::Maruya => "maruya",
        }
    }

    pub fn code(self) -> i32 {
        match self {
            Profile::Gendai => 1,
            Profile::Maruya => 2,
            Profile::Kyu => 0,
        }
    }

    pub fn from_code(value: i32) -> Self {
        match value {
            1 => Profile::Gendai,
            2 => Profile::Maruya,
            _ => Profile::Kyu,
        }
    }
}

impl FromStr for Profile {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "gendai" | "現代" => Ok(Profile::Gendai),
            "kyu" | "旧字旧仮名" => Ok(Profile::Kyu),
            "maruya" | "丸谷" | "丸谷式" => Ok(Profile::Maruya),
            other => Err(format!("知らないプロファイル: {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Profile;
    use std::str::FromStr;

    #[test]
    fn names_and_codes_round_trip() {
        for profile in [Profile::Gendai, Profile::Kyu, Profile::Maruya] {
            assert_eq!(Profile::from_str(profile.as_str()), Ok(profile));
            assert_eq!(Profile::from_code(profile.code()), profile);
        }
    }
}
