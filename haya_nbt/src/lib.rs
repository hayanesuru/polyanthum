#![no_std]

extern crate alloc;

mod byte_array;
mod compound;
mod int_array;
mod list;
mod long_array;
mod number;
mod string;
mod stringify;

use self::byte_array::ByteArray;
use self::int_array::IntArray;
use self::long_array::LongArray;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use haya_str::HayaStr;
use mser::{Error, Read, Reader, Write, Writer};
use uuid::Uuid;

pub trait Deserialize: Sized {
    fn deserialize(nbt: Tag) -> Result<Self, Error>;
}

pub trait Serialize {
    fn serialize(&self) -> Tag;
}

impl Serialize for StringTag {
    fn serialize(&self) -> Tag {
        Tag::String(self.clone())
    }
}

impl Deserialize for StringTag {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::String(string_tag) => Ok(string_tag),
            _ => Err(Error),
        }
    }
}

impl Serialize for bool {
    fn serialize(&self) -> Tag {
        Tag::Byte(if *self { 1 } else { 0 })
    }
}

impl Deserialize for bool {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::Byte(x) => Ok(x != 0),
            Tag::Short(x) => Ok(x != 0),
            Tag::Int(x) => Ok(x != 0),
            Tag::Long(x) => Ok(x != 0),
            Tag::Float(x) => Ok(x != 0.0),
            Tag::Double(x) => Ok(x != 0.0),
            _ => Err(Error),
        }
    }
}

impl Serialize for ListTag {
    fn serialize(&self) -> Tag {
        Tag::List(self.clone())
    }
}

impl Deserialize for ListTag {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::List(x) => Ok(x),
            Tag::ByteArray(x) => Ok(Self::Byte(x)),
            Tag::IntArray(x) => Ok(Self::Int(x)),
            Tag::LongArray(x) => Ok(Self::Long(x)),
            _ => Err(Error),
        }
    }
}

impl Serialize for Vec<i8> {
    fn serialize(&self) -> Tag {
        Tag::ByteArray(self.clone())
    }
}

impl Serialize for Vec<i32> {
    fn serialize(&self) -> Tag {
        Tag::IntArray(self.clone())
    }
}

impl Serialize for Vec<i64> {
    fn serialize(&self) -> Tag {
        Tag::LongArray(self.clone())
    }
}

impl Deserialize for Vec<i8> {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::ByteArray(x) => Ok(x),
            Tag::List(ListTag::Byte(x)) => Ok(x),
            _ => Err(Error),
        }
    }
}

impl Deserialize for Vec<i32> {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::IntArray(x) => Ok(x),
            Tag::List(ListTag::Int(x)) => Ok(x),
            _ => Err(Error),
        }
    }
}

impl Deserialize for Vec<i64> {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::LongArray(x) => Ok(x),
            Tag::List(ListTag::Long(x)) => Ok(x),
            _ => Err(Error),
        }
    }
}

impl Serialize for Uuid {
    fn serialize(&self) -> Tag {
        let [
            b1,
            b2,
            b3,
            b4,
            b5,
            b6,
            b7,
            b8,
            b9,
            b10,
            b11,
            b12,
            b13,
            b14,
            b15,
            b16,
        ] = self.into_bytes();
        let i1 = i32::from_be_bytes([b1, b2, b3, b4]);
        let i2 = i32::from_be_bytes([b5, b6, b7, b8]);
        let i3 = i32::from_be_bytes([b9, b10, b11, b12]);
        let i4 = i32::from_be_bytes([b13, b14, b15, b16]);
        Tag::IntArray(vec![i1, i2, i3, i4])
    }
}

impl Deserialize for Uuid {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        let vec = match nbt {
            Tag::IntArray(x) => x,
            Tag::List(ListTag::Int(x)) => x,
            _ => return Err(Error),
        };
        match vec[..] {
            [a, b, c, d] => {
                let [b1, b2, b3, b4] = a.to_be_bytes();
                let [b5, b6, b7, b8] = b.to_be_bytes();
                let [b9, b10, b11, b12] = c.to_be_bytes();
                let [b13, b14, b15, b16] = d.to_be_bytes();
                Ok(Self::from_bytes([
                    b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b12, b13, b14, b15, b16,
                ]))
            }
            _ => Err(Error),
        }
    }
}

