pub mod eval;
pub mod format;
pub mod funcs;
pub mod gsolve;
pub mod lexer;
pub mod matrix;
pub mod ops;
pub mod rational;
pub mod solver;
pub mod stats;

pub use eval::{eval_expr, eval_readonly, eval_with_x, EvalContext, Value};
pub use format::{format_f64, format_value, DisplayFormat};
pub use gsolve::{definite_integral, find_extrema, find_intersections, find_roots};
pub use matrix::Matrix;
pub use rational::Rational;
pub use solver::{solve_linear_system, solve_numeric, solve_polynomial};
pub use stats::{compute_linear_reg, compute_one_var, compute_quad_reg, LinearReg, OneVarStats, QuadReg};
