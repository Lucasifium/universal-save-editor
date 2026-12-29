//! Taikou Risshiden V saves (`.TR5`): "TAIKOU5WIN", the hero's money and savings, and every
//! castle's garrison in records of 36 bytes. No checksum.

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;

pub const KIND: &str = "Taikou Risshiden V save";
const SIZE: usize = 400_430;
const MARK: &[u8] = b"TAIKOU5WIN     \0";
const MONEY: usize = 0x240;
const CASTLES: usize = 0x2BFD8;
const CASTLE: usize = 36;
/// The castles in the order of the file, under the names of the first scenario.
const NAMES: &str = "胜山馆,大浦城,八户城,三户城,九户城,不来方城,高水寺城,岩出山城,寺池城,名生城,仙台城,白石城,凑城,桧山城,角馆城,横手城,山形城,鲑延城,尾浦城,米泽城,黑川城,二本松城,须贺川城,小高城,太田城,水户城,土浦城,小田城,宇都宫城,唐泽山城,小山城,乌山城,厩桥城,沼田城,馆林城,箕轮城,胜浦城,久留里城,稻村城,佐仓城,结城城,江户城,岩槻城,河越城,忍城,八王子城,小田原城,玉绳城,韭山城,春日山城,新发田城,本庄城,橡尾城,富山城,鱼津城,七尾城,尾山城,小松城,大圣寺城,一乘谷城,北之庄城,金崎城,户石城,海津城,饭山城,小诸城,高远城,木曾福岛城,饭田城,踯躅崎馆,岩殿城,下山城,骏府城,兴国寺城,曳马城,二股城,高天神城,冈崎城,长篠城,吉田城,清洲城,鸣海城,小牧山城,那古野城,稻叶山城,墨股城,大垣城,岩村城,曾根城,松仓城,安浓津城,大河内城,长岛城,鸟羽城,小谷城,佐和山城,今滨城,观音寺城,阪本城,日野城,多闻山城,信贵山城,大和郡山城,伊贺上野城,胜龙寺城,二条城,丹波龟山城,八上城,福知山城,宫津城,岸和田城,饭盛城,高屋城,石山本愿寺,芥川城,有冈城,杂贺城,新宫城,鸟取城,出石城,羽衣石城,月山富田城,三刀屋城,白鹿城,益田城,山吹城,置盐城,御着城,三木城,上月城,三星城,冈山城,砥石山城,天神山城,备中松山城,备中高松城,三原城,甲山城,吉田郡山城,佐东银山城,樱尾城,山口城,且山城,十河城,天雾城,汤筑城,川之江城,宇和岛城,抚养城,胜瑞城,洲本城,白地城,冈丰城,安芸城,中村城,金石城,立花山城,岩屋城,柳川城,久留米城,佐嘉城,大村城,平户城,日野江城,岩尾城,隈本城,人吉城,八代城,城井谷城,小仓城,府内城,冈城,佐伯城,都於郡城,饫肥城,县城,大隅高山城,加治木城,内城,出水城";

pub fn looks(d: &[u8]) -> bool {
    d.len() == SIZE && d.starts_with(MARK)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not a Taikou Risshiden V save.".into());
    }
    let mut b = Builder::new(d);
    b.ranged(&["Hero", "Money"], MONEY, Kind::U32, 0, 999_999);
    b.ranged(&["Hero", "Savings"], MONEY + 4, Kind::U32, 0, 999_999);
    for (i, name) in NAMES.split(',').enumerate() {
        let at = CASTLES + i * CASTLE;
        if [at + 4, at + 8].into_iter().any(|p| u32_at(d, p).is_none_or(|v| v > 999_999)) || d[at + 12] > 100 || d[at + 13] > 100 {
            continue;
        }
        b.ranged(&["Castles", name, "Soldiers"], at + 2, Kind::U16, 0, 60_000);
        b.ranged(&["Castles", name, "Food"], at + 4, Kind::U32, 0, 999_999);
        b.ranged(&["Castles", name, "Money"], at + 8, Kind::U32, 0, 999_999);
        b.ranged(&["Castles", name, "Morale"], at + 12, Kind::U8, 0, 100);
        b.ranged(&["Castles", name, "Training"], at + 13, Kind::U8, 0, 100);
        b.ranged(&["Castles", name, "Guns"], at + 14, Kind::U16, 0, 60_000);
        b.ranged(&["Castles", name, "Horses"], at + 16, Kind::U16, 0, 60_000);
        b.ranged(&["Castles", name, tx("Cannons")], at + 18, Kind::U16, 0, 60_000);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Vec<u8> {
        let mut d = vec![0; SIZE];
        d[..MARK.len()].copy_from_slice(MARK);
        d[MONEY] = 194;
        for i in 0..180 {
            let at = CASTLES + i * CASTLE;
            d[at + 2..at + 4].copy_from_slice(&5800u16.to_le_bytes());
            d[at + 4..at + 8].copy_from_slice(&60_000u32.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&15_800u32.to_le_bytes());
            d[at + 12] = 50;
            d[at + 13] = 60;
            d[at + 14] = 100;
        }
        d
    }

    #[test]
    fn castles_open_and_change() {
        let raw = sample();
        let mut doc = crate::fmt::parse_binary(&raw).unwrap();
        assert_eq!(doc.kind_name, KIND);
        assert_eq!(doc.view["Hero"], json!({"Money": 194, "Savings": 0}));
        assert_eq!(doc.view["Castles"].as_object().unwrap().len(), 180);
        assert_eq!(doc.view["Castles"]["清洲城"]["Soldiers"], json!(5800));
        assert_eq!(doc.to_bytes().unwrap(), raw);
        doc.set("/Castles/胜山馆/Morale", json!(100)).unwrap();
        assert_eq!(doc.to_bytes().unwrap()[CASTLES + 12], 100);
    }

    #[test]
    fn other_files_are_refused() {
        assert!(!looks(&sample()[..SIZE - 1]));
        assert!(!looks(&vec![0; SIZE]));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("SAVE01.TR5", &sample(), 20);
    }
}
