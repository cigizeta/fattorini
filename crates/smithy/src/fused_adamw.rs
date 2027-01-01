//! libtorch's fused AdamW, called through a small C++ function.
//!
//! A fused AdamW updates the weights and both moments in one pass over each parameter, where an
//! update written in `tch` ops makes about a dozen. On a network with a large transform (a
//! typed-threat one has about 60M weights) the optimizer was half of a training step. `tch` binds no
//! fused optimizer in any version: its generator skips every `_fused_*` and `_foreach_*` op. So
//! `fused_adamw.cpp`, compiled by `build.rs`, makes that one call. TorchScript did it before, compiled
//! at build time by Python, until PyTorch 2.16 removed its front end.

use std::ffi::{c_char, c_void, CStr};

use tch::{Kind, Tensor};

unsafe extern "C" {
    /// `fused_adamw.cpp`'s one function. Every pointer but the result is an `at::Tensor`'s, or a list
    /// of `count` of them. Null on success, else the error's text, valid until this thread's next one.
    fn smithy_fused_adamw(
        params: *const *const c_void,
        grads: *const *const c_void,
        exp_avgs: *const *const c_void,
        exp_avg_sqs: *const *const c_void,
        step_count: *const c_void,
        count: usize,
        lr: f64,
        beta1: f64,
        beta2: f64,
        weight_decay: f64,
        eps: f64,
    ) -> *const c_char;
}

/// The hyperparameters of one fused step, as `AdamW` holds them.
#[derive(Clone, Copy)]
pub struct Hyperparameters {
    pub lr: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub weight_decay: f64,
    pub eps: f64,
}

