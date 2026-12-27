use crate::{Identifier, exact_one, key};
use alloc::boxed::Box;
use alloc::vec;
use haya_nbt::{CompoundTag, Deserialize, Serialize, StringTag, Tag};
use mser::Error;

const ACTION: &str = "action";
const VALUE: &str = "value";
const URL: &str = "url";
const PATH: &str = "path";
const COMMAND: &str = "command";
const PAGE: &str = "page";
const ID: &str = "id";
const PAYLOAD: &str = "payload";

const OPEN_URL: &str = "open_url";
const OPEN_FILE: &str = "open_file";
const RUN_COMMAND: &str = "run_command";
const SUGGEST_COMMAND: &str = "suggest_command";
const SHOW_DIALOG: &str = "show_dialog";
const CHANGE_PAGE: &str = "change_page";
const COPY_TO_CLIPBOARD: &str = "copy_to_clipboard";
const CUSTOM: &str = "custom";

#[derive(Clone)]
pub enum ClickEvent {
    OpenUrl(StringTag),
    OpenFile(StringTag),
    RunCommand(StringTag),
    SuggestCommand(StringTag),
    ShowDialog(Tag),
    ChangePage(i32),
    CopyToClipboard(StringTag),
    Custom(Box<(Identifier, Option<Tag>)>),
}

impl Serialize for ClickEvent {
    fn serialize(&self) -> Tag {
        let action = match self {
            Self::OpenUrl(..) => key!(OPEN_URL),
            Self::OpenFile(..) => key!(OPEN_FILE),
            Self::RunCommand(..) => key!(RUN_COMMAND),
            Self::SuggestCommand(..) => key!(SUGGEST_COMMAND),
            Self::ShowDialog(..) => key!(SHOW_DIALOG),
            Self::ChangePage(..) => key!(CHANGE_PAGE),
            Self::CopyToClipboard(..) => key!(COPY_TO_CLIPBOARD),
            Self::Custom(..) => key!(CUSTOM),
        };
        let value = match self {
            Self::OpenUrl(url) => (key!(URL), url.serialize()),
            Self::OpenFile(path) => (key!(PATH), path.serialize()),
            Self::RunCommand(command) => (key!(COMMAND), command.serialize()),
            Self::SuggestCommand(command) => (key!(COMMAND), command.serialize()),
            Self::ShowDialog(t) => (key!(SHOW_DIALOG), t.serialize()),
            Self::ChangePage(page) => (key!(PAGE), page.serialize()),
            Self::CopyToClipboard(v) => (key!(VALUE), v.serialize()),
            Self::Custom(b) => {
                let (id, payload) = &**b;
                let value = match payload {
                    Some(payload1) => {
                        vec![
                            (key!(ID), id.serialize()),
                            (key!(PAYLOAD), payload1.serialize()),
                        ]
                    }
                    None => {
                        vec![(key!(ID), id.serialize())]
                    }
                };
                return Tag::Compound(CompoundTag::from(vec![
                    (key!(ACTION), Tag::String(action)),
                    (key!(VALUE), Tag::Compound(CompoundTag::from(value))),
                ]));
            }
        };
        Tag::Compound(CompoundTag::from(vec![
            (key!(ACTION), Tag::String(action)),
            (key!(VALUE), Tag::Compound(CompoundTag::from(vec![value]))),
        ]))
    }
}

impl Deserialize for ClickEvent {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        let c = match nbt {
            Tag::Compound(c) => c,
            _ => return Err(Error),
        };
        let mut action = None;
        let mut value = None;
        for (k, v) in c {
            match &*k {
                ACTION => action = Some(v),
                VALUE => value = Some(v),
                _ => return Err(Error),
            }
        }
        let Some(Tag::String(action1)) = action else {
            return Err(Error);
        };
        let Some(Tag::Compound(value1)) = value else {
            return Err(Error);
        };
        let iter = value1.into_iter();
        match &*action1 {
            OPEN_URL => {
                let (k, v) = exact_one(iter)?;
                if &*k == URL {
                    Ok(Self::OpenUrl(StringTag::deserialize(v)?))
                } else {
                    Err(Error)
                }
            }
            OPEN_FILE => {
                let (k, v) = exact_one(iter)?;
                if &*k == PATH {
                    Ok(Self::OpenFile(StringTag::deserialize(v)?))
                } else {
                    Err(Error)
                }
            }
            RUN_COMMAND => {
                let (k, v) = exact_one(iter)?;
                if &*k == COMMAND {
                    let command = StringTag::deserialize(v)?;
                    if command.chars().all(|x| x != '\u{a7}' && !x.is_control()) {
                        Ok(Self::RunCommand(command))
                    } else {
                        Err(Error)
                    }
                } else {
                    Err(Error)
                }
            }
            SUGGEST_COMMAND => {
                let (k, v) = exact_one(iter)?;
                if &*k == COMMAND {
                    let command = StringTag::deserialize(v)?;
                    if command.chars().all(|x| x != '\u{a7}' && !x.is_control()) {
                        Ok(Self::SuggestCommand(command))
                    } else {
                        Err(Error)
                    }
                } else {
                    Err(Error)
                }
            }
            SHOW_DIALOG => {
                let (k, v) = exact_one(iter)?;
                if &*k == SHOW_DIALOG {
                    Ok(Self::ShowDialog(v))
                } else {
                    Err(Error)
                }
            }
            CHANGE_PAGE => {
                let (k, v) = exact_one(iter)?;
                if &*k == PAGE {
                    let page = i32::deserialize(v)?;
                    if page > 0 {
                        Ok(Self::ChangePage(page))
                    } else {
                        Err(Error)
                    }
                } else {
                    Err(Error)
                }
            }
            COPY_TO_CLIPBOARD => {
                let (k, v) = exact_one(iter)?;
                if &*k == VALUE {
                    Ok(Self::CopyToClipboard(StringTag::deserialize(v)?))
                } else {
                    Err(Error)
                }
            }
            CUSTOM => {
                let mut payload = None;
                let mut id = None;
                for (k, v) in iter {
                    match &*k {
                        ID => id = Some(Identifier::deserialize(v)?),
                        PAYLOAD => payload = Some(v),
                        _ => return Err(Error),
                    }
                }
                let id1 = match id {
                    Some(x) => x,
                    None => return Err(Error),
                };
                Ok(Self::Custom(Box::new((id1, payload))))
            }
            _ => Err(Error),
        }
    }
}
