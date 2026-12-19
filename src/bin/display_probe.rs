//! Read-only inventory unless --enable or --disable <stable monitor id> is explicitly supplied.
#[path = "../monitors.rs"] mod monitors;
#[path = "../monitor_activation.rs"] mod monitor_activation;
fn main() {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 3 && matches!(args[1].as_str(), "--disable" | "--validate-disable") {
        // A tela do console aqui é a principal: ela nunca desliga.
        let console = monitors::list().into_iter().find(|m| m.primary).map(|m| m.id).unwrap_or_default();
        match monitor_activation::disable(&args[2], &console, args[1] == "--validate-disable") {
            Ok(changed) => println!("{}", serde_json::json!({"deactivation_requested":changed,"validated_only":args[1]=="--validate-disable"})),
            Err(error) => { eprintln!("{error}"); std::process::exit(1); }
        }
    } else if args.len() == 3 && matches!(args[1].as_str(), "--enable" | "--validate") {
        match monitor_activation::enable(&args[2], args[1] == "--validate") {
            Ok(changed) => println!("{}", serde_json::json!({"activation_requested":changed,"validated_only":args[1]=="--validate"})),
            Err(error) => { eprintln!("{error}"); std::process::exit(1); }
        }
    } else if args.len() != 1 { eprintln!("display_probe [--validate|--enable|--validate-disable|--disable MONITOR_ID]"); std::process::exit(2); }
    let active = monitors::list();
    let values: Vec<_> = monitor_activation::available(&active).iter().map(|m|serde_json::json!({
        "id":m.id,"name":m.name,"active":m.width()>0&&m.height()>0,"gdi":m.gdi,
        "width":m.width(),"height":m.height(),"hz":m.hz,"primary":m.primary,"detected":!m.ausente,
    })).collect();
    println!("{}", serde_json::to_string_pretty(&values).unwrap());
}
