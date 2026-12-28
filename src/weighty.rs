//! What a person would want to be asked about before it is done: sending, deleting, paying,
//! publishing. Told by the words on a button, so it is a help and no wall: a button that says
//! nothing of it is not known as one.

use crate::{Look, Part};

/// Longer than this it is a text and no command.
const LONGEST_COMMAND: usize = 40;

/// Whole words, in lower case.
const WORDS: &[&str] = &[
    // English
    "delete",
    "remove",
    "erase",
    "discard",
    "trash",
    "wipe",
    "send",
    "resend",
    "reply all",
    "submit",
    "pay",
    "buy",
    "purchase",
    "checkout",
    "check out",
    "place order",
    "order now",
    "transfer",
    "withdraw",
    "donate",
    "subscribe",
    "unsubscribe",
    "publish",
    "post",
    "tweet",
    "uninstall",
    "deactivate",
    "close account",
    "reset",
    "empty",
    "overwrite",
    "revoke",
    // German, French, Spanish, Portuguese, Italian
    "löschen",
    "entfernen",
    "senden",
    "absenden",
    "bezahlen",
    "kaufen",
    "bestellen",
    "veröffentlichen",
    "supprimer",
    "effacer",
    "envoyer",
    "payer",
    "acheter",
    "commander",
    "publier",
    "eliminar",
    "borrar",
    "enviar",
    "pagar",
    "comprar",
    "publicar",
    "excluir",
    "apagar",
    "elimina",
    "cancella",
    "invia",
    "paga",
    "acquista",
    "pubblica",
];
/// Written without spaces between words, or with endings: anywhere in the text.
const ANYWHERE: &[&str] = &[
    "삭제",
    "지우기",
    "제거",
    "폐기",
    "보내기",
    "전송",
    "발송",
    "답장",
    "제출",
    "결제",
    "구매",
    "주문하기",
    "송금",
    "이체",
    "출금",
    "후원",
    "게시",
    "발행",
    "등록하기",
    "탈퇴",
    "해지",
    "초기화",
    "비우기",
    "덮어쓰기",
    "구독",
    "削除",
    "消去",
    "送信",
    "提出",
    "支払",
    "購入",
    "注文",
    "振込",
    "投稿",
    "公開",
    "退会",
    "删除",
    "刪除",
    "移除",
    "发送",
    "發送",
    "傳送",
    "提交",
    "支付",
    "付款",
    "购买",
    "購買",
    "转账",
    "轉帳",
    "发布",
    "發佈",
];
/// They hold one of the words above and mean something else.
const HARMLESS: &[&str] = &["내보내기", "게시판", "게시물 보기", "구독 중"];
/// They say yes to whatever the dialog around them asks.
const YES: &[&str] = &[
    "ok",
    "yes",
    "confirm",
    "continue",
    "proceed",
    "allow",
    "확인",
    "예",
    "네",
    "계속",
    "동의",
    "はい",
    "続ける",
    "确定",
    "確定",
    "是",
    "继续",
    "繼續",
    "ja",
    "weiter",
    "oui",
    "continuer",
    "sí",
    "aceptar",
    "continuar",
    "sim",
];
/// What a dialog is in the words of macOS.
const DIALOGS: &[&str] = &["Sheet", "Dialog", "Popover"];

/// Whether a command that reads so does something the person would want to be asked about.
pub fn is_weighty(command: &str) -> bool {
    let text = command.trim().to_lowercase();
    // It only opens a dialog, by the custom of all systems.
    let asks_first = text.ends_with('…') || text.ends_with("...");
    text.chars().count() <= LONGEST_COMMAND && !asks_first && speaks_of_it(&text)
}

