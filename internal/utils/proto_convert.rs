use chrono::{DateTime, Utc};
use prost_types::Timestamp;

/// Convert a chrono DateTime to a protobuf Timestamp.
pub fn to_proto_ts(dt: DateTime<Utc>) -> Option<Timestamp> {
    Some(Timestamp {
        seconds: dt.timestamp(),
        nanos: dt.timestamp_subsec_nanos() as i32,
    })
}

/// Convert an optional chrono DateTime to a protobuf Timestamp.
#[allow(dead_code)]
pub fn opt_ts(dt: &Option<DateTime<Utc>>) -> Option<Timestamp> {
    dt.map(|d| Timestamp {
        seconds: d.timestamp(),
        nanos: d.timestamp_subsec_nanos() as i32,
    })
}
