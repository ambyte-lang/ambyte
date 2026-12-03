use amblicit_syntax::ProviderResponseLimits;
use wasmtime::ResourceLimiter;

/// Complete explicit containment policy for one provider invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderHostLimits {
    /// Maximum deterministic WIT logical bytes in the request.
    pub max_input_bytes: u64,
    /// Maximum logical response bytes the request may authorize.
    pub max_output_bytes: u64,
    /// Maximum provider-authored diagnostic bytes after lifting.
    pub max_diagnostic_bytes: u64,
    /// Maximum guest linear-memory allocation in one fresh store.
    pub max_wasm_memory_bytes: usize,
    /// Maximum elements in any guest table.
    pub max_table_elements: usize,
    /// Maximum component/core instances in one store.
    pub max_instances: usize,
    /// Maximum guest linear memories in one store.
    pub max_memories: usize,
    /// Maximum guest tables in one store.
    pub max_tables: usize,
    /// Deterministic Wasm instruction/work fuel.
    pub max_wasm_fuel: u64,
    /// Wasmtime guest-to-host lifting/allocation fuel for one call.
    pub max_hostcall_bytes: usize,
    /// Maximum bounded diagnostic bytes retained from the engine.
    pub max_host_diagnostic_bytes: usize,
}

/// Maximum WIT logical request bytes the application build sends to one
/// provider invocation.
const APPLICATION_BUILD_MAX_INPUT_BYTES: u64 = 1024 * 1024;

/// Wasm fuel the application build grants per byte of its input cap.
///
/// The fuel ceiling is the input cap times this rate. Provider work is not
/// linear in request size: it depends on the program's shape as well as its
/// size. Issue #326 measured Echo's `echo.dpo@2` lowerer at up to about 2,550
/// fuel per input byte (1,393,523,207 fuel on a 546,592-byte request) and set
/// 4,096. Issue #417 then measured the lowerer on the revised `ReplaceRange`
/// request: 6,570,330,187 fuel on 778,115 bytes, about 8,444 per byte, above
/// the 4,294,967,296 ceiling. 16,384 gives a ceiling of 17,179,869,184, about
/// 2.6 times that need.
pub const WASM_FUEL_PER_INPUT_BYTE: u64 = 16_384;

/// Guest linear-memory bytes the application build grants per admitted
/// input byte.
///
/// Measured on Echo's `echo.dpo@2` components (issue #333), peak guest
/// memory grows linearly with the request: the lowerer uses about 1 MiB plus
/// 34 to 35 bytes per input byte (2,097,152 at 33,418 bytes; 25,427,968 at
/// 711,997 bytes), and the verifier about 15 bytes per input byte. At the
/// 1 MiB input cap the lowerer needs about 36 MiB. 64 leaves about 1.8 times
/// headroom.
const WASM_MEMORY_PER_INPUT_BYTE: usize = 64;

/// The input cap as a host-memory quantity. 1 MiB fits every `usize`.
const APPLICATION_BUILD_MAX_INPUT_BYTES_USIZE: usize = 1024 * 1024;

/// Bytes the application build allows for a lowered package: twice the
/// lowering input cap (issue #419).
///
/// A package embeds every lowering input artifact byte for byte (Core, the
/// source closure, Target IR, the lawpack artifacts and the target profile),
/// which is at most the lowering input cap, and adds a few kilobytes of its
/// own fields. The revised `ReplaceRange` package is 778,198 bytes for a
/// 778,115-byte lowering request. The second lowering-input-cap's worth
/// covers the package's own fields and content that grows with Core, such as
/// the typing certificate of Echo ruling C020 (echo#1240), whose size is
/// linear in Core. For a lowering request at the full cap, those together
/// must fit in one cap; a larger package is refused at lowering.
const APPLICATION_BUILD_MAX_PACKAGE_BYTES: u64 = 2 * APPLICATION_BUILD_MAX_INPUT_BYTES;

/// Bytes the verifier input cap allows for the verification request's own
/// envelope (roles, coordinates, domains and length prefixes), beyond the
/// lowering inputs and the package. Measured at 100 bytes on the revised
/// `ReplaceRange` (issue #419) and 80 to 100 bytes in issue #329.
const VERIFICATION_ENVELOPE_ALLOWANCE_BYTES: u64 = 4096;

/// The verifier's input cap: one full lowering request, one full package and
/// the envelope, 3,149,824 bytes.
const APPLICATION_BUILD_VERIFIER_MAX_INPUT_BYTES: u64 = APPLICATION_BUILD_MAX_INPUT_BYTES
    + APPLICATION_BUILD_MAX_PACKAGE_BYTES
    + VERIFICATION_ENVELOPE_ALLOWANCE_BYTES;

// The two spellings of the input cap must agree.
const _: () =
    assert!(APPLICATION_BUILD_MAX_INPUT_BYTES_USIZE as u64 == APPLICATION_BUILD_MAX_INPUT_BYTES);