impl Deserialize for i32 {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        match nbt {
            Tag::Byte(x) => Ok(x as Self),
            Tag::Short(x) => Ok(x as Self),
            Tag::Int(x) => Ok(x),
            Tag::Long(x) => Ok(x as Self),
            Tag::Float(x) => Ok(x as Self),
            Tag::Double(x) => Ok(x as Self),
            _ => Err(Error),
        }
    }
}

impl Serialize for i32 {
    fn serialize(&self) -> Tag {
        Tag::Int(*self)
    }
}

impl Serialize for Tag {
    fn serialize(&self) -> Tag {
        self.clone()
    }
}

impl Deserialize for Tag {
    fn deserialize(nbt: Tag) -> Result<Self, Error> {
        Ok(nbt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TagType {
    End,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    ByteArray,
    String,
    List,
    Compound,
    IntArray,
    LongArray,
}

#[derive(Clone, Copy)]
pub struct RefStringTag<'a>(pub &'a str);

#[derive(Clone, Copy)]
pub struct RawStringTag<'a>(&'a str);

#[derive(Clone, Debug, PartialEq)]
pub struct CompoundTag(Vec<(StringTag, Tag)>);

#[derive(Clone)]
pub struct CompoundStringify(pub CompoundTag);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringTag(Inner);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Inner {
    Thin(HayaStr),
    Heap(Box<str>),
}

#[derive(Clone, Copy)]
pub struct ListInfo(pub TagType, pub u32);

#[derive(Clone, Debug, PartialEq)]
pub enum ListTag {
    None,
    Byte(Vec<i8>),
    Short(Vec<i16>),
    Int(Vec<i32>),
    Long(Vec<i64>),
    Float(Vec<f32>),
    Double(Vec<f64>),
    String(Vec<StringTag>),
    ByteArray(Vec<Vec<i8>>),
    IntArray(Vec<Vec<i32>>),
    LongArray(Vec<Vec<i64>>),
    List(Vec<Self>),
    Compound(Vec<CompoundTag>),
}

impl TagType {
    pub fn bool(self, buf: &mut Reader) -> Result<bool, Error> {
        match self {
            Self::Byte => Ok(i8::read(buf)? != 0),
            Self::Short => Ok(i16::read(buf)? != 0),
            Self::Int => Ok(i32::read(buf)? != 0),
            Self::Long => Ok(i64::read(buf)? != 0),
            Self::Float => Ok(f32::read(buf)? != 0.0),
            Self::Double => Ok(f64::read(buf)? != 0.0),
            _ => Err(Error),
        }
    }

    pub fn string(self, buf: &mut Reader) -> Result<StringTag, Error> {
        match self {
            Self::String => match StringTag::read(buf) {
                Ok(x) => Ok(x),
                Err(e) => Err(e),
            },
            _ => Err(Error),
        }
    }

    pub fn int_list(self, buf: &mut Reader) -> Result<Vec<i32>, Error> {
        match self {
            Self::IntArray => Ok(IntArray::read(buf)?.0),
            Self::List => {
                let ListInfo(tag, len) = ListInfo::read(buf)?;
                let len2 = len as usize;
                match tag {
                    Self::Int => unsafe {
                        Ok(list::int_list(
                            len2,
                            buf.read_slice(len2.checked_mul(4).ok_or(Error)?)?,
                        ))
                    },
                    _ => Err(Error),
                }
            }
            _ => Err(Error),
        }
    }

