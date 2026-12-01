//! libtorch's fused AdamW, called through the `.fattorini` venv's Python, embedded.
//!
//! A fused AdamW updates the weights and both moments in one pass over each parameter, where
//! `AdamW`'s in-place step makes about a dozen. On a network with a large transform (a typed-threat
//! one has about 60M weights) the optimizer was half of a training step. `tch` binds no fused
//! optimizer in any version: its generator skips every `_fused_*` and `_foreach_*` op. A C++ shim
//! was refused, so the one call goes through Python, on the same tensors, without copies: smithy
//! already runs on the venv's libtorch (the launchers put its `torch/lib` on PATH), so the
//! interpreter's `torch` and `tch` share one libtorch in the process.
//!
//! The interpreter needs, at run time, the base Python's DLL on PATH, `PYTHONHOME` and the venv's
//! `site-packages` on `PYTHONPATH`: `bin/smithy` and `.cargo/config.toml`'s runner set all three.

use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};
use tch::{Kind, Tensor};

/// The Python side. `_fused_adamw_` updates `params`, `exp_avgs` and `exp_avg_sqs` in place and
/// only reads `steps`. `max_exp_avg_sqs` is empty: no amsgrad. Under `no_grad`, since the
/// parameters are leaves that require a gradient.
const SOURCE: &std::ffi::CStr = c"
import torch

def step(params, grads, exp_avgs, exp_avg_sqs, steps, lr, beta1, beta2, weight_decay, eps):
    with torch.no_grad():
        torch._fused_adamw_(
            params, grads, exp_avgs, exp_avg_sqs, [], steps,
            lr=lr, beta1=beta1, beta2=beta2, weight_decay=weight_decay, eps=eps,
            amsgrad=False, maximize=False,
        )
";

/// The module holding `step`, loaded once a process. Loading it imports `torch`, which
/// `pyobject_wrap` needs before any tensor crosses.
fn module(py: Python<'_>) -> Bound<'_, PyModule> {
    static MODULE: pyo3::sync::PyOnceLock<Py<PyModule>> = pyo3::sync::PyOnceLock::new();
    MODULE
        .get_or_init(py, || {
            PyModule::from_code(py, SOURCE, c"fattorini_fused_adamw.py", c"fattorini_fused_adamw")
                .unwrap_or_else(|error| panic!("the fused AdamW's Python module failed to load: {error}"))
                .unbind()
        })
        .bind(py)
        .clone()
}

/// `tensor` as a `torch.Tensor` on the same storage: what Python writes, Rust sees.
fn to_python<'py>(py: Python<'py>, tensor: &Tensor) -> Bound<'py, PyAny> {
    let _ = module(py);
    let pointer = tensor.pyobject_wrap().unwrap_or_else(|error| panic!("a tensor could not be handed to Python: {error}"));
    // `pyobject_wrap` returns a new reference, which the `Bound` now owns.
    unsafe { Bound::from_owned_ptr(py, pointer as *mut pyo3::ffi::PyObject) }
}

fn list<'py>(py: Python<'py>, tensors: &[&Tensor]) -> Bound<'py, PyList> {
    PyList::new(py, tensors.iter().map(|tensor| to_python(py, tensor)))
        .unwrap_or_else(|error| panic!("a list of tensors could not be made in Python: {error}"))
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

/// One optimizer's tensors, handed to Python once: the parameters and both moments, which every step
/// updates in place, so the same Python objects serve every step. The tensors must never be replaced,
/// only written in place (`AdamW::load` copies into them).
pub struct FusedStep {
    /// Parameter names, in the order of every list below; each step's gradients follow it.
    pub order: Vec<String>,
    params: Py<PyList>,
    exp_avgs: Py<PyList>,
    exp_avg_sqs: Py<PyList>,
    /// The same scalar tensor once a parameter: the kernel reads its value for the bias corrections
    /// and never writes it, so one tensor, set to the step count before each call, serves all.
    steps: Py<PyList>,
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
        let step_count = Tensor::zeros([], (Kind::Float, device));
        Python::attach(|py| FusedStep {
            params: list(py, params).unbind(),
            exp_avgs: list(py, exp_avgs).unbind(),
            exp_avg_sqs: list(py, exp_avg_sqs).unbind(),
            steps: list(py, &vec![&step_count; order.len()]).unbind(),
            order,
            step_count,
        })
    }

    /// One AdamW update of every parameter, its gradient in `grads` (in `order`), at step `t`.
    pub fn step(&mut self, grads: &[Tensor], t: i64, hyperparameters: &Hyperparameters) {
        assert_eq!(grads.len(), self.order.len());
        let _ = self.step_count.fill_(t as f64);
        let Hyperparameters { lr, beta1, beta2, weight_decay, eps } = *hyperparameters;
        Python::attach(|py| {
            let grads: Vec<&Tensor> = grads.iter().collect();
            let arguments = (
                self.params.bind(py),
                list(py, &grads),
                self.exp_avgs.bind(py),
                self.exp_avg_sqs.bind(py),
                self.steps.bind(py),
                lr,
                beta1,
                beta2,
                weight_decay,
                eps,
            );
            module(py)
                .getattr("step")
                .and_then(|step| step.call1(arguments))
                .unwrap_or_else(|error| panic!("the fused AdamW step failed at step {t}: {error}"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::{Device, Kind};

    #[test]
    fn the_embedded_python_finds_the_venvs_torch() {
        Python::attach(|py| {
            let _ = module(py);
            let version: String = py.import("torch").unwrap().getattr("__version__").unwrap().extract().unwrap();
            assert!(version.starts_with("2.11"), "torch {version}, not the 2.11 that tch 0.24 is built for");
        });
    }

    #[test]
    fn a_tensor_written_by_python_changes_on_the_rust_side() {
        let tensor = Tensor::from_slice(&[1.0f32, 2.0, 3.0]).to_kind(Kind::Float).to_device(Device::Cpu);
        Python::attach(|py| {
            let _ = to_python(py, &tensor).call_method1("add_", (1.0,)).unwrap();
        });
        assert_eq!(Vec::<f32>::try_from(&tensor).unwrap(), vec![2.0, 3.0, 4.0], "the same storage, no copy");
    }
}
