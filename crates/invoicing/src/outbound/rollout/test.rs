use feature_flags::{FlagSnapshot, FlagValue, outbound::fake::FakeFeatureFlags};
use macro_user_id::cowlike::CowLike;

use super::*;

fn person() -> MacroUserIdStr<'static> {
    MacroUserIdStr::parse_from_str("macro|billing@example.com")
        .unwrap()
        .into_owned()
}

fn flags_for(result: Result<FlagSnapshot, String>) -> FlaggedInvoicing<FakeFeatureFlags> {
    let mut flags = FakeFeatureFlags::default();
    flags.set(person(), result);
    FlaggedInvoicing(flags)
}

#[tokio::test]
async fn invoicing_needs_an_explicit_enabled_flag_and_fails_closed() {
    for (result, expected) in [
        (
            Ok(FlagSnapshot::new([(
                INVOICING_FLAG.to_string(),
                FlagValue::Boolean(true),
            )])),
            true,
        ),
        (
            Ok(FlagSnapshot::new([(
                INVOICING_FLAG.to_string(),
                FlagValue::Boolean(false),
            )])),
            false,
        ),
        (Ok(FlagSnapshot::default()), false),
        (Err("flag service unavailable".to_string()), false),
    ] {
        assert_eq!(flags_for(result).enabled_for(&person()).await, expected);
    }
}

#[tokio::test]
async fn a_local_stack_has_invoicing_on() {
    assert!(LocalInvoicing.enabled_for(&person()).await);
}
