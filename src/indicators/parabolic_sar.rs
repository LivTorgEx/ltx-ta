use std::fmt;

use crate::errors::{Result, TaError};
use crate::{Close, High, Low, Next, Reset};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Parabolic Stop and Reverse (SAR).
///
/// The default acceleration step is 0.02 and the maximum acceleration is 0.2.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Debug, Clone)]
pub struct ParabolicSar {
    step: f64,
    max_acceleration: f64,
    initialized: bool,
    uptrend: bool,
    value: f64,
    extreme_point: f64,
    acceleration: f64,
    previous_close: Option<f64>,
    previous_high: Option<f64>,
    previous_low: Option<f64>,
    previous_previous_high: Option<f64>,
    previous_previous_low: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParabolicSarOutput {
    pub value: f64,
    pub long: Option<f64>,
    pub short: Option<f64>,
    pub uptrend: bool,
    pub next_sar: f64,
    pub extreme_price: f64,
}

impl ParabolicSarOutput {
    fn new(value: f64, uptrend: bool, next_sar: f64, extreme_price: f64) -> Self {
        Self {
            value,
            long: uptrend.then_some(value),
            short: (!uptrend).then_some(value),
            uptrend,
            next_sar,
            extreme_price,
        }
    }
}

impl ParabolicSar {
    pub fn new(step: f64, max_acceleration: f64) -> Result<Self> {
        if !step.is_finite()
            || !max_acceleration.is_finite()
            || step <= 0.0
            || max_acceleration < step
        {
            return Err(TaError::InvalidParameter);
        }
        Ok(Self {
            step,
            max_acceleration,
            initialized: false,
            uptrend: true,
            value: 0.0,
            extreme_point: 0.0,
            acceleration: step,
            previous_close: None,
            previous_high: None,
            previous_low: None,
            previous_previous_high: None,
            previous_previous_low: None,
        })
    }

    pub fn uptrend(&self) -> bool {
        self.uptrend
    }

    fn record_previous<T: High + Low + Close>(&mut self, input: &T) {
        self.previous_previous_high = self.previous_high;
        self.previous_previous_low = self.previous_low;
        self.previous_high = Some(input.high());
        self.previous_low = Some(input.low());
        self.previous_close = Some(input.close());
    }
}

impl<T: High + Low + Close> Next<&T> for ParabolicSar {
    type Output = ParabolicSarOutput;

    fn next(&mut self, input: &T) -> Self::Output {
        if !self.initialized {
            if let (Some(previous_close), Some(previous_high), Some(previous_low)) =
                (self.previous_close, self.previous_high, self.previous_low)
            {
                self.uptrend = input.close() >= previous_close;
                self.value = if self.uptrend {
                    previous_low.min(input.low())
                } else {
                    previous_high.max(input.high())
                };
                self.extreme_point = if self.uptrend {
                    previous_high.max(input.high())
                } else {
                    previous_low.min(input.low())
                };
                self.acceleration = self.step;
                self.initialized = true;
            } else {
                self.value = input.close();
                self.extreme_point = input.close();
            }
            self.record_previous(input);
            return self.output();
        }

        let mut value = self.value + self.acceleration * (self.extreme_point - self.value);
        if self.uptrend {
            if let Some(previous_low) = self.previous_low {
                value = value.min(previous_low);
            }
            if let Some(previous_previous_low) = self.previous_previous_low {
                value = value.min(previous_previous_low);
            }
            if input.low() < value {
                self.uptrend = false;
                value = self.extreme_point;
                self.extreme_point = input.low();
                self.acceleration = self.step;
            } else if input.high() > self.extreme_point {
                self.extreme_point = input.high();
                self.acceleration = (self.acceleration + self.step).min(self.max_acceleration);
            }
        } else {
            if let Some(previous_high) = self.previous_high {
                value = value.max(previous_high);
            }
            if let Some(previous_previous_high) = self.previous_previous_high {
                value = value.max(previous_previous_high);
            }
            if input.high() > value {
                self.uptrend = true;
                value = self.extreme_point;
                self.extreme_point = input.high();
                self.acceleration = self.step;
            } else if input.low() < self.extreme_point {
                self.extreme_point = input.low();
                self.acceleration = (self.acceleration + self.step).min(self.max_acceleration);
            }
        }

        self.value = value;
        self.record_previous(input);
        self.output()
    }
}

impl ParabolicSar {
    fn output(&self) -> ParabolicSarOutput {
        ParabolicSarOutput::new(
            self.value,
            self.uptrend,
            self.value + self.acceleration * (self.extreme_point - self.value),
            self.extreme_point,
        )
    }
}

impl Reset for ParabolicSar {
    fn reset(&mut self) {
        *self = Self::new(self.step, self.max_acceleration)
            .expect("validated Parabolic SAR parameters remain valid");
    }
}

impl Default for ParabolicSar {
    fn default() -> Self {
        Self::new(0.02, 0.2).expect("default Parabolic SAR parameters are valid")
    }
}

impl fmt::Display for ParabolicSar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SAR({}, {})", self.step, self.max_acceleration)
    }
}
