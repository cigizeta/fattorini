//! libtorch's fused AdamW, run as a TorchScript module.
//!
//! A fused AdamW updates the weights and both moments in one pass over each parameter, where an
//! update written in `tch` ops makes about a dozen. On a network with a large transform (a
//! typed-threat one has about 60M weights) the optimizer was half of a training step. `tch` binds no
//! fused optimizer in any version: its generator skips every `_fused_*` and `_foreach_*` op. A C++
//! shim was refused, and an embedded Python interpreter was tried and dropped (2026-12-01): importing
//! `torch` in the process installs Python's autograd engine for every `backward`, Rust's included,
//! which failed on CUDA and crashed the parallel tests. So `fused_adamw.py` is compiled to TorchScript
//! at build time (`build.rs`), embedded here, and run by libtorch alone: no Python at run time.

use std::io::Cursor;

use tch::{CModule, IValue, Kind, Tensor};

/// The compiled module, written by `build.rs` from `fused_adamw.py`.
static COMPILED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fused_adamw.pt"));

/// The hyperparameters of one fused step, as `AdamW` holds them.
#[derive(Clone, Copy)]
pub struct Hyperparameters {
    pub lr: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub weight_decay: f64,
    pub eps: f64,
}

/// One optimizer's tensors and the module that steps them. The parameters and moments are updated in
/// place, so they must never be replaced, only written into (`AdamW::load` copies into them).
pub struct FusedStep {
    /// Parameter names, in the order of every list below; each step's gradients follow it.
    pub order: Vec<String>,
    module: CModule,
    params: Vec<Tensor>,
    exp_avgs: Vec<Tensor>,
    exp_avg_sqs: Vec<Tensor>,
    /// The kernel reads one step tensor a parameter for the bias corrections and never writes it, so
    /// one scalar, set to the step count before each call, is passed for all.
    step_count: Tensor,
}

impl FusedStep {
    /// `order` names each parameter; `params`, `exp_avgs` and `exp_avg_sqs` follow it, all on one
    /// device.
    pub fn new(order: Vec<String>, params: &[&Tensor], exp_avgs: &[&Tensor], exp_avg_sqs: &[&Tensor]) -> FusedStep {
        assert!(!params.is_empty(), "a fused step over no parameters");
        assert!(params.len() == order.len() && exp_avgs.len() == order.len() && exp_avg_sqs.len() == order.len());
        let device = params[0].device();
        for (name, tensor) in order.iter().zip(params) {
            assert_eq!(tensor.device(), device, "parameter {name} is on another device than the rest");
        }
        let module = CModule::load_data(&mut Cursor::new(COMPILED))
            .unwrap_or_else(|error| panic!("the fused AdamW's TorchScript module failed to load: {error}"));
        let handles = |tensors: &[&Tensor]| tensors.iter().map(|tensor| tensor.shallow_clone()).collect();
        FusedStep {
            params: handles(params),
            exp_avgs: handles(exp_avgs),
            exp_avg_sqs: handles(exp_avg_sqs),
            step_count: Tensor::zeros([], (Kind::Float, device)),
            order,
            module,
        }
    }

    /// One AdamW update of every parameter, its gradient in `grads` (in `order`), at step `t`.
    pub fn step(&mut self, grads: &[Tensor], t: i64, hyperparameters: &Hyperparameters) {
        assert_eq!(grads.len(), self.order.len());
        let _ = self.step_count.fill_(t as f64);
        let list = |tensors: &[Tensor]| IValue::TensorList(tensors.iter().map(Tensor::shallow_clone).collect());
        let Hyperparameters { lr, beta1, beta2, weight_decay, eps } = *hyperparameters;
        let arguments = [
            list(&self.params),
            list(grads),
            list(&self.exp_avgs),
            list(&self.exp_avg_sqs),
            IValue::TensorList(self.order.iter().map(|_| self.step_count.shallow_clone()).collect()),
            IValue::Double(lr),
            IValue::Double(beta1),
            IValue::Double(beta2),
            IValue::Double(weight_decay),
            IValue::Double(eps),
        ];
        // Under `no_grad`: the parameters are leaves that require a gradient, written in place.
        tch::no_grad(|| self.module.forward_is(&arguments))
            .unwrap_or_else(|error| panic!("the fused AdamW step failed at step {t}: {error}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::Device;

    #[test]
    fn a_step_writes_the_callers_tensors_in_place() {
        // One parameter of 1s, gradient 1s, zero moments, step 1: m becomes 0.1, v 0.001, and the
        // weight 1 - lr * wd - lr * 1 / (1 + eps), read back through the Rust handles alone.
        let param = Tensor::ones([4], (Kind::Float, Device::Cpu));
        let (m, v) = (param.zeros_like(), param.zeros_like());
        let mut fused = FusedStep::new(vec!["w".to_string()], &[&param], &[&m], &[&v]);
        let hyperparameters = Hyperparameters { lr: 1e-3, beta1: 0.9, beta2: 0.999, weight_decay: 0.01, eps: 1e-8 };
        fused.step(&[param.ones_like()], 1, &hyperparameters);

        let expected = 1.0 - 1e-3 * 0.01 - 1e-3 / (1.0 + 1e-8);
        assert!(param.allclose(&Tensor::full([4], expected, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{param:?}");
        assert!(m.allclose(&Tensor::full([4], 0.1, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{m:?}");
        assert!(v.allclose(&Tensor::full([4], 0.001, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{v:?}");
    }
}
