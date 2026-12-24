//! A disposable MTA process contains slow or broken accessibility providers.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "../bridge_model.rs"]
mod bridge_model;
#[path = "../bridge_win.rs"]
mod bridge_win;
use bridge_model::*;
use std::io::{BufRead, Write};
use windows::{
    core::*,
    Win32::{System::Com::*, UI::Accessibility::*},
};

struct Engine {
    uia: IUIAutomation,
    snapshot: Snapshot,
    elements: Vec<IUIAutomationElement>,
}
impl Engine {
    unsafe fn inspect(&mut self, t: Target) -> Result<()> {
        self.snapshot = Snapshot {
            target: t.clone(),
            generation: self.snapshot.generation.wrapping_add(1),
            ..Default::default()
        };
        self.elements.clear();
        bridge_win::check(&t)
            .map_err(|s| Error::new(windows::Win32::Foundation::E_ACCESSDENIED, s))?;
        let cache = self.uia.CreateCacheRequest()?;
        cache.SetTreeScope(TreeScope_Element)?;
        for id in [
            UIA_ProcessIdPropertyId,
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
            UIA_AutomationIdPropertyId,
            UIA_ToggleToggleStatePropertyId,
            UIA_ValueIsReadOnlyPropertyId,
        ] {
            cache.AddProperty(id)?;
        }
        for id in [
            UIA_ValuePatternId,
            UIA_TogglePatternId,
            UIA_InvokePatternId,
            UIA_SelectionItemPatternId,
            UIA_ExpandCollapsePatternId,
        ] {
            cache.AddPattern(id)?;
        }
        let root = self
            .uia
            .ElementFromHandleBuildCache(bridge_win::hwnd(&t), &cache)?;
        let walker = self.uia.ControlViewWalker()?;
        let mut stack = vec![root];
        let mut visits = 0;
        let start = std::time::Instant::now();
        while let Some(element) = stack.pop() {
            visits += 1;
            if visits > 512 || self.elements.len() >= MAX_ROWS || start.elapsed().as_millis() > 1400
            {
                self.snapshot.truncated = true;
                break;
            }
            if visits > 1 {
                if let Ok(next) = walker.GetNextSiblingElementBuildCache(&element, &cache) {
                    stack.push(next);
                }
            }
            if let Ok(child) = walker.GetFirstChildElementBuildCache(&element, &cache) {
                stack.push(child);
            }
            if element.CachedProcessId().unwrap_or(0) as u32 != t.pid {
                continue;
            }
            if !element.CachedIsEnabled().unwrap_or_default().as_bool()
                || element.CachedIsOffscreen().unwrap_or_default().as_bool()
            {
                continue;
            }
            let password = element.CachedIsPassword().unwrap_or_default().as_bool();
            let name = if password {
                "Senha".into()
            } else {
                bounded(&element.CachedName().unwrap_or_default().to_string(), 160)
            };
            let action = if element
                .GetCachedPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .is_ok_and(|p| p.CachedIsReadOnly().is_ok_and(|v| !v.as_bool()))
            {
                Some(Action::Edit)
            } else if element
                .GetCachedPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .is_ok()
            {
                Some(Action::Toggle)
            } else if element
                .GetCachedPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .is_ok()
            {
                Some(Action::Invoke)
            } else if element
                .GetCachedPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                .is_ok()
            {
                Some(Action::Select)
            } else if element
                .GetCachedPatternAs::<IUIAutomationExpandCollapsePattern>(
                    UIA_ExpandCollapsePatternId,
                )
                .is_ok()
            {
                Some(Action::Expand)
            } else {
                None
            };
            if let Some(action) = action {
                let name = if name.is_empty() {
                    match action {
                        Action::Edit => "Campo de texto",
                        Action::Toggle => "Opção",
                        _ => "Controle sem nome",
                    }
                    .into()
                } else {
                    name
                };
                let checked = element
                    .GetCachedPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                    .and_then(|p| p.CachedToggleState())
                    .is_ok_and(|v| v == ToggleState_On);
                self.snapshot.rows.push(Row {
                    id: self.elements.len(),
                    name,
                    automation_id: bounded(
                        &element.CachedAutomationId().unwrap_or_default().to_string(),
                        128,
                    ),
                    action,
                    password,
                    checked,
                });
                self.elements.push(element);
            } else if !password
                && !name.is_empty()
                && self.snapshot.notices.len() < 8
                && element.CachedControlType()? == UIA_TextControlTypeId
            {
                self.snapshot.notices.push(name);
            }
        }
        Ok(())
    }
    unsafe fn act(
        &mut self,
        t: &Target,
        generation: u64,
        id: usize,
        text: Option<String>,
    ) -> std::result::Result<(), String> {
        bridge_win::check(t)?;
        if !self.snapshot.target.same_window(t) || generation != self.snapshot.generation {
            return Err("A interface mudou. Atualize antes de selecionar.".into());
        }
        let e = self.elements.get(id).ok_or("Ação indisponível.")?;
        if e.CurrentProcessId()
            .map_err(|_| "O controle desapareceu.")? as u32
            != t.pid
            || !e.CurrentIsEnabled().unwrap_or_default().as_bool()
            || e.CurrentIsOffscreen().unwrap_or_default().as_bool()
        {
            return Err("O controle não está disponível.".into());
        }
        // A cached provider element may outlive a modal. Verify it still belongs to this root.
        let root = self
            .uia
            .ElementFromHandle(bridge_win::hwnd(t))
            .map_err(|_| "A janela fechou.")?;
        let walker = self.uia.RawViewWalker().map_err(|_| "A interface mudou.")?;
        let mut ancestor = e.clone();
        let mut belongs = false;
        for _ in 0..64 {
            if self
                .uia
                .CompareElements(&root, &ancestor)
                .is_ok_and(|v| v.as_bool())
            {
                belongs = true;
                break;
            }
            ancestor = match walker.GetParentElement(&ancestor) {
                Ok(v) => v,
                Err(_) => break,
            };
        }
        if !belongs {
            return Err("O controle saiu desta janela. Atualize as ações.".into());
        }
        let result: Result<()> = match self.snapshot.rows[id].action {
            Action::Invoke => e
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .and_then(|p| p.Invoke()),
            Action::Toggle => e
                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                .and_then(|p| p.Toggle()),
            Action::Select => e
                .GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                    UIA_SelectionItemPatternId,
                )
                .and_then(|p| p.Select()),
            Action::Expand => e
                .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                    UIA_ExpandCollapsePatternId,
                )
                .and_then(|p| {
                    if p.CurrentExpandCollapseState()? == ExpandCollapseState_Expanded {
                        p.Collapse()
                    } else {
                        p.Expand()
                    }
                }),
            Action::Edit => {
                let mut value = text.ok_or("Abra o teclado para editar.")?;
                if value.len() > MAX_TEXT || value.contains('\0') {
                    return Err("Texto grande demais ou inválido.".into());
                }
                let wide = BSTR::from(value.as_str());
                let result = e
                    .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                    .and_then(|p| p.SetValue(&wide));
                for i in 0..wide.len() {
                    std::ptr::write_volatile(wide.as_ptr().cast_mut().add(i), 0);
                }
                for c in value.as_bytes_mut() {
                    std::ptr::write_volatile(c, 0);
                }
                result
            }
        };
        result.map_err(|_| {
            "O aplicativo recusou a ação. Atualize ou use o modo teclado/mouse.".into()
        })
    }
}
fn main() {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let Ok(uia) =
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
        else {
            return;
        };
        if let Ok(v) = uia.cast::<IUIAutomation2>() {
            let _ = v.SetConnectionTimeout(500);
            let _ = v.SetTransactionTimeout(800);
        }
        let generation = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut engine = Engine {
            uia,
            snapshot: Snapshot {
                generation,
                ..Default::default()
            },
            elements: Vec::new(),
        };
        let stdin = std::io::stdin();
        let mut reader = stdin.lock();
        let stdout = std::io::stdout();
        let mut writer = stdout.lock();
        loop {
            let mut bytes = Vec::new();
            // Bound each line before allocating the entire request.
            use std::io::Read;
            match (&mut reader)
                .take(MAX_MESSAGE as u64 + 1)
                .read_until(b'\n', &mut bytes)
            {
                Ok(0) | Err(_) => break,
                _ => {}
            }
            if bytes.len() > MAX_MESSAGE {
                break;
            }
            let Ok(request) = serde_json::from_slice::<Request>(&bytes) else {
                break;
            };
            bytes.fill(0);
            match request {
                Request::Inspect { target } => {
                    if let Err(error) = engine.inspect(target) {
                        engine.snapshot.error = if error.code()
                            == windows::Win32::Foundation::E_ACCESSDENIED
                        {
                            error.message()
                        } else {
                            format!("Não foi possível ler este aplicativo ({:08X}). Use teclado ou mouse virtual.",error.code().0 as u32)
                        };
                    }
                }
                Request::Act {
                    target,
                    generation,
                    id,
                    text,
                } => {
                    engine.snapshot.error = engine
                        .act(&target, generation, id, text)
                        .err()
                        .unwrap_or_default();
                }
            }
            if serde_json::to_writer(&mut writer, &engine.snapshot).is_err()
                || writer.write_all(b"\n").is_err()
                || writer.flush().is_err()
            {
                break;
            }
        }
        drop(engine);
        CoUninitialize();
    }
}
