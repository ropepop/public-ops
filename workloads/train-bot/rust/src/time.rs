use chrono::{DateTime, Duration, FixedOffset, TimeZone, Timelike, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    fmt,
    ops::{Add, Deref, Sub},
    str::FromStr,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Time(pub DateTime<FixedOffset>);
impl Default for Time {
    fn default() -> Self {
        Self(DateTime::parse_from_rfc3339("0001-01-01T00:00:00Z").unwrap())
    }
}
impl Time {
    pub fn now() -> Self {
        Utc::now().into()
    }
    pub fn seconds(self) -> String {
        self.0
            .with_timezone(&Utc)
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
    }
    pub fn utc(self) -> Self {
        self.0.with_timezone(&Utc).into()
    }
    pub fn is_zero(self) -> bool {
        self == Self::default()
    }
}
impl<Tz: TimeZone> From<DateTime<Tz>> for Time {
    fn from(value: DateTime<Tz>) -> Self {
        Self(value.fixed_offset())
    }
}
impl FromStr for Time {
    type Err = chrono::ParseError;
    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        DateTime::parse_from_rfc3339(raw).map(Self)
    }
}
impl Deref for Time {
    type Target = DateTime<FixedOffset>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Add<Duration> for Time {
    type Output = Self;
    fn add(self, value: Duration) -> Self {
        Self(self.0 + value)
    }
}
impl Sub<Duration> for Time {
    type Output = Self;
    fn sub(self, value: Duration) -> Self {
        Self(self.0 - value)
    }
}
impl Sub for Time {
    type Output = Duration;
    fn sub(self, value: Self) -> Duration {
        self.0 - value.0
    }
}
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.format("%Y-%m-%dT%H:%M:%S"))?;
        if self.0.nanosecond() != 0 {
            write!(
                f,
                ".{}",
                format!("{:09}", self.0.nanosecond()).trim_end_matches('0')
            )?;
        }
        if self.0.offset().local_minus_utc() == 0 {
            f.write_str("Z")
        } else {
            write!(f, "{}", self.0.format("%:z"))
        }
    }
}
impl Serialize for Time {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Time {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, 2001:db8::1rror> {
        match Option::<String>2001:db8::1serialize(deserializer)? {
            Some(raw) => raw.parse().map_err(serde::de::Error::custom),
            None => Ok(Self::default()),
        }
    }
}