/// One optimizer's tensors, stepped together. The parameters and moments are updated in place, so they
/// must never be replaced, only written into (`AdamW::load` copies into them).
pub struct FusedStep {
    /// Parameter names, in the order of every list below; each step's gradients follow it.
    pub order: Vec<String>,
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
        let handles = |tensors: &[&Tensor]| tensors.iter().map(|tensor| tensor.shallow_clone()).collect();
        FusedStep {
            params: handles(params),
            exp_avgs: handles(exp_avgs),
            exp_avg_sqs: handles(exp_avg_sqs),
            step_count: Tensor::zeros([], (Kind::Float, device)),
            order,
        }
    }

    /// One AdamW update of every parameter, its gradient in `grads` (in `order`), at step `t`.
    pub fn step(&mut self, grads: &[Tensor], t: i64, hyperparameters: &Hyperparameters) {
        assert_eq!(grads.len(), self.order.len());
        let _ = self.step_count.fill_(t as f64);
        let pointers = |tensors: &[Tensor]| -> Vec<*const c_void> { tensors.iter().map(|tensor| tensor.as_ptr().cast()).collect() };
        let (params, grads) = (pointers(&self.params), pointers(grads));
        let (exp_avgs, exp_avg_sqs) = (pointers(&self.exp_avgs), pointers(&self.exp_avg_sqs));
        let Hyperparameters { lr, beta1, beta2, weight_decay, eps } = *hyperparameters;
        // Under `no_grad`: the parameters are leaves that require a gradient, written in place.
        let error = tch::no_grad(|| {
            // SAFETY: each list holds `order.len()` pointers (`new` and the assertion above), each to
            // the `at::Tensor` of a `Tensor` that outlives the call; the function keeps none of them
            // and lets no exception out.
            unsafe {
                smithy_fused_adamw(
                    params.as_ptr(), grads.as_ptr(), exp_avgs.as_ptr(), exp_avg_sqs.as_ptr(), self.step_count.as_ptr().cast(),
                    self.order.len(), lr, beta1, beta2, weight_decay, eps,
                )
            }
        });
        if !error.is_null() {
            // SAFETY: not null, so the NUL-terminated text of this thread's last error, read at once.
            let error = unsafe { CStr::from_ptr(error) }.to_string_lossy();
            panic!("the fused AdamW step failed at step {t}: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::{CModule, Device, IValue};

    /// The TorchScript module this C++ call replaces, written by `build.rs` from `fused_adamw.py`.
    static COMPILED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fused_adamw.pt"));

    const HYPERPARAMETERS: Hyperparameters = Hyperparameters { lr: 1e-3, beta1: 0.9, beta2: 0.999, weight_decay: 0.01, eps: 1e-8 };

    #[test]
    fn a_step_writes_the_callers_tensors_in_place() {
        // One parameter of 1s, gradient 1s, zero moments, step 1: m becomes 0.1, v 0.001, and the
        // weight 1 - lr * wd - lr * 1 / (1 + eps), read back through the Rust handles alone.
        let param = Tensor::ones([4], (Kind::Float, Device::Cpu));
        let (m, v) = (param.zeros_like(), param.zeros_like());
        let mut fused = FusedStep::new(vec!["w".to_string()], &[&param], &[&m], &[&v]);
        fused.step(&[param.ones_like()], 1, &HYPERPARAMETERS);

        let expected = 1.0 - 1e-3 * 0.01 - 1e-3 / (1.0 + 1e-8);
        assert!(param.allclose(&Tensor::full([4], expected, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{param:?}");
        assert!(m.allclose(&Tensor::full([4], 0.1, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{m:?}");
        assert!(v.allclose(&Tensor::full([4], 0.001, (Kind::Float, Device::Cpu)), 1e-6, 1e-7, false), "{v:?}");
    }

    #[test]
    #[should_panic(expected = "the fused AdamW step failed at step 1")]
    fn an_error_of_libtorch_is_a_panic_with_its_text() {
        // Integer weights, which the kernel refuses: libtorch throws, and the text comes back. Not a
        // gradient of another shape, which the CPU kernel might read past its end unchecked.
        let param = Tensor::ones([4], (Kind::Int64, Device::Cpu));
        let (m, v) = (param.zeros_like(), param.zeros_like());
        let mut fused = FusedStep::new(vec!["w".to_string()], &[&param], &[&m], &[&v]);
        fused.step(&[param.ones_like()], 1, &HYPERPARAMETERS);
    }

    #[test]
    fn the_cpp_call_equals_the_torchscript_module_bit_for_bit() {
        // The same operation reached by two ways: from the same weights, with the same random
        // gradients and a rate that changes at every step, weights and moments must stay identical.
        tch::manual_seed(20270101);
        let shapes: [&[i64]; 3] = [&[3, 4], &[129], &[2, 5, 7]];
        let random = || -> Vec<Tensor> { shapes.iter().map(|&shape| Tensor::randn(shape, (Kind::Float, Device::Cpu))).collect() };
        let copies = |tensors: &[Tensor]| -> Vec<Tensor> { tensors.iter().map(Tensor::copy).collect() };
        let zeros = |tensors: &[Tensor]| -> Vec<Tensor> { tensors.iter().map(Tensor::zeros_like).collect() };

        let old = random();
        let (old_m, old_v) = (zeros(&old), zeros(&old));
        let new = copies(&old);
        let (new_m, new_v) = (zeros(&new), zeros(&new));

        let module = CModule::load_data(&mut std::io::Cursor::new(COMPILED)).expect("the TorchScript module loads");
        let order: Vec<String> = (0..shapes.len()).map(|i| format!("w{i}")).collect();
        let references = |tensors: &[Tensor]| -> Vec<Tensor> { tensors.iter().map(Tensor::shallow_clone).collect() };
        let (params, m, v): (Vec<&Tensor>, Vec<&Tensor>, Vec<&Tensor>) = (new.iter().collect(), new_m.iter().collect(), new_v.iter().collect());
        let mut fused = FusedStep::new(order, &params, &m, &v);

        for t in 1..=20 {
            let grads = random();
            let hyperparameters = Hyperparameters { lr: 0.05 / t as f64, ..HYPERPARAMETERS };
            fused.step(&grads, t, &hyperparameters);

            let steps = shapes.iter().map(|_| Tensor::full([], t as f64, (Kind::Float, Device::Cpu))).collect();
            let arguments = [
                IValue::TensorList(references(&old)),
                IValue::TensorList(references(&grads)),
                IValue::TensorList(references(&old_m)),
                IValue::TensorList(references(&old_v)),
                IValue::TensorList(steps),
                IValue::Double(hyperparameters.lr),
                IValue::Double(hyperparameters.beta1),
                IValue::Double(hyperparameters.beta2),
                IValue::Double(hyperparameters.weight_decay),
                IValue::Double(hyperparameters.eps),
            ];
            tch::no_grad(|| module.forward_is(&arguments)).expect("the TorchScript step runs");

            for i in 0..shapes.len() {
                assert!(new[i].equal(&old[i]), "step {t}, weights {i}");
                assert!(new_m[i].equal(&old_m[i]), "step {t}, m {i}");
                assert!(new_v[i].equal(&old_v[i]), "step {t}, v {i}");
            }
        }
    }
}
