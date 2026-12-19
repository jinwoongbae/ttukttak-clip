//! Times as people read them.

/// 01:02:03:15 (hours, minutes, seconds, frame).
pub fn timecode(t: f64, fps: f64) -> String {
    let fps_i = fps.round().max(1.0) as i64;
    let total = (t.max(0.0) * fps).round() as i64;
    let f = total % fps_i;
    let s = total / fps_i;
    format!("{:02}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, f)
}

/// 1:05 or 1:02:05, for lengths.
pub fn short(t: f64) -> String {
    let s = t.max(0.0).round() as i64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Seconds with a tenth: "2.5초".
pub fn secs(t: f64) -> String {
    let r = (t * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{}초", r as i64) } else { format!("{r:.1}초") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(timecode(61.5, 30.0), "00:01:01:15");
        assert_eq!(short(3725.0), "1:02:05");
        assert_eq!(short(65.0), "1:05");
        assert_eq!(secs(2.5), "2.5초");
        assert_eq!(secs(3.0), "3초");
    }
}
