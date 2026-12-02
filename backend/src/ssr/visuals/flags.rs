//! Simplified miniature flags. The country is also available as text to assistive technology.
use super::*;
const CROSS: &str = r#"<path d="M0 0l9 6m0-6L0 6" stroke="white" stroke-width="1.3"/><path d="M4.5 0v6M0 3h9" stroke="white" stroke-width="2"/><path d="M4.5 0v6M0 3h9" stroke="crimson"/>"#;
fn stripes(vertical: bool, colors: &[&str]) -> String {
    let n = colors.len();
    colors
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if vertical {
                format!(
                    r#"<rect x="{}" width="{}" height="12" fill="{c}"/>"#,
                    18 * i / n,
                    18 / n
                )
            } else {
                format!(
                    r#"<rect y="{}" width="18" height="{}" fill="{c}"/>"#,
                    12 * i / n,
                    12 / n
                )
            }
        })
        .collect()
}
pub(crate) fn flag(v: &V) -> String {
    let country = v["origin_country"]
        .as_str()
        .unwrap_or_else(|| text(v, "mfds_country"));
    let blue = "midnightblue";
    let red = "crimson";
    let green = "seagreen";
    let yellow = "gold";
    let white = "white";
    let image=match country{
 "대한민국"=>r#"<rect width="18" height="12" fill="white"/><circle cx="9" cy="6" r="3" fill="crimson"/><path d="M6 6q1.5-2 3 0t3 0a3 3 0 0 1-6 0" fill="royalblue"/><path d="m2 4 2-2m-1 3 2-2m8-1 2 2m-2-1 2 2M2 8l2 2m-1-3 2 2m8 1 2-2m-2 1 2-2" stroke="black" stroke-width=".7"/>"#.into(),
 "미국"=>r#"<rect width="18" height="12" fill="white"/><path d="M0 1h18M0 3h18M0 5h18M0 7h18M0 9h18M0 11h18" stroke="crimson"/><rect width="8" height="7" fill="midnightblue"/><path d="M1 2h6M1 4h6" stroke="white" stroke-dasharray="1 1"/>"#.into(),
 "프랑스"=>stripes(true,&[blue,white,red]),"네덜란드"=>stripes(false,&[red,white,blue]),"이탈리아"=>stripes(true,&[green,white,red]),"인도네시아"=>stripes(false,&[red,white]),"폴란드"=>stripes(false,&[white,red]),"벨기에"=>stripes(true,&["black",yellow,red]),
 "태국"=>stripes(false,&[red,white,blue,blue,white,red]),"스페인"=>stripes(false,&[red,yellow,yellow,red]),"베트남"=>r#"<rect width="18" height="12" fill="crimson"/><path d="m9 2 1 3h3l-2.5 2 1 3-2.5-2-2.5 2 1-3L5 5h3Z" fill="gold"/>"#.into(),
 "멕시코"=>stripes(true,&[green,white,red])+r#"<path d="m7 7 2-4 2 4-2 1Z" fill="saddlebrown"/>"#,"캐나다"=>stripes(true,&[red,white,red])+r#"<path d="m9 2 1 2 1-1v2l1-1-1 3-2 1v2h-.5V8L6 6l1-1v-2l1 1Z" fill="crimson"/>"#,
 "캄보디아"=>stripes(false,&[blue,red,red,blue])+r#"<path d="M5 8V6h2V5l1 1 1-3 1 3 1-1v1h2v2Z" fill="white"/>"#,
 "호주"|"뉴질랜드"=>format!(r#"<rect width="18" height="12" fill="midnightblue"/>{CROSS}<path d="M13 3h1m1 3h1m-5 0h1m1 3h1{}" stroke="{}" stroke-width="1.5"/>"#,if country=="호주"{"M4 9h2"}else{""},if country=="호주"{white}else{"salmon"}),
 "칠레"=>stripes(false,&[white,red])+r#"<rect width="6" height="6" fill="midnightblue"/><circle cx="3" cy="3" r="1" fill="white"/>"#,
 _=>r#"<g fill="none" stroke="currentColor"><circle cx="9" cy="6" r="5"/><ellipse cx="9" cy="6" rx="2" ry="5"/><path d="M4 6h10"/></g>"#.into()};
    format!(
        r#"<svg class="mw-flag" width="18" height="12" viewBox="0 0 18 12" aria-hidden="true">{image}</svg>"#
    )
}
