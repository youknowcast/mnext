use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Gendai,
    Kyu,
    Maruya,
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
