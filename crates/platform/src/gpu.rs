//! How busy the graphics card is, from the counters Task Manager reads too, so it does not matter who made it.
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Gpu {
    /// 0–1.
    pub load: f32,
    pub used: u64,
    pub total: u64,
}

/// The card with the most memory of its own: where there are two, the other one is part of the processor.
struct Card {
    /// As the counters call it, in small letters.
    luid: String,
    total: u64,
    /// It has hardly any memory of its own and takes that of the computer.
    borrows: bool,
}
fn card() -> Option<Card> {
    /// Less than this is only what the firmware has set aside.
    const OWN: usize = 512 << 20;
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let all = (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok());
        let d = all.filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?;
        let borrows = d.DedicatedVideoMemory < OWN;
        let total = if borrows { d.SharedSystemMemory } else { d.DedicatedVideoMemory } as u64;
        Some(Card { luid: format!("luid_0x{:08x}_0x{:08x}", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart), total, borrows })
    }
}

/// `pid_12_luid_0x0_0x1_phys_0_eng_3_engtype_3d` → 12, and what comes before the kind of engine without the process.
fn engine(name: &str) -> Option<(u32, &str)> {
    let (pid, rest) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, rest.split_once("_engtype").map_or(rest, |r| r.0)))
}
/// The load of the busiest engine, as in Task Manager, and that of each program on the engine it uses most.
fn load(all: &[(String, f64)], luid: &str) -> (f32, HashMap<u32, f32>) {
    let (mut engines, mut programs) = (HashMap::<&str, f64>::new(), HashMap::<u32, f32>::new());
    for (name, v) in all {
        let Some((pid, e)) = engine(name).filter(|e| e.1.starts_with(luid)) else { continue };
        *engines.entry(e).or_default() += v;
        let p = programs.entry(pid).or_default();
        *p = p.max(*v as f32 / 100.0);
    }
    let most = engines.into_values().fold(0.0, f64::max);
    ((most / 100.0).clamp(0.0, 1.0) as f32, programs)
}

pub struct Meter {
    query: PDH_HQUERY,
    engines: PDH_HCOUNTER,
    memory: PDH_HCOUNTER,
    card: Card,
    pub programs: HashMap<u32, f32>,
}
impl Meter {
    pub fn new() -> Option<Meter> {
        let card = card()?;
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut m = Meter { query, engines: Default::default(), memory: Default::default(), card, programs: HashMap::new() };
            let memory = if m.card.borrows { w!(r"\GPU Adapter Memory(*)\Shared Usage") } else { w!(r"\GPU Adapter Memory(*)\Dedicated Usage") };
            let ok = PdhAddEnglishCounterW(query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut m.engines) == 0 && PdhAddEnglishCounterW(query, memory, 0, &mut m.memory) == 0;
            // The load is what happened between two looks.
            PdhCollectQueryData(query);
            ok.then_some(m)
        }
    }
    pub fn read(&mut self) -> Gpu {
        unsafe { PdhCollectQueryData(self.query) };
        let (now, programs) = load(&values(self.engines), &self.card.luid);
        self.programs = programs;
        let used = values(self.memory).iter().filter(|v| v.0.starts_with(&self.card.luid)).map(|v| v.1 as u64).sum();
        Gpu { load: now, used, total: self.card.total }
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// What a counter says for each of its instances, their names in small letters.
fn values(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        /// Do not cut off at 100: `PDH_FMT_NOCAP100`.
        const UNCUT: u32 = 0x8000;
        let format = PDH_FMT(PDH_FMT_DOUBLE.0 | UNCUT);
        let (mut bytes, mut n) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(c, format, &mut bytes, &mut n, None) != PDH_MORE_DATA {
            return vec![];
        }
        // The names are behind the entries, in the same piece of memory.
        let mut b: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(bytes as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1);
        if PdhGetFormattedCounterArrayW(c, format, &mut bytes, &mut n, Some(b.as_mut_ptr())) != 0 {
            return vec![];
        }
        let all = std::slice::from_raw_parts(b.as_ptr(), n as usize);
        all.iter().filter(|i| i.FmtValue.CStatus <= PDH_CSTATUS_NEW_DATA).map(|i| (i.szName.to_string().unwrap_or_default().to_ascii_lowercase(), i.FmtValue.Anonymous.doubleValue)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_busiest_engine_counts() {
        let e = |pid, card, eng, v| (format!("pid_{pid}_luid_0x00000000_0x0000{card}_phys_0_eng_{eng}_engtype_3d"), v);
        let all = [e(7, "aaaa", 0, 30.0), e(8, "aaaa", 0, 25.0), e(7, "aaaa", 1, 40.0), e(9, "bbbb", 0, 99.0), ("nonsense".into(), 50.0)];
        let (v, by) = load(&all, "luid_0x00000000_0x0000aaaa");
        assert!((v - 0.55).abs() < 1e-6);
        assert_eq!((by.len(), by[&7], by[&8]), (2, 0.4, 0.25));
        assert_eq!(load(&[e(1, "aaaa", 0, 70.0), e(2, "aaaa", 0, 60.0)], "luid").0, 1.0);
        assert_eq!(load(&[], "luid").0, 0.0);
    }
    /// Needs a graphics card.
    #[test]
    #[ignore]
    fn this_card() {
        let t = std::time::Instant::now();
        let mut m = Meter::new().unwrap();
        println!("opened in {:?}", t.elapsed());
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(700));
            let t = std::time::Instant::now();
            let g = m.read();
            println!("{g:?} {} programs in {:?}", m.programs.len(), t.elapsed());
            assert!(g.total > 0 && g.used > 0 && g.used <= g.total);
        }
    }
}
