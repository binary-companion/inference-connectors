//! Run one adapter with e.g. `cargo test --features remote --test remote openai::`.
#![cfg(feature = "remote")]

#[path = "support/controls.rs"]
mod controls;
mod remote_support;
mod support;

macro_rules! cases {
    ($provider:ty, $($case:ident),+ $(,)?) => {
        $(
            #[test]
            fn $case() {
                crate::remote_support::suite::$case::<$provider>();
            }
        )+
    };
}

macro_rules! adapter_tests {
    ($module:ident, $provider:ident) => {
        mod $module {
            use crate::remote_support::{self, $provider};

            crate::support::verdict_tests!(remote_support::answer::<$provider>);
            cases!(
                $provider,
                valid_choice,
                unicode_and_long_descriptions,
                out_of_set_choice,
                case_and_whitespace_variants,
                adapter_alone_rejects_near_misses,
                missing_and_wrong_type_selector,
                truncated_body,
                refusal,
                http_and_transport_failures,
                timeout_and_cancellation,
                malformed_json,
                unexpected_extra_fields,
                version_versus_alias,
                evidence_isolated_and_no_credentials,
                exact_wire_choice_set,
                caller_supplied_unsure,
                single_attempt_and_no_fallback,
                registry_checks_are_not_bypassed,
            );
        }
    };
}

adapter_tests!(jev, Jev);
adapter_tests!(openai, OpenAi);
adapter_tests!(anthropic, Anthropic);
