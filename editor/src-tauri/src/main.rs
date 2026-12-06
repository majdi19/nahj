// يمنع ظهور نافذة الطرفية في نسخة الإصدار على ويندوز.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    midad_lib::run();
}
