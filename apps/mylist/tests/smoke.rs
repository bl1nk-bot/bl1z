#[test]
fn app_uses_reusable_core_package() {
    assert_eq!(mylist_core::PACKAGE_NAME, "mylist-core");
}