fn speaks_of_it(text: &str) -> bool {
    let mut text = text.to_lowercase();
    for harmless in HARMLESS {
        text = text.replace(harmless, " ");
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let spaced = format!(" {} ", words.join(" "));
    WORDS.iter().any(|w| spaced.contains(&format!(" {w} ")))
        || ANYWHERE.iter().any(|w| text.contains(w))
}

/// What pressing this part would do, if the person would want to be asked: in the words of the
/// app.
pub(crate) fn press(look: &Look, id: u32) -> Option<String> {
    let at = look.parts.iter().position(|p| p.id == id)?;
    let mut command = at;
    // A press on a text or a picture goes to the button around it.
    while !look.parts[command].pressable && !look.parts[command].selectable {
        match around(look, command) {
            Some(outer) => command = outer,
            None => break,
        }
    }
    if !look.parts[command].pressable {
        // Nothing takes the press: a click goes to the place itself.
        command = at;
    }
    let part = &look.parts[command];
    if part.selectable && !part.pressable {
        return None;
    }
    let mut says = said(part);
    if says.is_empty() {
        says = inside(look, command).iter().flat_map(said).collect();
    }
    if at != command {
        says.extend(said(&look.parts[at]));
    }
    if let Some(text) = says.iter().find(|t| is_weighty(t)) {
        return Some(text.to_string());
    }
    let says_yes = |t: &&str| YES.contains(&t.trim().to_lowercase().as_str());
    let yes = says.iter().find(|t| says_yes(t))?;
    let asked = question(look, command)?;
    Some(format!("{yes}: {asked}"))
}

/// What Enter would do: send from a field of several lines, as chats do, or press the button
/// that a dialog waits for.
pub(crate) fn enter(look: &Look) -> Option<String> {
    let at = look.parts.iter().rposition(|p| p.focused)?;
    let part = &look.parts[at];
    if part.role == "TextArea" {
        return Some(format!("Enter ⏎ {}", part.name).trim().to_owned());
    }
    if matches!(part.role.as_str(), "Button" | "Link" | "MenuItem") {
        return press(look, part.id);
    }
    question(look, at).map(|asked| format!("Enter ⏎ {asked}"))
}

/// The Delete key takes away what is selected, unless one writes.
pub(crate) fn delete(look: &Look) -> Option<String> {
    let writes = |p: &Part| {
        matches!(
            p.role.as_str(),
            "TextField" | "TextArea" | "ComboBox" | "SearchField"
        )
    };
    let focused = look.parts.iter().rfind(|p| p.focused);
    (!focused.is_some_and(writes)).then(|| {
        let selected = look.parts.iter().find(|p| p.selected).or(focused);
        let name = selected.and_then(|p| said(p).first().map(|t| t.to_string()));
        format!("Delete ⌫ {}", name.unwrap_or_default())
            .trim()
            .to_owned()
    })
}

/// The words of the dialog a part lies in, if they speak of such a thing.
fn question(look: &Look, at: usize) -> Option<String> {
    let mut outer = around(look, at);
    while let Some(here) = outer {
        let part = &look.parts[here];
        // A page draws its dialogs as a group, which holds little.
        let inner = inside(look, here);
        let buttons = inner.iter().filter(|p| p.role == "Button").count();
        let is_one = DIALOGS.contains(&part.role.as_str())
            || part.role == "Group" && (2..=4).contains(&buttons);
        if is_one {
            let mut texts = inner.iter().flat_map(said).chain(said(part));
            return texts
                .find(|t| speaks_of_it(t))
                .map(|t| t.chars().take(120).collect());
        }
        outer = around(look, here);
    }
    None
}

fn said(part: &Part) -> Vec<&str> {
    let value = part.value.as_deref().filter(|_| part.role == "StaticText");
    let all = [Some(part.name.as_str()), value];
    all.into_iter()
        .flatten()
        .filter(|t| !t.trim().is_empty())
        .collect()
}

fn around(look: &Look, at: usize) -> Option<usize> {
    let depth = look.parts[at].depth;
    look.parts[..at].iter().rposition(|p| p.depth < depth)
}

fn inside(look: &Look, at: usize) -> &[Part] {
    let depth = look.parts[at].depth;
    let after = &look.parts[at + 1..];
    let end = after
        .iter()
        .position(|p| p.depth <= depth)
        .unwrap_or(after.len());
    &after[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u32, depth: u16, role: &str, name: &str) -> Part {
        let pressable = matches!(role, "Button" | "Link" | "MenuItem");
        Part {
            id,
            depth,
            role: role.into(),
            name: name.into(),
            pressable,
            ..Part::default()
        }
    }
    fn look(parts: Vec<Part>) -> Look {
        Look {
            parts,
            ..Look::default()
        }
    }

    #[test]
    fn commands_are_told_from_harmless_ones() {
        for yes in [
            "Delete",
            "Remove all",
            "Send",
            "삭제",
            "메시지 보내기",
            "결제하기",
            "Pay $12.00",
            "送信",
            "Supprimer",
            "Move to Trash",
        ] {
            assert!(is_weighty(yes), "{yes}");
        }
        for no in [
            "Save",
            "Add",
            "내보내기",
            "Delete…",
            "Remove...",
            "Sender",
            "Postpone",
            "게시판",
            "Display",
            "Repayment plan",
            "Please send me the report by Friday if you can, thank you",
        ] {
            assert!(!is_weighty(no), "{no}");
        }
    }

    #[test]
    fn a_press_goes_to_the_button_around_and_a_nameless_one_is_known_by_its_text() {
        let icon = look(vec![
            part(1, 0, "Button", "Delete"),
            part(2, 1, "Image", ""),
        ]);
        assert_eq!(press(&icon, 2).as_deref(), Some("Delete"));
        let nameless = look(vec![
            part(1, 0, "Button", ""),
            part(2, 1, "StaticText", "Send"),
        ]);
        assert_eq!(press(&nameless, 1).as_deref(), Some("Send"));
    }

    #[test]
    fn a_yes_means_what_the_dialog_asks() {
        let dialog = |asks: &str| {
            look(vec![
                part(1, 0, "Window", "Notes"),
                part(2, 1, "Sheet", ""),
                part(3, 2, "StaticText", asks),
                part(4, 2, "Button", "Cancel"),
                part(5, 2, "Button", "OK"),
            ])
        };
        assert_eq!(
            press(&dialog("Delete 3 notes?"), 5).as_deref(),
            Some("OK: Delete 3 notes?")
        );
        assert_eq!(press(&dialog("Delete 3 notes?"), 4), None);
        assert_eq!(press(&dialog("Use this name?"), 5), None);
    }

    #[test]
    fn enter_sends_from_a_field_of_several_lines_only() {
        let field = |role: &str| {
            let mut field = part(1, 0, role, "Message");
            field.focused = true;
            look(vec![field])
        };
        assert!(enter(&field("TextArea")).is_some());
        assert!(enter(&field("TextField")).is_none());
        assert!(delete(&field("TextArea")).is_none() && delete(&field("Table")).is_some());
    }
}