    fn tag_no_rec(self, n: &mut Reader) -> Result<Tag, Error> {
        Ok(match self {
            Self::Byte => Tag::from(i8::read(n)?),
            Self::Short => Tag::from(i16::read(n)?),
            Self::Int => Tag::from(i32::read(n)?),
            Self::Long => Tag::from(i64::read(n)?),
            Self::Float => Tag::from(f32::read(n)?),
            Self::Double => Tag::from(f64::read(n)?),
            Self::ByteArray => Tag::from(ByteArray::read(n)?.0),
            Self::String => Tag::from(StringTag::read(n)?),
            Self::IntArray => Tag::from(IntArray::read(n)?.0),
            Self::LongArray => Tag::from(LongArray::read(n)?.0),
            Self::List => Tag::List(ListTag::None),
            Self::Compound => Tag::Compound(CompoundTag::new()),
            Self::End => Tag::End,
        })
    }
}

impl TagType {
    pub fn tag(self, n: &mut Reader) -> Result<Tag, Error> {
        match open(self.tag_no_rec(n)?, n)? {
            Step::Open(frame) => read_tag(n, frame, 512),
            Step::Done(tag) => Ok(tag),
        }
    }
}

enum ReadEntry {
    Compound(CompoundTag, Option<StringTag>),
    Compounds(Vec<CompoundTag>, u32),
    ListList(Vec<ListTag>, u32),
}

enum Step {
    Open(ReadEntry),
    Done(Tag),
}

fn open(tag: Tag, buf: &mut Reader) -> Result<Step, Error> {
    Ok(match tag {
        Tag::Compound(c) => Step::Open(ReadEntry::Compound(c, None)),
        Tag::List(ListTag::None) => {
            let info = ListInfo::read(buf)?;
            match info.list_no_rec(buf)? {
                ListTag::Compound(v) => Step::Open(ReadEntry::Compounds(v, info.1)),
                ListTag::List(v) => Step::Open(ReadEntry::ListList(v, info.1)),
                list => Step::Done(Tag::List(list)),
            }
        }
        tag => Step::Done(tag),
    })
}

fn read_tag(buf: &mut Reader, mut top: ReadEntry, max_depth: usize) -> Result<Tag, Error> {
    let mut parents = Vec::with_capacity(4);
    loop {
        let child = match &mut top {
            ReadEntry::Compound(compound, key) => match TagType::read(buf)? {
                TagType::End => None,
                ty => {
                    let name = StringTag::read(buf)?;
                    match open(ty.tag_no_rec(buf)?, buf)? {
                        Step::Open(frame) => {
                            *key = Some(name);
                            Some(frame)
                        }
                        Step::Done(tag) => {
                            compound.push(name, tag);
                            continue;
                        }
                    }
                }
            },
            ReadEntry::Compounds(_, 0) | ReadEntry::ListList(_, 0) => None,
            ReadEntry::Compounds(_, left) => {
                *left -= 1;
                Some(ReadEntry::Compound(CompoundTag::new(), None))
            }
            ReadEntry::ListList(lists, left) => {
                *left -= 1;
                match open(Tag::List(ListTag::None), buf)? {
                    Step::Open(frame) => Some(frame),
                    Step::Done(Tag::List(list)) => {
                        lists.push(list);
                        continue;
                    }
                    Step::Done(_) => return Err(Error),
                }
            }
        };
        match child {
            Some(child1) => {
                parents.push(core::mem::replace(&mut top, child1));
                if parents.len() >= max_depth {
                    return Err(Error);
                }
            }
            None => {
                let done = match top {
                    ReadEntry::Compound(c, _) => Tag::Compound(c),
                    ReadEntry::Compounds(v, _) => Tag::List(ListTag::Compound(v)),
                    ReadEntry::ListList(v, _) => Tag::List(ListTag::List(v)),
                };
                match parents.pop() {
                    Some(parent) => top = parent,
                    None => return Ok(done),
                }
                match (&mut top, done) {
                    (ReadEntry::Compound(c, key), tag) => {
                        c.push(
                            match key.take() {
                                Some(x) => x,
                                None => return Err(Error),
                            },
                            tag,
                        );
                    }
                    (ReadEntry::Compounds(v, _), Tag::Compound(c)) => v.push(c),
                    (ReadEntry::ListList(v, _), Tag::List(l)) => v.push(l),
                    _ => return Err(Error),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum WriteEntry<'a> {
    Compound(&'a [(StringTag, Tag)]),
    ListCompound(&'a [CompoundTag]),
    ListList(&'a [ListTag]),
}

unsafe fn write_no_rec(w: &mut Writer, t: &Tag) {
    unsafe {
        match t {
            Tag::Byte(x) => x.write(w),
            Tag::Short(x) => x.write(w),
            Tag::Int(x) => x.write(w),
            Tag::Long(x) => x.write(w),
            Tag::Float(x) => x.write(w),
            Tag::Double(x) => x.write(w),
            Tag::String(x) => RefStringTag(x).write(w),
            Tag::ByteArray(x) => {
                (x.len() as u32).write(w);
                w.write(byte_array::i8_to_u8_slice(x.as_slice()));
            }
            Tag::IntArray(x) => {
                (x.len() as u32).write(w);
                x.iter().for_each(|i| i.write(w));
            }
            Tag::LongArray(x) => {
                (x.len() as u32).write(w);
                x.iter().for_each(|i| i.write(w));
            }
            Tag::List(_) => {}
            Tag::Compound(_) => {}
            Tag::End => {}
        }
    }
}

fn len_no_rec(t: &Tag) -> usize {
    match t {
        Tag::Byte(x) => x.len_s(),
        Tag::Short(x) => x.len_s(),
        Tag::Int(x) => x.len_s(),
        Tag::Long(x) => x.len_s(),
        Tag::Float(x) => x.len_s(),
        Tag::Double(x) => x.len_s(),
        Tag::String(x) => RefStringTag(x).len_s(),
        Tag::ByteArray(x) => (x.len() as u32).len_s() + x.len(),
        Tag::IntArray(x) => (x.len() as u32).len_s() + 4 * x.len(),
        Tag::LongArray(x) => (x.len() as u32).len_s() + 8 * x.len(),
        Tag::List(_) => 0,
        Tag::Compound(_) => 0,
        Tag::End => 0,
    }
}

fn len_list_no_rec(list: &ListTag) -> usize {
    list.list_info().len_s()
        + match list {
            ListTag::None => 0,
            ListTag::Byte(x) => x.len(),
            ListTag::Short(x) => x.len() * 2,
            ListTag::Int(x) => x.len() * 4,
            ListTag::Long(x) => x.len() * 8,
            ListTag::Float(x) => x.len() * 4,
            ListTag::Double(x) => x.len() * 8,
            ListTag::String(x) => x.iter().map(|y| RefStringTag(y).len_s()).sum::<usize>(),
            ListTag::ByteArray(x) => x.len() * 4 + x.iter().map(|y| y.len()).sum::<usize>(),
            ListTag::IntArray(x) => x.len() * 4 + x.iter().map(|y| y.len()).sum::<usize>() * 4,
            ListTag::LongArray(x) => x.len() * 4 + x.iter().map(|y| y.len()).sum::<usize>() * 8,
            ListTag::List(_) => 0,
            ListTag::Compound(_) => 0,
        }
}

unsafe fn write_list_no_rec(w: &mut Writer, list: &ListTag) {
    unsafe {
        list.list_info().write(w);
        match list {
            ListTag::None => {}
            ListTag::Byte(x) => {
                w.write(crate::byte_array::i8_to_u8_slice(x));
            }
            ListTag::Short(x) => {
                x.iter().for_each(|y| y.write(w));
            }
            ListTag::Int(x) => {
                x.iter().for_each(|y| y.write(w));
            }
            ListTag::Long(x) => {
                x.iter().for_each(|y| y.write(w));
            }
            ListTag::Float(x) => {
                x.iter().for_each(|y| y.write(w));
            }
            ListTag::Double(x) => {
                x.iter().for_each(|y| y.write(w));
            }
            ListTag::String(x) => {
                x.iter().for_each(|y| RefStringTag(y).write(w));
            }
            ListTag::ByteArray(x) => {
                x.iter().for_each(|y| {
                    (y.len() as u32).write(w);
                    crate::byte_array::i8_to_u8_slice(y).write(w);
                });
            }
            ListTag::IntArray(x) => {
                x.iter().for_each(|y| {
                    (y.len() as u32).write(w);
                    y.iter().for_each(|z| z.write(w));
                });
            }
            ListTag::LongArray(x) => {
                x.iter().for_each(|y| {
                    (y.len() as u32).write(w);
                    y.iter().for_each(|z| z.write(w));
                });
            }
            ListTag::List(_) => {}
            ListTag::Compound(_) => {}
        }
    }
}

fn write_tag(w: &mut Writer, next: WriteEntry) {
    let mut blocks = Vec::<WriteEntry>::with_capacity(4);
    blocks.push(next);
    loop {
        unsafe {
            blocks.reserve(1);
            let next = match blocks.pop().unwrap_unchecked() {
                WriteEntry::Compound(compound) => match compound.split_first() {
                    Some((x, y)) => {
                        x.0.write(w);
                        match &x.1 {
                            Tag::List(list @ ListTag::Compound(cl)) => {
                                list.list_info().write(w);
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::ListCompound(cl)
                            }
                            Tag::List(list @ ListTag::List(ll)) => {
                                list.list_info().write(w);
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::ListList(ll)
                            }
                            Tag::List(list) => {
                                write_list_no_rec(w, list);
                                WriteEntry::Compound(y)
                            }
                            Tag::Compound(c) => {
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::Compound(c.0.as_slice())
                            }
                            t => {
                                write_no_rec(w, t);
                                WriteEntry::Compound(y)
                            }
                        }
                    }
                    None => {
                        TagType::End.write(w);
                        match blocks.pop() {
                            Some(x) => x,
                            None => return,
                        }
                    }
                },
                WriteEntry::ListCompound(compounds) => {
                    if let Some((x, y)) = compounds.split_first() {
                        blocks.push(WriteEntry::ListCompound(y));
                        WriteEntry::Compound(x.as_ref())
                    } else {
                        match blocks.pop() {
                            Some(x) => x,
                            None => return,
                        }
                    }
                }
                WriteEntry::ListList(lists) => {
                    if let Some((x, y)) = lists.split_first() {
                        match x {
                            ListTag::List(tag) => {
                                x.list_info().write(w);
                                blocks.push(WriteEntry::ListList(y));
                                WriteEntry::ListList(tag)
                            }
                            ListTag::Compound(tag) => {
                                x.list_info().write(w);
                                blocks.push(WriteEntry::ListList(y));
                                WriteEntry::ListCompound(tag)
                            }
                            x => {
                                write_list_no_rec(w, x);
                                WriteEntry::ListList(y)
                            }
                        }
                    } else {
                        match blocks.pop() {
                            Some(x) => x,
                            None => return,
                        }
                    }
                }
            };
            blocks.push(next);
        }
    }
}

fn len_tag(next: WriteEntry) -> usize {
    let mut blocks = Vec::<WriteEntry>::with_capacity(4);
    blocks.push(next);
    let mut w = 0usize;
    loop {
        unsafe {
            blocks.reserve(1);
            let next = match blocks.pop().unwrap_unchecked() {
                WriteEntry::Compound(compound) => match compound.split_first() {
                    Some((x, y)) => {
                        w += x.0.len_s();
                        match &x.1 {
                            Tag::List(list @ ListTag::Compound(cl)) => {
                                w += list.list_info().len_s();
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::ListCompound(cl)
                            }
                            Tag::List(list @ ListTag::List(ll)) => {
                                w += list.list_info().len_s();
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::ListList(ll)
                            }
                            Tag::List(list) => {
                                w += len_list_no_rec(list);
                                WriteEntry::Compound(y)
                            }
                            Tag::Compound(c) => {
                                blocks.push(WriteEntry::Compound(y));
                                WriteEntry::Compound(c.0.as_slice())
                            }
                            t => {
                                w += len_no_rec(t);
                                WriteEntry::Compound(y)
                            }
                        }
                    }
                    None => {
                        w += TagType::End.len_s();
                        match blocks.pop() {
                            Some(x) => x,
                            None => return w,
                        }
                    }
                },
                WriteEntry::ListCompound(compounds) => {
                    if let Some((x, y)) = compounds.split_first() {
                        blocks.push(WriteEntry::ListCompound(y));
                        WriteEntry::Compound(x.as_ref())
                    } else {
                        match blocks.pop() {
                            Some(x) => x,
                            None => return w,
                        }
                    }
                }
                WriteEntry::ListList(lists) => {
                    if let Some((x, y)) = lists.split_first() {
                        match x {
                            ListTag::List(tag) => {
                                w += x.list_info().len_s();
                                blocks.push(WriteEntry::ListList(y));
                                WriteEntry::ListList(tag)
                            }
                            ListTag::Compound(tag) => {
                                w += x.list_info().len_s();
                                blocks.push(WriteEntry::ListList(y));
                                WriteEntry::ListCompound(tag)
                            }
                            x => {
                                w += len_list_no_rec(x);
                                WriteEntry::ListList(y)
                            }
                        }
                    } else {
                        match blocks.pop() {
                            Some(x) => x,
                            None => return w,
                        }
                    }
                }
            };
            blocks.push(next);
        }
    }
}

impl Read<'_> for TagType {
    #[inline]
    fn read(buf: &mut Reader) -> Result<Self, Error> {
        let t = u8::read(buf)?;
        if t <= 12 {
            unsafe { Ok(core::mem::transmute::<u8, Self>(t)) }
        } else {
            Err(Error)
        }
    }
}

impl Write for TagType {
    #[inline]
    unsafe fn write(&self, w: &mut Writer) {
        unsafe { w.write_byte(*self as u8) }
    }

    #[inline]
    fn len_s(&self) -> usize {
        1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(StringTag),
    ByteArray(Vec<i8>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    List(ListTag),
    Compound(CompoundTag),
    End,
}

#[derive(Clone)]
pub(crate) enum TagPrimitive {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
}

impl From<TagPrimitive> for Tag {
    fn from(value: TagPrimitive) -> Self {
        match value {
            TagPrimitive::Byte(x) => Self::Byte(x),
            TagPrimitive::Short(x) => Self::Short(x),
            TagPrimitive::Int(x) => Self::Int(x),
            TagPrimitive::Long(x) => Self::Long(x),
            TagPrimitive::Float(x) => Self::Float(x),
            TagPrimitive::Double(x) => Self::Double(x),
        }
    }
}

#[derive(Clone)]
pub(crate) enum TagArray {
    Byte(Vec<i8>),
    Int(Vec<i32>),
    Long(Vec<i64>),
}

impl Write for Tag {
    unsafe fn write(&self, w: &mut Writer) {
        unsafe {
            self.id().write(w);
            let e = match self {
                Self::List(list @ ListTag::Compound(cl)) => {
                    list.list_info().write(w);
                    WriteEntry::ListCompound(cl)
                }
                Self::List(list @ ListTag::List(ll)) => {
                    list.list_info().write(w);
                    WriteEntry::ListList(ll)
                }
                Self::List(list) => {
                    write_list_no_rec(w, list);
                    return;
                }
                Self::Compound(c) => WriteEntry::Compound(c.0.as_slice()),
                t => {
                    write_no_rec(w, t);
                    return;
                }
            };
            write_tag(w, e);
        }
    }

    fn len_s(&self) -> usize {
        let mut id = self.id().len_s();
        let e = match self {
            Self::List(list @ ListTag::Compound(cl)) => {
                id += list.list_info().len_s();
                WriteEntry::ListCompound(cl)
            }
            Self::List(list @ ListTag::List(ll)) => {
                id += list.list_info().len_s();
                WriteEntry::ListList(ll)
            }
            Self::List(list) => {
                return id + len_list_no_rec(list);
            }
            Self::Compound(c) => WriteEntry::Compound(c.0.as_slice()),
            t => {
                return id + len_no_rec(t);
            }
        };
        id + len_tag(e)
    }
}

impl From<&Tag> for TagType {
    fn from(value: &Tag) -> Self {
        value.id()
    }
}

impl Tag {
    #[inline]
    pub const fn id(&self) -> TagType {
        match self {
            Self::Byte(_) => TagType::Byte,
            Self::Short(_) => TagType::Short,
            Self::Int(_) => TagType::Int,
            Self::Long(_) => TagType::Long,
            Self::Float(_) => TagType::Float,
            Self::Double(_) => TagType::Double,
            Self::String(_) => TagType::String,
            Self::ByteArray(_) => TagType::ByteArray,
            Self::IntArray(_) => TagType::IntArray,
            Self::LongArray(_) => TagType::LongArray,
            Self::List(_) => TagType::List,
            Self::Compound(_) => TagType::Compound,
            Self::End => TagType::End,
        }
    }
}

impl From<bool> for Tag {
    #[inline]
    fn from(value: bool) -> Self {
        Self::Byte(value as i8)
    }
}

impl From<u8> for Tag {
    #[inline]
    fn from(value: u8) -> Self {
        Self::Byte(value as i8)
    }
}

impl From<i8> for Tag {
    fn from(value: i8) -> Self {
        Self::Byte(value)
    }
}
impl From<i16> for Tag {
    #[inline]
    fn from(value: i16) -> Self {
        Self::Short(value)
    }
}

impl From<i32> for Tag {
    #[inline]
    fn from(value: i32) -> Self {
        Self::Int(value)
    }
}

impl From<i64> for Tag {
    #[inline]
    fn from(value: i64) -> Self {
        Self::Long(value)
    }
}

impl From<f32> for Tag {
    #[inline]
    fn from(value: f32) -> Self {
        Self::Float(value)
    }
}

impl From<f64> for Tag {
    #[inline]
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<Vec<i8>> for Tag {
    #[inline]
    fn from(value: Vec<i8>) -> Self {
        Self::ByteArray(value)
    }
}

impl<'a> From<&'a str> for Tag {
    #[inline]
    fn from(value: &'a str) -> Self {
        Self::String(StringTag::from_utf8(value))
    }
}

impl<'a> From<&'a mut str> for Tag {
    #[inline]
    fn from(value: &'a mut str) -> Self {
        Self::String(StringTag::from_utf8(value))
    }
}

impl From<Box<str>> for Tag {
    #[inline]
    fn from(value: Box<str>) -> Self {
        Self::String(StringTag::from_owned(value))
    }
}

impl From<StringTag> for Tag {
    #[inline]
    fn from(value: StringTag) -> Self {
        Self::String(value)
    }
}

impl From<ListTag> for Tag {
    #[inline]
    fn from(value: ListTag) -> Self {
        Self::List(value)
    }
}

impl From<CompoundTag> for Tag {
    #[inline]
    fn from(value: CompoundTag) -> Self {
        Self::Compound(value)
    }
}

impl From<Vec<i32>> for Tag {
    #[inline]
    fn from(value: Vec<i32>) -> Self {
        Self::IntArray(value)
    }
}

impl From<Vec<i64>> for Tag {
    #[inline]
    fn from(value: Vec<i64>) -> Self {
        Self::LongArray(value)
    }
}

impl<'a> Read<'a> for Tag {
    fn read(buf: &mut Reader<'a>) -> Result<Self, Error> {
        TagType::read(buf)?.tag(buf)
    }
}

#[derive(Clone)]
pub struct CompoundNamed(pub StringTag, pub CompoundTag);

impl Read<'_> for CompoundNamed {
    #[inline]
    fn read(n: &mut Reader) -> Result<Self, Error> {
        if matches!(TagType::read(n)?, TagType::Compound) {
            Ok(Self(StringTag::read(n)?, CompoundTag::read(n)?))
        } else {
            Err(Error)
        }
    }
}

impl Write for CompoundNamed {
    #[inline]
    unsafe fn write(&self, w: &mut Writer) {
        unsafe {
            TagType::Compound.write(w);
            self.0.write(w);
            self.1.write(w);
        }
    }

    #[inline]
    fn len_s(&self) -> usize {
        1 + Write::len_s(&self.0) + Write::len_s(&self.1)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn test() {
        let a = r#"{
  key1: 123,
}"#;
        let comp = decode(a);
        assert_eq!(comp.as_ref(), &[(s("key1"), Tag::Int(123))]);
        let mut vec = Vec::new();
        CompoundStringify(comp).encode(&mut vec);
        assert_eq!(str::from_utf8(&vec).unwrap(), "{\n    \"key1\": 123\n}");
    }

    #[track_caller]
    fn decode(a: &str) -> CompoundTag {
        CompoundStringify::decode(a).unwrap().0
    }

    fn s(n: &str) -> StringTag {
        StringTag::from_utf8(n)
    }

    #[track_caller]
    fn round_trip(tag: Tag) {
        let mut buf = vec![0u8; tag.len_s()];
        unsafe { mser::write_unchecked(buf.as_mut_ptr(), &tag) };
        let mut r = Reader::new(&buf);
        assert_eq!(Tag::read(&mut r).unwrap(), tag);
        assert!(r.is_empty());
    }

    #[test]
    fn test_list_round_trip() {
        let compound = CompoundTag(vec![(s("k"), Tag::Int(1))]);
        round_trip(Tag::List(ListTag::List(vec![])));
        round_trip(Tag::List(ListTag::Compound(vec![])));
        round_trip(Tag::List(ListTag::Compound(vec![compound.clone()])));
        round_trip(Tag::List(ListTag::List(vec![
            ListTag::Int(vec![1, 2]),
            ListTag::List(vec![ListTag::String(vec![s("x")])]),
            ListTag::Compound(vec![compound.clone()]),
            ListTag::None,
        ])));
        round_trip(Tag::Compound(CompoundTag(vec![
            (
                s("a"),
                Tag::List(ListTag::List(vec![ListTag::Byte(vec![1])])),
            ),
            (s("b"), Tag::List(ListTag::Compound(vec![compound]))),
            (s("c"), Tag::List(ListTag::List(vec![]))),
        ])));
    }

    #[test]
    fn test_list_count_bounded() {
        // Root list declaring 1000 child lists but containing only one.
        let buf = [9, 9, 0, 0, 3, 232, 0, 0, 0, 0, 0];
        assert!(Tag::read(&mut Reader::new(&buf)).is_err());
    }

    #[test]
    fn test_p() {
        let a = r#"{'a':151, 'b':{c:0x2}, d:"x"}"#;
        assert_eq!(
            decode(a).as_ref(),
            &[
                (s("a"), Tag::Int(151)),
                (
                    s("b"),
                    Tag::Compound(CompoundTag(vec![(s("c"), Tag::Int(2))]))
                ),
                (s("d"), Tag::String(s("x")))
            ]
        );
        let b = r#"{a:[1000,22], b:[[1],[2]]}"#;
        assert_eq!(
            decode(b).as_ref(),
            &[
                (s("a"), Tag::List(ListTag::Int(vec![1000, 22]))),
                (
                    s("b"),
                    Tag::List(ListTag::List(vec![
                        ListTag::Int(vec![1]),
                        ListTag::Int(vec![2]),
                    ]))
                ),
            ]
        );
        let c = r#"{a:[I;1111,2222],b:[B;-1B,-2B],c:[L;1_000_000_000_000_000L,-2_000_000_000_000_000L]}"#;
        assert_eq!(
            decode(c).as_ref(),
            &[
                (s("a"), Tag::IntArray(vec![1111, 2222]),),
                (s("b"), Tag::ByteArray(vec![-1, -2])),
                (
                    s("c"),
                    Tag::LongArray(vec![1_000_000_000_000_000, -2_000_000_000_000_000])
                ),
            ],
        );
    }
}