impl ProviderHostLimits {
    /// The containment policy the application build applies to every
    /// lowerer invocation. The verifier uses
    /// [`Self::APPLICATION_BUILD_VERIFICATION`], which differs only in its
    /// input cap.
    ///
    /// `max_wasm_fuel` is `max_input_bytes * WASM_FUEL_PER_INPUT_BYTE`,
    /// 17,179,869,184. It is one fixed constant because fuel exhaustion is
    /// part of the build verdict: the same request must succeed or fail with
    /// `FuelExhausted` on every host.
    ///
    /// `max_wasm_memory_bytes` is `max_input_bytes * 64`, 64 MiB, for the
    /// same reason: provider memory grows with the request, and growth past
    /// the limit is a deterministic `ResourceLimitExceeded` refusal.
    pub const APPLICATION_BUILD: Self = Self {
        max_input_bytes: APPLICATION_BUILD_MAX_INPUT_BYTES,
        max_output_bytes: 3 * 1024 * 1024,
        max_diagnostic_bytes: 3 * 1024 * 1024,
        max_wasm_memory_bytes: APPLICATION_BUILD_MAX_INPUT_BYTES_USIZE * WASM_MEMORY_PER_INPUT_BYTE,
        max_table_elements: 10_000,
        max_instances: 100,
        max_memories: 8,
        max_tables: 8,
        max_wasm_fuel: APPLICATION_BUILD_MAX_INPUT_BYTES * WASM_FUEL_PER_INPUT_BYTE,
        max_hostcall_bytes: 4 * 1024 * 1024,
        max_host_diagnostic_bytes: 512,
    };

    /// The containment policy the application build applies to every
    /// verifier invocation: [`Self::APPLICATION_BUILD`] with an input cap
    /// that holds a full lowering request, a full package and the envelope
    /// (issue #419).
    ///
    /// Fuel and guest memory stay the fixed values sized from the lowering
    /// input cap; they are not rescaled by the larger input. On the revised
    /// `ReplaceRange` the verifier used 6,005,912,878 fuel (35% of the
    /// ceiling) and 28,639,232 bytes of guest memory (43% of the limit) on a
    /// 1,556,413-byte request.
    pub const APPLICATION_BUILD_VERIFICATION: Self = Self {
        max_input_bytes: APPLICATION_BUILD_VERIFIER_MAX_INPUT_BYTES,
        ..Self::APPLICATION_BUILD
    };
}

// The verifier request must fit the host's guest-to-host lifting fuel, and a
// package must fit the host's output ceiling.
const _: () = assert!(
    APPLICATION_BUILD_VERIFIER_MAX_INPUT_BYTES
        <= ProviderHostLimits::APPLICATION_BUILD.max_hostcall_bytes as u64
);
const _: () = assert!(
    APPLICATION_BUILD_MAX_PACKAGE_BYTES <= ProviderHostLimits::APPLICATION_BUILD.max_output_bytes
);

/// The response limits the application build places in every lowerer and
/// verifier request.
///
/// `max_total_response_bytes` counts every provider-authored byte: output
/// artifacts, diagnostics, roles and paths. It is the package bound,
/// `APPLICATION_BUILD_MAX_PACKAGE_BYTES`, 2 MiB (issue #419; issue #329 had
/// set it to the then shared 1 MiB input cap). The verifier's input cap is
/// derived from it, so every package that fits this cap, sent back with a
/// lowering request that fits the lowering input cap, fits verifier input.
/// The cap is within the host's 3 MiB `max_output_bytes`, which the host
/// requires of every request.
pub const APPLICATION_BUILD_RESPONSE_LIMITS: ProviderResponseLimits = ProviderResponseLimits {
    max_output_count: 1,
    max_diagnostic_count: 8,
    max_total_response_bytes: APPLICATION_BUILD_MAX_PACKAGE_BYTES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeniedResource {
    Memory,
    Table,
}

#[derive(Debug)]
pub(crate) struct InvocationLimiter {
    limits: ProviderHostLimits,
    denied: Option<DeniedResource>,
}

impl InvocationLimiter {
    pub(crate) const fn new(limits: ProviderHostLimits) -> Self {
        Self {
            limits,
            denied: None,
        }
    }

    pub(crate) const fn denied(&self) -> Option<DeniedResource> {
        self.denied
    }
}

impl ResourceLimiter for InvocationLimiter {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if desired > self.limits.max_wasm_memory_bytes {
            self.denied = Some(DeniedResource::Memory);
            Ok(false)
        } else {
            Ok(true)
        }
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        if desired > self.limits.max_table_elements {
            self.denied = Some(DeniedResource::Table);
            Ok(false)
        } else {
            Ok(true)
        }
    }

    fn instances(&self) -> usize {
        self.limits.max_instances
    }

    fn memories(&self) -> usize {
        self.limits.max_memories
    }

    fn tables(&self) -> usize {
        self.limits.max_tables
    }
}
