//! Interface to the KLU linear solver through the klu_sys crate.

pub use log::debug;
pub use sprs::CsMatI;

use klu_sys::*;

use crate::foundation::PrettyPrint;

/// Mirrors KLU's c-struct for the symbolic info.
#[cfg(debug_assertions)]
#[repr(C)]
struct KluSymbolicFields {
    symmetry:        f64,
    est_flops:       f64,
    lnz:             f64,
    unz:             f64,
    lnz_blocks:      *mut f64,
    n:               i32,
    nz:              i32,
    p:               *mut i32,
    q:               *mut i32,
    r:               *mut i32,
    nzoff:           i32,
    nblocks:         i32,
    maxblock:        i32,
    ordering:        i32,
    do_btf:          i32,
    structural_rank: i32,
}

/// Mirrors KLU's c-struct for the numeric info.
#[cfg(debug_assertions)]
#[repr(C)]
struct KluNumericFields {
    n:              i32,
    nblocks:        i32,
    lnz:            i32,
    unz:            i32,
    max_lnz_block:  i32,
    max_unz_block:  i32,
    pnum:           *mut i32,
    pinv:           *mut i32,
    lip:            *mut i32,
    uip:            *mut i32,
    llen:           *mut i32,
    ulen:           *mut i32,
    lubx:           *mut *mut core::ffi::c_void,
    lusize:         *mut usize,
    udiag:          *mut core::ffi::c_void,
    rs:             *mut f64,
    worksize:       usize,
    work:           *mut core::ffi::c_void,
    xwork:          *mut core::ffi::c_void,
    iwork:          *mut i32,
    offp:           *mut i32,
    offi:           *mut i32,
    offx:           *mut core::ffi::c_void,
    nzoff:          i32,
}

/// A KLU factorisation of a sparse matrix, kept so that matrices with the same sparsity pattern (e.g. a Jacobian at
/// successive Newton iterations) can be solved without repeating KLU's symbolic analysis (its fill reducing ordering)
/// or, where possible, its pivot search.
pub(crate) struct KluFactors {
    common: KluCommon,
    symbolic: *mut KluSymbolic,
    /// Null until the first factorisation.
    numeric: *mut KluNumeric,
    /// The reciprocal condition number estimate after the last full factorisation, for checking refactorisations.
    rcond_factor: f64,
}

// A refactorisation is accepted unless its reciprocal condition number estimate falls below this fraction of the one
// after the last full factorisation, which suggests that the pivots have become poor.
const RCOND_REFACTOR_RATIO: f64 = 1e-3;

impl KluFactors {
    /// Does the symbolic analysis of m's sparsity pattern.
    pub(crate) fn new(m: &CsMatI<f64, i32>) -> Result<Self, String> {
        let n = m.cols() as i32;
        unsafe {
            let mut common: KluCommon = std::mem::zeroed();
            klu_defaults(&mut common);
            debug!("KLU analyse");
            let symbolic = klu_analyze(n, m.indptr().as_slice().unwrap().as_ptr(), m.indices().as_ptr(), &mut common);
            if symbolic.is_null() {
                return Err(format!("klu_analyze failed with status {}", common.status));
            }
            Ok(KluFactors {common, symbolic, numeric: std::ptr::null_mut(), rcond_factor: 0.0})
        }
    }

