//! Independent, documented heuristics for bufferbloat grading and service fitness.
//!
//! Speed Network Watch's own thresholds (not copied from proprietary code). Core returns enum codes
//! so the UI translates reasons into Indonesian or English without touching math.

#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BufferbloatGrade {
    A,
    B,
    C,
    D,
    F,
}

/// Grade from added latency under load (`loaded_latency_ms - idle_latency_ms`), clamped at 0 ms.
/// A: <=5 ms, B: <=15 ms, C: <=30 ms, D: <=60 ms, F: >60 ms.
pub fn bufferbloat_grade(idle_latency_ms: f64, loaded_latency_ms: f64) -> BufferbloatGrade {
    let delta = (loaded_latency_ms - idle_latency_ms).max(0.0);
    if delta <= 5.0 {
        BufferbloatGrade::A
    } else if delta <= 15.0 {
        BufferbloatGrade::B
    } else if delta <= 30.0 {
        BufferbloatGrade::C
    } else if delta <= 60.0 {
        BufferbloatGrade::D
    } else {
        BufferbloatGrade::F
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Excellent,
    Good,
    Fair,
    Poor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    Streaming4k,
    Gaming,
    VideoCall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasonCode {
    LowBandwidth,
    HighLatency,
    HighJitter,
    PacketLoss,
    Ok,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceVerdict {
    pub service: ServiceKind,
    pub rating: Rating,
    pub reasons: Vec<ReasonCode>,
}

#[derive(Debug, Clone, Copy)]
pub struct QualityInputs {
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub loss_percent: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
}

pub fn evaluate_services(input: QualityInputs) -> Vec<ServiceVerdict> {
    vec![
        rate_streaming(input),
        rate_gaming(input),
        rate_video_call(input),
    ]
}

fn worst_rating(a: Rating, b: Rating) -> Rating {
    use Rating::*;
    fn rank(r: Rating) -> u8 {
        match r {
            Excellent => 0,
            Good => 1,
            Fair => 2,
            Poor => 3,
        }
    }
    if rank(a) >= rank(b) {
        a
    } else {
        b
    }
}

fn rate_streaming(i: QualityInputs) -> ServiceVerdict {
    let mut reasons = Vec::new();
    let mut rating = Rating::Excellent;
    if i.download_mbps < 15.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::LowBandwidth);
    } else if i.download_mbps < 25.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::LowBandwidth);
    }
    if i.loss_percent >= 3.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::PacketLoss);
    } else if i.loss_percent >= 1.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::PacketLoss);
    }
    if reasons.is_empty() {
        reasons.push(ReasonCode::Ok);
    }
    ServiceVerdict {
        service: ServiceKind::Streaming4k,
        rating,
        reasons,
    }
}

fn rate_gaming(i: QualityInputs) -> ServiceVerdict {
    let mut reasons = Vec::new();
    let mut rating = Rating::Excellent;
    if i.ping_ms > 100.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::HighLatency);
    } else if i.ping_ms > 50.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::HighLatency);
    }
    if i.jitter_ms > 25.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::HighJitter);
    } else if i.jitter_ms > 10.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::HighJitter);
    }
    if i.loss_percent >= 2.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::PacketLoss);
    } else if i.loss_percent >= 0.5 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::PacketLoss);
    }
    if reasons.is_empty() {
        reasons.push(ReasonCode::Ok);
    }
    ServiceVerdict {
        service: ServiceKind::Gaming,
        rating,
        reasons,
    }
}

fn rate_video_call(i: QualityInputs) -> ServiceVerdict {
    let mut reasons = Vec::new();
    let mut rating = Rating::Excellent;
    if i.upload_mbps < 1.5 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::LowBandwidth);
    } else if i.upload_mbps < 3.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::LowBandwidth);
    }
    if i.ping_ms > 200.0 {
        rating = worst_rating(rating, Rating::Poor);
        reasons.push(ReasonCode::HighLatency);
    } else if i.ping_ms > 120.0 {
        rating = worst_rating(rating, Rating::Fair);
        reasons.push(ReasonCode::HighLatency);
    }
    if i.jitter_ms > 40.0 || i.loss_percent >= 3.0 {
        rating = worst_rating(rating, Rating::Poor);
        if i.jitter_ms > 40.0 {
            reasons.push(ReasonCode::HighJitter);
        }
        if i.loss_percent >= 3.0 {
            reasons.push(ReasonCode::PacketLoss);
        }
    } else if i.jitter_ms > 20.0 || i.loss_percent >= 1.0 {
        rating = worst_rating(rating, Rating::Fair);
        if i.jitter_ms > 20.0 {
            reasons.push(ReasonCode::HighJitter);
        }
        if i.loss_percent >= 1.0 {
            reasons.push(ReasonCode::PacketLoss);
        }
    }
    if reasons.is_empty() {
        reasons.push(ReasonCode::Ok);
    }
    ServiceVerdict {
        service: ServiceKind::VideoCall,
        rating,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bufferbloat_boundaries_and_negative_delta() {
        assert_eq!(bufferbloat_grade(20.0, 25.0), BufferbloatGrade::A);
        assert_eq!(bufferbloat_grade(20.0, 26.0), BufferbloatGrade::B);
        assert_eq!(bufferbloat_grade(20.0, 36.0), BufferbloatGrade::C);
        assert_eq!(bufferbloat_grade(20.0, 51.0), BufferbloatGrade::D);
        assert_eq!(bufferbloat_grade(20.0, 81.0), BufferbloatGrade::F);
        // Loaded lower than idle never produces a negative penalty.
        assert_eq!(bufferbloat_grade(20.0, 5.0), BufferbloatGrade::A);
    }

    #[test]
    fn verdict_reasons_translate_via_codes() {
        let verdicts = evaluate_services(QualityInputs {
            ping_ms: 120.0,
            jitter_ms: 35.0,
            loss_percent: 4.0,
            download_mbps: 50.0,
            upload_mbps: 1.0,
        });
        assert_eq!(verdicts.len(), 3);
        let gaming = &verdicts[1];
        assert_eq!(gaming.rating, Rating::Poor);
        assert!(gaming.reasons.contains(&ReasonCode::HighLatency));
        assert!(!gaming.reasons.contains(&ReasonCode::Ok));
    }
}
