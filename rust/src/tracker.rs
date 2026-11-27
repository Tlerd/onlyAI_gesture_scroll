use std::error::Error;
use std::path::Path;
use std::time::Instant;

use ort::environment::Environment;
use ort::logging::LogLevel;
use ort::session::Session;
use ort::value::Tensor;

use crate::landmark::{
    LANDMARK_INPUT_SIZE, landmarks_to_roi, unproject_landmarks, warp_roi_to_224,
};
use crate::palm::{
    Anchor, DETECTOR_INPUT_SIZE, HandRoi, decode_and_nms, generate_palm_anchors, palm_to_roi,
    prepare_detector_input,
};
use crate::types::Landmark;

pub struct TrackOutput {
    pub landmarks: Option<[Landmark; 21]>,
    pub raw_landmarks: Option<[[f32; 3]; 21]>,
    pub presence: f32,
    pub ms_detect: f64,
    pub ms_landmark: f64,
}

struct LandmarkerOutput {
    landmarks: [[f32; 3]; 21],
    presence: f32,
    ms_landmark: f64,
}

pub struct HandTracker {
    detector: Session,
    landmarker: Session,
    anchors: Vec<Anchor>,
    det_buf: Vec<f32>,
    lm_buf: Vec<f32>,
    prev_roi: Option<HandRoi>,
    min_score: f32,
}

impl HandTracker {
    pub fn new(
        env: &Environment,
        detector_path: &Path,
        landmarker_path: &Path,
        min_score: f32,
        verbose: bool,
    ) -> Result<Self, Box<dyn Error>> {
        if !detector_path.exists() {
            return Err(format!("Missing palm detector model: {}", detector_path.display()).into());
        }
        if !landmarker_path.exists() {
            return Err(
                format!("Missing hand landmark model: {}", landmarker_path.display()).into(),
            );
        }

        let log_level = if verbose {
            LogLevel::Warning
        } else {
            LogLevel::Error
        };
        let detector = Session::builder(env)?
            .with_log_level(log_level)?
            .commit_from_file(detector_path)?;
        let landmarker = Session::builder(env)?
            .with_log_level(log_level)?
            .commit_from_file(landmarker_path)?;

        Ok(Self {
            detector,
            landmarker,
            anchors: generate_palm_anchors(),
            det_buf: Vec::with_capacity(DETECTOR_INPUT_SIZE * DETECTOR_INPUT_SIZE * 3),
            lm_buf: Vec::with_capacity(LANDMARK_INPUT_SIZE * LANDMARK_INPUT_SIZE * 3),
            prev_roi: None,
            min_score,
        })
    }

    pub fn reset(&mut self) {
        self.prev_roi = None;
    }

    fn run_detector(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
    ) -> Result<(Option<HandRoi>, f64), Box<dyn Error>> {
        let t0 = Instant::now();
        let lb = prepare_detector_input(rgb, width, height, &mut self.det_buf);
        let input_tensor = Tensor::from_array((
            [1usize, DETECTOR_INPUT_SIZE, DETECTOR_INPUT_SIZE, 3],
            self.det_buf.clone().into_boxed_slice(),
        ))?;
        let outputs = self.detector.run(ort::inputs![input_tensor])?;
        let (_, regs) = outputs["Identity"].try_extract_tensor::<f32>()?;
        let (_, scores) = outputs["Identity_1"].try_extract_tensor::<f32>()?;
        let roi = decode_and_nms(regs, scores, &self.anchors, &lb, self.min_score)
            .map(|det| palm_to_roi(&det, width as f32, height as f32));
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok((roi, ms))
    }

    fn run_landmarker(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
        roi: &HandRoi,
    ) -> Result<LandmarkerOutput, Box<dyn Error>> {
        let t0 = Instant::now();
        warp_roi_to_224(rgb, width, height, roi, &mut self.lm_buf);
        let input_tensor = Tensor::from_array((
            [1usize, LANDMARK_INPUT_SIZE, LANDMARK_INPUT_SIZE, 3],
            self.lm_buf.clone().into_boxed_slice(),
        ))?;
        let outputs = self.landmarker.run(ort::inputs![input_tensor])?;
        let (_, raw_lm) = outputs["Identity"].try_extract_tensor::<f32>()?;
        let (_, raw_pres) = outputs["Identity_1"].try_extract_tensor::<f32>()?;
        let presence = raw_pres[0];
        let landmarks = unproject_landmarks(raw_lm, roi, width as f32, height as f32);
        let ms_landmark = t0.elapsed().as_secs_f64() * 1000.0;
        Ok(LandmarkerOutput {
            landmarks,
            presence,
            ms_landmark,
        })
    }

    pub fn process_frame(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
    ) -> Result<TrackOutput, Box<dyn Error>> {
        let mut ms_detect = 0.0;
        let roi = match self.prev_roi {
            Some(r) => r,
            None => {
                let (det_roi, dt) = self.run_detector(rgb, width, height)?;
                ms_detect = dt;
                match det_roi {
                    Some(r) => r,
                    None => {
                        return Ok(TrackOutput {
                            landmarks: None,
                            raw_landmarks: None,
                            presence: 0.0,
                            ms_detect,
                            ms_landmark: 0.0,
                        });
                    }
                }
            }
        };

        let lm_out = self.run_landmarker(rgb, width, height, &roi)?;
        if lm_out.presence < 0.5 {
            self.prev_roi = None;
            return Ok(TrackOutput {
                landmarks: None,
                raw_landmarks: None,
                presence: lm_out.presence,
                ms_detect,
                ms_landmark: lm_out.ms_landmark,
            });
        }

        self.prev_roi = Some(landmarks_to_roi(
            &lm_out.landmarks,
            width as f32,
            height as f32,
        ));
        let converted: [Landmark; 21] = std::array::from_fn(|i| {
            let p = lm_out.landmarks[i];
            Landmark::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
        });
        Ok(TrackOutput {
            landmarks: Some(converted),
            raw_landmarks: Some(lm_out.landmarks),
            presence: lm_out.presence,
            ms_detect,
            ms_landmark: lm_out.ms_landmark,
        })
    }
}