    /// Factorises m, which must have the same sparsity pattern as the matrix this was created from, and solves
    /// m x = b, overwriting b with x.
    ///
    /// The previous factorisation's pivot order is reused (klu_refactor) unless refactorisation fails or the pivots
    /// have become poor, in which case m is factorised from scratch (klu_factor).
    pub(crate) fn solve(&mut self, m: &mut CsMatI<f64, i32>, b: &mut [f64]) -> Result<(), String> {
        let n = m.cols() as i32;
        let col_ptr = m.indptr().as_slice().unwrap().as_ptr();
        let row_idx = m.indices().as_ptr();
        let values = m.data_mut().as_mut_ptr();
        unsafe {
            let refactored = !self.numeric.is_null() && {
                debug!("KLU refactor");
                klu_refactor(col_ptr, row_idx, values, self.symbolic, self.numeric, &mut self.common) != 0
                    && klu_rcond(self.symbolic, self.numeric, &mut self.common) != 0
                    && self.common.rcond >= RCOND_REFACTOR_RATIO * self.rcond_factor
            };
            if !refactored {
                if !self.numeric.is_null() {
                    klu_free_numeric(&mut self.numeric, &mut self.common);
                }
                debug!("KLU factor");
                self.numeric = klu_factor(col_ptr, row_idx, values, self.symbolic, &mut self.common);
                if self.numeric.is_null() {
                    return Err(format!("klu_factor failed with status {} singular_col {} matrix\n{}",
                        self.common.status, self.common.singular_col, PrettyPrint(&*m, (None, None))));
                }
                klu_rcond(self.symbolic, self.numeric, &mut self.common);
                self.rcond_factor = self.common.rcond;
            }

            debug!("KLU solve");
            if klu_solve(self.symbolic, self.numeric, n, 1, b.as_mut_ptr(), &mut self.common) == 0 {
                return Err(format!("klu_solve failed with status {}", self.common.status));
            }

            #[cfg(debug_assertions)]
            if std::env::var("DEBUG_KLU").is_ok() {
                self.debug_print(col_ptr, values);
            }
        }
        Ok(())
    }

    /// Whether there's a factorisation, which [`Self::solve_existing`] needs.
    pub(crate) fn is_factorised(&self) -> bool {
        !self.numeric.is_null()
    }

    /// Solves with the existing factorisation, of an earlier matrix with the same sparsity pattern, overwriting b with
    /// the solution.
    pub(crate) fn solve_existing(&mut self, b: &mut [f64]) -> Result<(), String> {
        assert!(self.is_factorised(), "no factorisation");
        unsafe {
            if klu_solve(self.symbolic, self.numeric, b.len() as i32, 1, b.as_mut_ptr(), &mut self.common) == 0 {
                return Err(format!("klu_solve failed with status {}", self.common.status));
            }
        }
        Ok(())
    }

    #[cfg(debug_assertions)]
    unsafe fn debug_print(&mut self, col_ptr: *const i32, values: *mut f64) {
        let (symbolic, numeric, common) = (self.symbolic, self.numeric, &mut self.common);
        unsafe {
            let sym_fields = &*(symbolic as *mut KluSymbolicFields);
            let num_fields = &*(numeric as *mut KluNumericFields);
            klu_flops(symbolic, numeric, common);
            klu_rcond(symbolic, numeric, common);
            klu_condest(col_ptr, values, symbolic, numeric, common);
            println!(  "Symbolic:");
            println!(  "    n               = {}", sym_fields.n);
            println!(  "    nblocks         = {}", sym_fields.nblocks);
            println!(  "    structural_rank = {}", sym_fields.structural_rank);
            println!(  "    nz              = {}", sym_fields.nz);
            println!(  "    lnz             = {}", sym_fields.lnz);
            println!(  "    unz             = {}", sym_fields.unz);
            println!(  "    (lnz+unz)/nz    = {}", (sym_fields.lnz + sym_fields.unz)/(sym_fields.nz as f64));
            println!(  "Numeric:");
            println!(  "    lnz             = {}", num_fields.lnz);
            println!(  "    unz             = {}", num_fields.unz);
            println!(  "    lnz+unz         = {}", num_fields.lnz + num_fields.unz);
            println!(  "    max_lnz_block   = {}", num_fields.max_lnz_block);
            println!(  "    max_unz_block   = {}", num_fields.max_unz_block);
            println!(  "    nzoff           = {}", num_fields.nzoff);  // nnz outside BTF blocks
            println!(  "    scaling active  = {}", !num_fields.rs.is_null());
            println!(  "Common");
            println!(  "    flops           = {:.2e}", common.flops);
            println!(  "    rcond           = {:.2e}", common.rcond);
            println!(  "    condest         = {:.2e}", common.condest);
            println!(  "    status          = {}", common.status);
        }
    }
}

impl Drop for KluFactors {
    fn drop(&mut self) {
        unsafe {
            if !self.numeric.is_null() {
                klu_free_numeric(&mut self.numeric, &mut self.common);
            }
            klu_free_symbolic(&mut self.symbolic, &mut self.common);
        }
    }
}

impl std::fmt::Debug for KluFactors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KluFactors").field("factorised", &!self.numeric.is_null()).finish()
    }
}
